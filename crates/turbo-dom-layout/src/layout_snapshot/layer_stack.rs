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

/// Host-certified backdrop kind on a native top-layer pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum LayerBackdropKind {
    ModalDialog,
    Popover,
    Fullscreen,
}

/// Native boxgen top-layer pair. This is not browser membership or paint proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerNativeTopLayerBox {
    /// Pair position in native boxgen output, before paint scheduling.
    pub ordinal: usize,
    pub owner_layout_node_id: u32,
    pub is_backdrop: bool,
    /// Rank supplied by the host, if any.
    pub host_rank: Option<usize>,
    /// Whether all emitted ranks were present and unique and used for sorting.
    pub host_ranks_applied: bool,
    /// Host-certified backdrop kind: `None` when the host supplied only a rank.
    pub backdrop_kind: Option<LayerBackdropKind>,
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
    FixedPosition,
    StickyPosition,
    Isolation,
    Containment,
    Filter,
    BackdropFilter,
    Perspective,
    ClipPath,
    MaskImage,
    BlendMode,
    WillChange,
    PresentedStyle,
    NativeInFlowZIndex,
    IndividualIdentityTransform,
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

/// Bounded post-boxgen native z-index style text, not authored CSS or a browser-computed value.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum LayerNativeZIndexStyle {
    Absent,
    Value(String),
    OmittedTooLong,
    Unavailable,
}

/// Whether the native box is positioned or an actual flex/grid layout child.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum LayerNativeZIndexApplicability {
    Applies,
    DoesNotApply,
    Unavailable,
}

/// Native box-style visibility keyword, separate from opacity and pixel coverage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum LayerNativeVisibility {
    DefaultVisible,
    Visible,
    Hidden,
    Collapse,
    Other,
    Unavailable,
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
    /// Whether detailed native box-style predicates were joined unambiguously.
    pub native_style_context_reasons_available: bool,
    pub native_positioned: bool,
    /// Native visibility keyword; it does not prove pixel visibility or hits.
    pub native_visibility: LayerNativeVisibility,
    /// Only meaningful when native style evidence is available.
    pub native_top_layer: Option<LayerNativeTopLayerBox>,
    pub own_opacity: f32,
    /// Product of native ancestor group opacities; not pixel visibility proof.
    pub effective_group_opacity: f32,
    /// A native paint-tree level, not proof of computed CSS z-index applicability.
    pub native_z_index: Option<i32>,
    /// Value on the native post-boxgen style, capped at 128 UTF-8 bytes.
    pub native_z_index_style: LayerNativeZIndexStyle,
    /// Native formatting eligibility, independent of whether the value is auto.
    pub native_z_index_applicability: LayerNativeZIndexApplicability,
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

#[cfg(test)]
pub(super) fn test_only_capabilities() -> LayerCapabilities {
    capabilities()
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

fn base_context_reasons(native_fragment: &Fragment, root: bool) -> Vec<LayerContextReason> {
    let mut context_reasons = Vec::new();
    if root {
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
    context_reasons
}

impl LayoutSnapshot {
    fn append_native_context_reasons(
        &self,
        fragment: &super::SnapshotFragment,
        native_fragment: &Fragment,
        native_style_context_reasons_available: bool,
        context_reasons: &mut Vec<LayerContextReason>,
    ) {
        if native_fragment.establishes_stacking_context {
            context_reasons.push(LayerContextReason::NativeContextFlag);
            if !native_fragment.is_positioned && native_fragment.z_index.is_some() {
                context_reasons.push(LayerContextReason::NativeInFlowZIndex);
            }
            if native_style_context_reasons_available {
                use crate::layout::paint::{
                    CONTEXT_BACKDROP_FILTER, CONTEXT_BLEND, CONTEXT_CLIP_PATH, CONTEXT_CONTAINMENT,
                    CONTEXT_FILTER, CONTEXT_FIXED, CONTEXT_INDIVIDUAL_IDENTITY, CONTEXT_ISOLATION,
                    CONTEXT_MASK_IMAGE, CONTEXT_PERSPECTIVE, CONTEXT_PRESENTATION, CONTEXT_STICKY,
                    CONTEXT_WILL_CHANGE,
                };
                let bits = self.native_context_reasons[&fragment.layout_node_id.0].flags;
                for (bit, reason) in [
                    (CONTEXT_FIXED, LayerContextReason::FixedPosition),
                    (CONTEXT_STICKY, LayerContextReason::StickyPosition),
                    (CONTEXT_ISOLATION, LayerContextReason::Isolation),
                    (CONTEXT_CONTAINMENT, LayerContextReason::Containment),
                    (CONTEXT_FILTER, LayerContextReason::Filter),
                    (CONTEXT_BACKDROP_FILTER, LayerContextReason::BackdropFilter),
                    (CONTEXT_PERSPECTIVE, LayerContextReason::Perspective),
                    (CONTEXT_CLIP_PATH, LayerContextReason::ClipPath),
                    (CONTEXT_MASK_IMAGE, LayerContextReason::MaskImage),
                    (CONTEXT_BLEND, LayerContextReason::BlendMode),
                    (CONTEXT_WILL_CHANGE, LayerContextReason::WillChange),
                    (CONTEXT_PRESENTATION, LayerContextReason::PresentedStyle),
                    (
                        CONTEXT_INDIVIDUAL_IDENTITY,
                        LayerContextReason::IndividualIdentityTransform,
                    ),
                ] {
                    if bits & bit != 0 {
                        context_reasons.push(reason);
                    }
                }
            }
        }
    }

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
        let mut border_counts = std::collections::BTreeMap::<u32, usize>::new();
        for fragment in self.fragments() {
            if fragment.kind == GeometryKind::BorderBox {
                *border_counts.entry(fragment.layout_node_id.0).or_default() += 1;
            }
        }
        let items: Vec<_> = stack
            .items
            .into_iter()
            .take(max_items.min(MAX_ITEMS))
            .map(|item| {
                let fragment = &self.fragments()[item.fragment_index];
                let (native_fragment, effective_group_opacity) = native[item.fragment_index];
                let mut context_reasons =
                    base_context_reasons(native_fragment, item.paint_parent.is_none());
                let native_style_context_reasons_available = fragment.kind
                    == GeometryKind::BorderBox
                    && border_counts.get(&fragment.layout_node_id.0) == Some(&1)
                    && self
                        .native_context_reasons
                        .get(&fragment.layout_node_id.0)
                        .is_some_and(|bits| {
                            (bits.flags & (1 << 12) != 0) == native_fragment.is_positioned
                        });
                self.append_native_context_reasons(
                    fragment,
                    native_fragment,
                    native_style_context_reasons_available,
                    &mut context_reasons,
                );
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
                    native_style_context_reasons_available,
                    native_positioned: native_fragment.is_positioned,
                    native_visibility: if native_style_context_reasons_available {
                        self.native_context_reasons[&fragment.layout_node_id.0].visibility
                    } else {
                        LayerNativeVisibility::Unavailable
                    },
                    native_top_layer: if native_style_context_reasons_available {
                        self.native_context_reasons[&fragment.layout_node_id.0]
                            .top_layer
                            .map(|top| LayerNativeTopLayerBox {
                                ordinal: top.ordinal,
                                owner_layout_node_id: top.owner.0,
                                is_backdrop: top.backdrop,
                                host_rank: top.host_rank,
                                host_ranks_applied: top.ranks_applied,
                                backdrop_kind: top.backdrop_kind.map(|kind| match kind {
                                    crate::NativeTopLayerBackdrop::ModalDialog => {
                                        LayerBackdropKind::ModalDialog
                                    }
                                    crate::NativeTopLayerBackdrop::Transparent => {
                                        LayerBackdropKind::Popover
                                    }
                                    crate::NativeTopLayerBackdrop::Fullscreen => {
                                        LayerBackdropKind::Fullscreen
                                    }
                                }),
                            })
                    } else {
                        None
                    },
                    own_opacity: native_fragment.opacity,
                    effective_group_opacity,
                    native_z_index: item.native_z_index,
                    native_z_index_style: if native_style_context_reasons_available {
                        self.native_context_reasons[&fragment.layout_node_id.0]
                            .z_index_style
                            .clone()
                    } else {
                        LayerNativeZIndexStyle::Unavailable
                    },
                    native_z_index_applicability: if native_style_context_reasons_available {
                        if self.native_context_reasons[&fragment.layout_node_id.0].z_index_applies {
                            LayerNativeZIndexApplicability::Applies
                        } else {
                            LayerNativeZIndexApplicability::DoesNotApply
                        }
                    } else {
                        LayerNativeZIndexApplicability::Unavailable
                    },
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
    fn captures_native_style_context_causes_and_refuses_missing_provenance() {
        use crate::live::testing;
        let html = "<!doctype html><body><div id=f style='position:fixed;width:10px;height:10px'></div><div id=s style='position:sticky;top:0;width:10px;height:10px'></div><div id=i style='isolation:isolate;contain:paint;filter:blur(1px);will-change:transform;width:10px;height:10px'></div><div id=n style='width:10px;height:10px'></div></body>";
        let (tree, mut snapshot, _) = testing::layout(html, "", (400.0, 400.0), Some(1.0));
        let identity = LayerCaptureIdentity {
            snapshot_id: 1,
            frame_id: 2,
            document_id: 3,
            revision: 4,
        };
        let capture = snapshot.capture_layer_stack(identity.clone(), 10_000);
        let find = |name| {
            let id = testing::id(&tree, name).0;
            capture
                .items
                .iter()
                .find(|item| {
                    item.source_id == Some(id) && item.kind == LayerFragmentKind::BorderBox
                })
                .unwrap()
        };
        assert!(find("#f")
            .context_reasons
            .contains(&LayerContextReason::FixedPosition));
        assert!(find("#s")
            .context_reasons
            .contains(&LayerContextReason::StickyPosition));
        for reason in [
            LayerContextReason::Isolation,
            LayerContextReason::Containment,
            LayerContextReason::Filter,
            LayerContextReason::WillChange,
        ] {
            assert!(find("#i").context_reasons.contains(&reason), "{reason:?}");
        }
        assert!(!find("#n").creates_context);
        let node = find("#i").layout_node_id;
        assert!(find("#i").native_style_context_reasons_available);
        let duplicate = snapshot
            .fragments
            .iter()
            .find(|fragment| {
                fragment.layout_node_id.0 == node && fragment.kind == GeometryKind::BorderBox
            })
            .unwrap()
            .clone();
        snapshot.fragments.push(duplicate);
        let ambiguous = snapshot.capture_layer_stack(identity.clone(), 10_000);
        assert!(
            !ambiguous
                .items
                .iter()
                .find(
                    |item| item.layout_node_id == node && item.kind == LayerFragmentKind::BorderBox
                )
                .unwrap()
                .native_style_context_reasons_available
        );
        snapshot.fragments.pop();
        snapshot
            .native_context_reasons
            .get_mut(&node)
            .unwrap()
            .flags ^= 1 << 12;
        let mismatch = snapshot.capture_layer_stack(identity.clone(), 10_000);
        assert!(
            !mismatch
                .items
                .iter()
                .find(
                    |item| item.layout_node_id == node && item.kind == LayerFragmentKind::BorderBox
                )
                .unwrap()
                .native_style_context_reasons_available
        );
        snapshot.native_context_reasons.remove(&node);
        let capture = snapshot.capture_layer_stack(identity, 10_000);
        let item = capture
            .items
            .iter()
            .find(|item| item.layout_node_id == node && item.kind == LayerFragmentKind::BorderBox)
            .unwrap();
        assert!(!item.native_style_context_reasons_available);
        assert_eq!(
            item.native_z_index_style,
            LayerNativeZIndexStyle::Unavailable
        );
        assert_eq!(item.native_visibility, LayerNativeVisibility::Unavailable);
        assert_eq!(
            item.native_z_index_applicability,
            LayerNativeZIndexApplicability::Unavailable
        );
        assert!(item
            .context_reasons
            .contains(&LayerContextReason::NativeContextFlag));
        assert!(!item
            .context_reasons
            .contains(&LayerContextReason::Isolation));
    }

    #[test]
    fn literal_individual_identity_keeps_fixed_owner_context() {
        use crate::live::testing;
        let html = "<!doctype html><body style='margin:0'><div id=o style='display:block;position:relative;left:5px;width:100px;height:80px;translate:0px'><div id=c style='position:fixed;left:7px;top:9px;width:10px;height:10px'></div></div></body>";
        let (tree, snapshot, _) = testing::layout(html, "", (400.0, 400.0), Some(1.0));
        let capture = snapshot.capture_layer_stack(
            LayerCaptureIdentity {
                snapshot_id: 1,
                frame_id: 2,
                document_id: 3,
                revision: 4,
            },
            10_000,
        );
        let id = testing::id(&tree, "#o").0;
        let item = capture
            .items
            .iter()
            .find(|item| item.source_id == Some(id) && item.kind == LayerFragmentKind::BorderBox)
            .unwrap();
        assert!(item.creates_context);
        assert!(item
            .context_reasons
            .contains(&LayerContextReason::IndividualIdentityTransform));
    }

    #[test]
    fn isolation_keeps_high_child_below_cover_like_chrome158() {
        use crate::live::testing;
        let html = "<!doctype html><body style='margin:0'><div id=i style='position:absolute;isolation:isolate;width:100px;height:100px'><div id=child style='position:absolute;z-index:999;width:100px;height:100px;background:red'></div></div><div id=cover style='position:absolute;z-index:1;width:100px;height:100px;background:blue'></div></body>";
        let (tree, snapshot, _) = testing::layout(html, "", (128.0, 256.0), Some(1.0));
        let capture = snapshot.capture_layer_stack(
            LayerCaptureIdentity {
                snapshot_id: 1,
                frame_id: 2,
                document_id: 3,
                revision: 4,
            },
            10_000,
        );
        let index = |selector| {
            let id = testing::id(&tree, selector).0;
            capture
                .items
                .iter()
                .position(|item| {
                    item.source_id == Some(id) && item.kind == LayerFragmentKind::BorderBox
                })
                .unwrap()
        };
        assert!(capture.items[index("#i")]
            .context_reasons
            .contains(&LayerContextReason::Isolation));
        assert!(index("#child") < index("#cover"));
    }

    #[test]
    fn in_flow_flex_and_grid_z_index_have_native_reasons() {
        use crate::live::testing;
        let html = "<!doctype html><body><div style='display:flex'><div id=f style='z-index:2;width:20px;height:20px'></div></div><div style='display:grid'><div id=g style='z-index:3;width:20px;height:20px'></div></div><div id=n style='opacity:.5;isolation:isolate;z-index:9;width:20px;height:20px'></div></body>";
        let (tree, snapshot, _) = testing::layout(html, "", (400.0, 400.0), Some(1.0));
        let capture = snapshot.capture_layer_stack(
            LayerCaptureIdentity {
                snapshot_id: 1,
                frame_id: 2,
                document_id: 3,
                revision: 4,
            },
            10_000,
        );
        for selector in ["#f", "#g"] {
            let id = testing::id(&tree, selector).0;
            let item = capture
                .items
                .iter()
                .find(|item| {
                    item.source_id == Some(id) && item.kind == LayerFragmentKind::BorderBox
                })
                .unwrap();
            assert!(!item.native_positioned);
            assert_eq!(
                item.native_z_index_applicability,
                LayerNativeZIndexApplicability::Applies
            );
            assert!(matches!(
                item.native_z_index_style,
                LayerNativeZIndexStyle::Value(_)
            ));
            assert!(
                item.context_reasons
                    .contains(&LayerContextReason::NativeInFlowZIndex),
                "{selector}: {:?}",
                item.context_reasons
            );
        }
        let id = testing::id(&tree, "#n").0;
        let item = capture
            .items
            .iter()
            .find(|item| item.source_id == Some(id) && item.kind == LayerFragmentKind::BorderBox)
            .unwrap();
        assert!(!item
            .context_reasons
            .contains(&LayerContextReason::NativeInFlowZIndex));
        assert_eq!(item.native_z_index, None);
        assert_eq!(
            item.native_z_index_style,
            LayerNativeZIndexStyle::Value("9".into())
        );
        assert_eq!(
            item.native_z_index_applicability,
            LayerNativeZIndexApplicability::DoesNotApply
        );
    }

    #[test]
    fn native_z_index_uses_formatting_parent_and_distinguishes_auto() {
        use crate::live::testing;
        let html = "<!doctype html><body><div style='display:flex'><div style='display:contents'><div id=f style='z-index:5;width:20px;height:20px'></div></div><div id=p style='position:relative;z-index:4;width:20px;height:20px'></div></div><div id=a style='position:absolute;z-index:auto;width:20px;height:20px'></div></body>";
        let (tree, snapshot, _) = testing::layout(html, "", (400.0, 400.0), Some(1.0));
        let capture = snapshot.capture_layer_stack(
            LayerCaptureIdentity {
                snapshot_id: 1,
                frame_id: 2,
                document_id: 3,
                revision: 4,
            },
            10_000,
        );
        let item = |selector| {
            let id = testing::id(&tree, selector).0;
            capture
                .items
                .iter()
                .find(|item| {
                    item.source_id == Some(id) && item.kind == LayerFragmentKind::BorderBox
                })
                .unwrap()
        };
        assert_eq!(
            item("#f").native_z_index_applicability,
            LayerNativeZIndexApplicability::Applies
        );
        assert_eq!(
            item("#f").native_z_index_style,
            LayerNativeZIndexStyle::Value("5".into())
        );
        assert_eq!(item("#f").native_z_index, Some(5));
        assert_eq!(
            item("#p").native_z_index_applicability,
            LayerNativeZIndexApplicability::Applies
        );
        assert_eq!(
            item("#p").native_z_index_style,
            LayerNativeZIndexStyle::Value("4".into())
        );
        assert_eq!(item("#p").native_z_index, Some(4));
        assert_eq!(
            item("#a").native_z_index_applicability,
            LayerNativeZIndexApplicability::Applies
        );
        assert_eq!(
            item("#a").native_z_index_style,
            LayerNativeZIndexStyle::Value("auto".into())
        );
        assert_eq!(item("#a").native_z_index, None);
        #[cfg(feature = "serde")]
        {
            let json = serde_json::to_value(&capture).unwrap();
            let items = json["items"].as_array().unwrap();
            let id = testing::id(&tree, "#f").0;
            let item = items.iter().find(|item| item["source_id"] == id).unwrap();
            assert_eq!(item["native_z_index_style"]["value"], "5");
            assert_eq!(item["native_z_index_applicability"], "applies");
        }
    }

    #[test]
    fn top_layer_box_keeps_post_boxgen_context_provenance() {
        fn mark(
            nodes: &mut [crate::StyledNode],
            target: turbo_dom::Handle,
            path: &mut Vec<usize>,
        ) -> Option<Vec<usize>> {
            for (index, node) in nodes.iter_mut().enumerate() {
                path.push(index);
                if let crate::StyledNode::Element(element) = node {
                    if element.source == Some(target) {
                        element.style = element.style.clone().with_native_top_layer_order(0);
                        return Some(path.clone());
                    }
                    if let Some(found) = mark(&mut element.children, target, path) {
                        return Some(found);
                    }
                }
                path.pop();
            }
            None
        }
        let tree = crate::parse_html_tree("<body><div style='transform:scale(2)'><dialog id=a style='isolation:isolate;width:20px;height:20px'></dialog></div></body>");
        let target = tree.query_selector("#a").unwrap();
        let mut styled = crate::style_html_tree(&tree, "", 300.0, &crate::HtmlOptions::default());
        let path = mark(&mut styled, target, &mut Vec::new()).unwrap();
        let fonts = crate::FontRegistry::new();
        let images = crate::layout::ImageCtx::none();
        let inputs = super::super::SnapshotInputs {
            width: 300.0,
            height: 300.0,
            fonts: &fonts,
            images: &images,
        };
        let mut snapshot = super::super::snapshot_styled_tree(
            &styled,
            &[super::super::SourceIdentity {
                id: super::super::SourceId(55),
                path,
            }],
            &inputs,
            &mut crate::Diagnostics::default(),
        )
        .unwrap();
        let capture = snapshot.capture_layer_stack(
            LayerCaptureIdentity {
                snapshot_id: 1,
                frame_id: 2,
                document_id: 3,
                revision: 4,
            },
            10_000,
        );
        let item = capture
            .items
            .iter()
            .find(|item| item.source_id == Some(55) && item.kind == LayerFragmentKind::BorderBox)
            .unwrap();
        assert!(item.native_style_context_reasons_available);
        let owner = item.native_top_layer.unwrap();
        assert_eq!(
            (
                owner.ordinal,
                owner.owner_layout_node_id,
                owner.is_backdrop,
                owner.host_rank,
                owner.host_ranks_applied
            ),
            (0, item.layout_node_id, false, Some(0), true)
        );
        let backdrop = capture
            .items
            .iter()
            .find_map(|item| item.native_top_layer.filter(|e| e.is_backdrop))
            .unwrap();
        assert_eq!(
            (
                backdrop.ordinal,
                backdrop.owner_layout_node_id,
                backdrop.host_rank,
                backdrop.host_ranks_applied
            ),
            (0, item.layout_node_id, Some(0), true)
        );
        assert_eq!(
            item.native_z_index_style,
            LayerNativeZIndexStyle::Value("2147483647".into())
        );
        assert!(item
            .context_reasons
            .contains(&LayerContextReason::Isolation));
        let limited = snapshot.capture_layer_stack(
            LayerCaptureIdentity {
                snapshot_id: 1,
                frame_id: 2,
                document_id: 3,
                revision: 4,
            },
            1,
        );
        assert!(limited.items_truncated);
        let owner_id = item.layout_node_id;
        let duplicate = snapshot
            .fragments
            .iter()
            .find(|f| f.layout_node_id.0 == owner_id && f.kind == GeometryKind::BorderBox)
            .unwrap()
            .clone();
        snapshot.fragments.push(duplicate);
        let ambiguous = snapshot.capture_layer_stack(
            LayerCaptureIdentity {
                snapshot_id: 1,
                frame_id: 2,
                document_id: 3,
                revision: 4,
            },
            10_000,
        );
        assert!(ambiguous
            .items
            .iter()
            .filter(|item| item.layout_node_id == owner_id)
            .all(|item| item.native_top_layer.is_none()));
    }

    #[test]
    fn native_z_index_text_is_bounded_before_capture() {
        let element = crate::StyledNode::Element(crate::StyledElement {
            tag: crate::Tag::Html("div".into()),
            attrs: vec![],
            style: crate::ComputedStyle::from_pairs([
                ("z-index", "7".repeat(129)),
                ("display", "block".into()),
            ]),
            children: vec![],
            source: None,
        });
        let root = crate::layout::boxgen::build_box_tree(&[element]);
        let evidence = super::super::native_context_reasons(&root);
        assert!(evidence
            .values()
            .any(|value| value.z_index_style == LayerNativeZIndexStyle::OmittedTooLong));
    }

    #[test]
    fn native_visibility_is_separate_from_group_opacity_and_display() {
        use crate::live::testing;
        let html = "<!doctype html><body><div id=p style='visibility:hidden;opacity:.5;width:20px;height:20px'><div id=c style='visibility:visible;width:10px;height:10px'></div></div><div id=x style='visibility:collapse;width:10px;height:10px'></div><div id=z style='opacity:0;width:10px;height:10px'></div><div id=n style='display:none'></div></body>";
        let (tree, snapshot, _) = testing::layout(html, "", (400.0, 400.0), Some(1.0));
        let capture = snapshot.capture_layer_stack(
            LayerCaptureIdentity {
                snapshot_id: 1,
                frame_id: 2,
                document_id: 3,
                revision: 4,
            },
            10_000,
        );
        let item = |selector| {
            let id = testing::id(&tree, selector).0;
            capture
                .items
                .iter()
                .find(|item| {
                    item.source_id == Some(id) && item.kind == LayerFragmentKind::BorderBox
                })
                .unwrap()
        };
        assert_eq!(item("#p").native_visibility, LayerNativeVisibility::Hidden);
        assert_eq!(item("#c").native_visibility, LayerNativeVisibility::Visible);
        assert_eq!(item("#c").effective_group_opacity, 0.5);
        assert_eq!(
            item("#x").native_visibility,
            LayerNativeVisibility::Collapse
        );
        assert!(matches!(
            item("#z").native_visibility,
            LayerNativeVisibility::Visible | LayerNativeVisibility::DefaultVisible
        ));
        assert_eq!(item("#z").effective_group_opacity, 0.0);
        let none = testing::id(&tree, "#n").0;
        assert!(!capture
            .items
            .iter()
            .any(|item| item.source_id == Some(none)));
    }

    #[test]
    fn native_visibility_uses_css_whitespace_only() {
        for (value, expected) in [
            ("\thidden\n", LayerNativeVisibility::Hidden),
            ("hidden\u{a0}", LayerNativeVisibility::Other),
            ("hidden\u{b}", LayerNativeVisibility::Other),
        ] {
            let element = crate::StyledNode::Element(crate::StyledElement {
                tag: crate::Tag::Html("div".into()),
                attrs: vec![],
                style: crate::ComputedStyle::from_pairs([
                    ("display", "block"),
                    ("visibility", value),
                ]),
                children: vec![],
                source: None,
            });
            let root = crate::layout::boxgen::build_box_tree(&[element]);
            let evidence = super::super::native_context_reasons(&root);
            assert!(
                evidence.values().any(|entry| entry.visibility == expected),
                "{value:?}"
            );
        }
    }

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
