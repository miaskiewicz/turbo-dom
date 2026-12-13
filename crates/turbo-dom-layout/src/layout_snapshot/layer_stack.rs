//! Bounded, owned, single-document native paint evidence.
//!
//! This producer has no frame host or document revision authority. Its caller-supplied
//! labels are join keys only; they do not prove freshness or cross-frame coordinates.
use super::{GeometryKind, LayoutSnapshot};
use crate::{Fragment, FragmentContent};

const MAX_ITEMS: usize = 10_000;
const MAX_ANCESTORS: usize = 64;

/// Host-provided join keys. The host must associate these with the captured revision.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerCaptureIdentity {
    pub snapshot_id: u64,
    pub frame_id: u64,
    pub document_id: u64,
    pub revision: u64,
}

/// Whether a requested capability is produced by this single-document seam.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum LayerUnavailable {
    HostFrameTreeRequired,
    HostRevisionValidationRequired,
    ContentNotCaptured,
    VisibilityNotEstablished,
    HitTestingNotCaptured,
    TopLayerNotCaptured,
    BrowserPaintParityNotEstablished,
    ClipGeometryNotCaptured,
}

/// Feature boundaries of the native evidence. Unsupported features are explicit.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerCapabilities {
    pub frame_tree: LayerUnavailable,
    pub revision_validation: LayerUnavailable,
    pub content: LayerUnavailable,
    pub visibility: LayerUnavailable,
    pub hit_testing: LayerUnavailable,
    pub top_layer: LayerUnavailable,
    pub browser_paint_parity: LayerUnavailable,
    pub clip_geometry: LayerUnavailable,
}

/// Native fragment role, which is not necessarily a DOM element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum LayerFragmentKind {
    BorderBox,
    ImagePaint,
    TextLineContainer,
    Marker,
}

/// Native context evidence. A native context flag does not identify a CSS trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum LayerContextReason {
    Root,
    PositionedZIndex,
    Opacity,
    Transform,
    NativeContextFlag,
}

/// One native rounded clip in the fragment's untransformed border-box frame.
/// Radius pairs are `[horizontal, vertical]` in top-left, top-right,
/// bottom-right, bottom-left order. This does not certify complete clip chains.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerClip {
    /// `[x, y, width, height]` relative to the fragment's border-box origin.
    pub rect: [f32; 4],
    pub radii: [[f32; 2]; 4],
}

/// A paint participant. Fragment and context IDs are scoped to this capture only.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerItem {
    pub fragment_id: usize,
    pub layout_node_id: u32,
    pub source_id: Option<u64>,
    pub source_ancestors: Vec<u64>,
    pub source_ancestors_truncated: bool,
    pub layout_parent: Option<usize>,
    pub paint_parent: Option<usize>,
    pub context_id: usize,
    pub creates_context: bool,
    pub context_reasons: Vec<LayerContextReason>,
    pub native_positioned: bool,
    pub own_opacity: f32,
    /// Product of native ancestor group opacities; not pixel visibility proof.
    pub effective_group_opacity: f32,
    /// A native paint-tree level, not proof of computed CSS z-index applicability.
    pub native_z_index: Option<i32>,
    pub kind: LayerFragmentKind,
    /// Untransformed document CSS-pixel rectangle [x, y, width, height].
    pub border_or_fragment_rect: [f32; 4],
    /// Present only when the producer captured used box metrics.
    pub content_rect: Option<[f32; 4]>,
    /// Document-space transformed corners, clockwise from the top left.
    pub document_quad: [[f32; 2]; 4],
    pub document_bounds: [f32; 4],
    /// CSS 2D affine matrix [a,b,c,d,e,f], accumulated in document space.
    pub world_transform: [f32; 6],
    /// Native clip applied to this box and its subtree, when present.
    pub self_clip: Option<LayerClip>,
    /// Native overflow clip applied to descendants, not this box's own paint.
    pub descendant_overflow_clip: Option<LayerClip>,
    /// Clip-only paint ancestors, scoped to this capture; the chain may be incomplete.
    pub replayed_clip_fragments: Vec<usize>,
    pub replayed_clips_truncated: bool,
}

/// Versioned single-frame producer output. This owns all returned records.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerStackSnapshot {
    pub schema_version: u32,
    pub identity: LayerCaptureIdentity,
    pub viewport_css_px: [f32; 2],
    pub capabilities: LayerCapabilities,
    pub total_items: usize,
    pub items_truncated: bool,
    /// No paint schedule was built because the native fragment work ceiling was exceeded.
    pub work_budget_exceeded: bool,
    pub items: Vec<LayerItem>,
}

fn rect(rect: super::Rect) -> [f32; 4] {
    [rect.x, rect.y, rect.width, rect.height]
}

fn clip(rect: [f32; 4], radii: crate::BorderRadii) -> LayerClip {
    LayerClip {
        rect,
        radii: radii.corners().map(|corner| [corner.h, corner.v]),
    }
}

fn native_fragments<'a>(fragment: &'a Fragment, opacity: f32, out: &mut Vec<(&'a Fragment, f32)>) {
    let effective = opacity * fragment.opacity;
    out.push((fragment, effective));
    for child in fragment.paint_order() {
        native_fragments(&fragment.children[child], effective, out);
    }
}

fn within_work_budget(count: usize, parents: impl Iterator<Item = Option<usize>>) -> bool {
    if count > MAX_ITEMS {
        return false;
    }
    let mut depths = Vec::with_capacity(count);
    for parent in parents {
        let depth = match parent {
            None => 1,
            Some(id) => match depths.get(id) {
                Some(depth) => depth + 1,
                None => return false,
            },
        };
        if depth > MAX_ANCESTORS {
            return false;
        }
        depths.push(depth);
    }
    depths.len() == count
}

fn capabilities() -> LayerCapabilities {
    LayerCapabilities {
        frame_tree: LayerUnavailable::HostFrameTreeRequired,
        revision_validation: LayerUnavailable::HostRevisionValidationRequired,
        content: LayerUnavailable::ContentNotCaptured,
        visibility: LayerUnavailable::VisibilityNotEstablished,
        hit_testing: LayerUnavailable::HitTestingNotCaptured,
        top_layer: LayerUnavailable::TopLayerNotCaptured,
        browser_paint_parity: LayerUnavailable::BrowserPaintParityNotEstablished,
        clip_geometry: LayerUnavailable::ClipGeometryNotCaptured,
    }
}

impl LayoutSnapshot {
    /// Copy at most `max_items` native paint participants, capped at 10,000.
    /// Parent/context IDs may refer to omitted records when truncated. Host-supplied
    /// identity values are not checked against the live document or frame tree.
    /// `max_items` bounds copied output, not layout or schedule work. A separate
    /// fixed ceiling rejects snapshots over 10,000 fragments or depth 64 before
    /// building a paint schedule; it does not bound the prior layout snapshot.
    #[must_use]
    pub fn capture_layer_stack(
        &self,
        identity: LayerCaptureIdentity,
        max_items: usize,
    ) -> LayerStackSnapshot {
        // The layout snapshot is already materialized. Refuse additional paint-tree
        // work if its fragment count or layout depth exceeds our fixed ceiling.
        let total_fragments = self.fragments().len();
        if !within_work_budget(total_fragments, self.fragments().iter().map(|f| f.parent)) {
            return LayerStackSnapshot {
                schema_version: 1,
                identity,
                viewport_css_px: [self.viewport().0, self.viewport().1],
                capabilities: capabilities(),
                total_items: total_fragments,
                items_truncated: total_fragments != 0,
                work_budget_exceeded: true,
                items: Vec::new(),
            };
        }
        let stack = self.paint_stack();
        let total_items = stack.items.len();
        let mut native = Vec::with_capacity(total_items);
        native_fragments(self.galley(), 1.0, &mut native);
        let items: Vec<_> = stack
            .items
            .into_iter()
            .take(max_items.min(MAX_ITEMS))
            .map(|item| {
                let fragment = &self.fragments()[item.fragment_index];
                let (native_fragment, effective_group_opacity) = native[item.fragment_index];
                let mut context_reasons = Vec::new();
                if item.paint_parent.is_none() {
                    context_reasons.push(LayerContextReason::Root);
                }
                if native_fragment.is_positioned && native_fragment.z_index.is_some() {
                    context_reasons.push(LayerContextReason::PositionedZIndex);
                }
                if native_fragment.opacity < 1.0 {
                    context_reasons.push(LayerContextReason::Opacity);
                }
                if matches!(
                    &native_fragment.content,
                    FragmentContent::Box {
                        transform: Some(_),
                        ..
                    }
                ) {
                    context_reasons.push(LayerContextReason::Transform);
                }
                if native_fragment.establishes_stacking_context {
                    context_reasons.push(LayerContextReason::NativeContextFlag);
                }
                let kind = match fragment.kind {
                    GeometryKind::BorderBox => LayerFragmentKind::BorderBox,
                    GeometryKind::ImagePaint => LayerFragmentKind::ImagePaint,
                    GeometryKind::TextLineContainer => LayerFragmentKind::TextLineContainer,
                    GeometryKind::Marker => LayerFragmentKind::Marker,
                };
                let ancestor_len = fragment.source_ancestors.len();
                let clip_len = item.replayed_clips.len();
                LayerItem {
                    fragment_id: item.fragment_index,
                    layout_node_id: fragment.layout_node_id.0,
                    source_id: fragment.source_id.map(|id| id.0),
                    source_ancestors: fragment
                        .source_ancestors
                        .iter()
                        .take(MAX_ANCESTORS)
                        .map(|id| id.0)
                        .collect(),
                    source_ancestors_truncated: ancestor_len > MAX_ANCESTORS,
                    layout_parent: fragment.parent,
                    paint_parent: item.paint_parent,
                    context_id: item.context,
                    creates_context: item.creates_context,
                    context_reasons,
                    native_positioned: native_fragment.is_positioned,
                    own_opacity: native_fragment.opacity,
                    effective_group_opacity,
                    native_z_index: item.native_z_index,
                    kind,
                    border_or_fragment_rect: rect(fragment.rect),
                    content_rect: fragment
                        .used_box
                        .map(|metrics| rect(metrics.content_rect(fragment.rect))),
                    document_quad: fragment.quad.map(|point| [point.x, point.y]),
                    document_bounds: rect(fragment.transformed_bounds),
                    world_transform: fragment.world_transform,
                    self_clip: native_fragment.clip.map(|value| {
                        clip([value.x, value.y, value.width, value.height], value.radii)
                    }),
                    descendant_overflow_clip: native_fragment.overflow_clip.map(|value| {
                        clip([value.x, value.y, value.width, value.height], value.radii)
                    }),
                    replayed_clip_fragments: item
                        .replayed_clips
                        .into_iter()
                        .take(MAX_ANCESTORS)
                        .collect(),
                    replayed_clips_truncated: clip_len > MAX_ANCESTORS,
                }
            })
            .collect();
        LayerStackSnapshot {
            schema_version: 1,
            identity,
            viewport_css_px: [self.viewport().0, self.viewport().1],
            capabilities: capabilities(),
            total_items,
            items_truncated: items.len() < total_items,
            work_budget_exceeded: false,
            items,
        }
    }
}

#[cfg(test)]
mod budget_tests {
    use super::*;
    #[test]
    fn bounds_fragment_count_and_depth_before_paint_work() {
        assert!(within_work_budget(3, [None, Some(0), Some(1)].into_iter()));
        assert!(!within_work_budget(MAX_ITEMS + 1, std::iter::empty()));
        assert!(!within_work_budget(2, [None, Some(2)].into_iter()));
        assert!(!within_work_budget(
            MAX_ANCESTORS + 1,
            (0..=MAX_ANCESTORS).map(|i| i.checked_sub(1))
        ));
    }
}
