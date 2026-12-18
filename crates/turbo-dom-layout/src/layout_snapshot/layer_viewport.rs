//! Bounded native AABB observations; not clipped or pixel visibility.
use std::collections::BTreeSet;

use super::{LayerCaptureIdentity, LayerStackSnapshot};

/// Host assertion about nested scroll in the captured local document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum LayerNestedScrollEvidence {
    /// The host verified every relevant nested scroll offset was zero at this revision.
    AllZero,
    Unavailable,
}

/// Relation between the native transformed AABB and the local viewport rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum LayerViewportAabbRelation {
    Outside,
    Intersects,
    Empty,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerViewportAabbItem {
    pub fragment_id: usize,
    pub relation: LayerViewportAabbRelation,
}

/// Native local-viewport AABB evidence only; not a clipped or visible-region proof.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerViewportAabbBatch {
    pub identity: LayerCaptureIdentity,
    pub items: Vec<LayerViewportAabbItem>,
    pub items_truncated: bool,
    pub capture_truncated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LayerViewportAabbError {
    #[error("viewport evidence identity does not match the capture")]
    IdentityMismatch,
    #[error("nested scroll evidence is unavailable")]
    NestedScrollUnavailable,
    #[error("viewport or root scroll is invalid")]
    InvalidViewport,
    #[error("nonzero root scroll is not represented by this native snapshot")]
    RootScrollUnavailable,
    #[error("layer capture is unavailable or malformed")]
    CaptureUnavailable,
}

impl LayerStackSnapshot {
    /// Compare captured native document-space AABBs with this frame's viewport.
    /// The zero root scroll and complete zero-nested-scroll assertion must come
    /// from the same host document revision as `identity`; matching labels alone
    /// cannot verify that assertion. Nonzero root scroll is unavailable because
    /// fixed and sticky fragments need per-fragment scroll handling. Touching only an edge is Outside. Empty geometry is
    /// distinct. Rotated shapes use their AABB, and frame, CSS and overflow clips,
    /// raster rounding, effects, occlusion and actual pixel visibility are excluded.
    /// At most 1,024 captured items are returned in native paint order.
    pub fn native_viewport_aabb_observations(
        &self,
        identity: &LayerCaptureIdentity,
        root_scroll: [f64; 2],
        nested_scroll: LayerNestedScrollEvidence,
        max_items: usize,
    ) -> Result<LayerViewportAabbBatch, LayerViewportAabbError> {
        if identity != &self.identity {
            return Err(LayerViewportAabbError::IdentityMismatch);
        }
        if nested_scroll != LayerNestedScrollEvidence::AllZero {
            return Err(LayerViewportAabbError::NestedScrollUnavailable);
        }
        let [width, height] = self.viewport_css_px.map(f64::from);
        validate_viewport_dimensions(width, height, root_scroll)?;
        if root_scroll != [0.0, 0.0] {
            return Err(LayerViewportAabbError::RootScrollUnavailable);
        }
        self.validate_viewport_capture()?;
        let limit = max_items.min(1024);
        let items = self
            .items
            .iter()
            .take(limit)
            .map(|item| {
                let relation = viewport_relation(item.document_bounds, root_scroll, width, height);
                LayerViewportAabbItem {
                    fragment_id: item.fragment_id,
                    relation,
                }
            })
            .collect();
        Ok(LayerViewportAabbBatch {
            identity: self.identity.clone(),
            items,
            items_truncated: self.items.len() > limit,
            capture_truncated: self.items_truncated,
        })
    }
    fn validate_viewport_capture(&self) -> Result<(), LayerViewportAabbError> {
        if self.work_budget_exceeded
            || self.items.len() > 10_000
            || self.total_items < self.items.len()
            || self.items_truncated != (self.total_items > self.items.len())
        {
            return Err(LayerViewportAabbError::CaptureUnavailable);
        }
        let mut seen = BTreeSet::new();
        for item in &self.items {
            if item.fragment_id >= self.total_items || !seen.insert(item.fragment_id) {
                return Err(LayerViewportAabbError::CaptureUnavailable);
            }
        }
        Ok(())
    }
}

fn validate_viewport_dimensions(
    width: f64,
    height: f64,
    root_scroll: [f64; 2],
) -> Result<(), LayerViewportAabbError> {
    if !width.is_finite()
        || !height.is_finite()
        || width <= 0.0
        || height <= 0.0
        || root_scroll.into_iter().any(|value| !value.is_finite())
    {
        return Err(LayerViewportAabbError::InvalidViewport);
    }
    Ok(())
}

fn viewport_relation(
    bounds: [f32; 4],
    root_scroll: [f64; 2],
    width: f64,
    height: f64,
) -> LayerViewportAabbRelation {
    let [x, y, w, h] = bounds.map(f64::from);
    if [x, y, w, h].into_iter().any(|value| !value.is_finite()) || w < 0.0 || h < 0.0 {
        LayerViewportAabbRelation::Unavailable
    } else if w == 0.0 || h == 0.0 {
        LayerViewportAabbRelation::Empty
    } else {
        translated_viewport_relation([x, y, w, h], root_scroll, width, height)
    }
}

fn translated_viewport_relation(
    [x, y, w, h]: [f64; 4],
    root_scroll: [f64; 2],
    width: f64,
    height: f64,
) -> LayerViewportAabbRelation {
    let left = x - root_scroll[0];
    let top = y - root_scroll[1];
    let right = left + w;
    let bottom = top + h;
    if [left, top, right, bottom]
        .into_iter()
        .any(|value| !value.is_finite())
    {
        LayerViewportAabbRelation::Unavailable
    } else if right <= 0.0 || bottom <= 0.0 || left >= width || top >= height {
        LayerViewportAabbRelation::Outside
    } else {
        LayerViewportAabbRelation::Intersects
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout_snapshot::LayerFragmentKind;
    use crate::live::testing;

    fn identity() -> LayerCaptureIdentity {
        LayerCaptureIdentity {
            snapshot_id: 1,
            frame_id: 2,
            document_id: 3,
            revision: 4,
        }
    }

    #[test]
    fn observes_local_aabbs_with_host_root_scroll_and_explicit_limits() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='position:absolute;left:95px;top:10px;width:10px;height:10px'></div><div id=b style='position:absolute;left:100px;top:30px;width:10px;height:10px'></div><div id=e style='position:absolute;left:20px;top:50px;width:0;height:10px'></div></body>";
        let (tree, snapshot, _) = testing::layout(html, "", (100.0, 100.0), Some(1.0));
        let stack = snapshot.capture_layer_stack(identity(), 10_000);
        let observations = stack
            .native_viewport_aabb_observations(
                &identity(),
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                1024,
            )
            .unwrap();
        let relation = |selector| {
            let source = testing::id(&tree, selector).0;
            let item = stack
                .items
                .iter()
                .find(|item| {
                    item.source_id == Some(source) && item.kind == LayerFragmentKind::BorderBox
                })
                .unwrap();
            observations
                .items
                .iter()
                .find(|entry| entry.fragment_id == item.fragment_id)
                .unwrap()
                .relation
        };
        assert_eq!(relation("#a"), LayerViewportAabbRelation::Intersects);
        assert_eq!(relation("#b"), LayerViewportAabbRelation::Outside);
        assert_eq!(relation("#e"), LayerViewportAabbRelation::Empty);
        assert_eq!(
            stack.native_viewport_aabb_observations(
                &identity(),
                [5.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                1024
            ),
            Err(LayerViewportAabbError::RootScrollUnavailable)
        );
        let truncated = stack
            .native_viewport_aabb_observations(
                &identity(),
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                0,
            )
            .unwrap();
        assert!(truncated.items.is_empty() && truncated.items_truncated);
        assert!(!truncated.capture_truncated);
        let partial = snapshot.capture_layer_stack(identity(), 1);
        let observed = partial
            .native_viewport_aabb_observations(
                &identity(),
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                1,
            )
            .unwrap();
        assert!(observed.capture_truncated);
        assert!(!observed.items_truncated);
    }

    #[test]
    fn refuses_root_scroll_for_fixed_sticky_and_transformed_fixed() {
        for html in [
            "<body><div style='position:fixed;left:1px;top:2px;width:10px;height:10px'></div></body>",
            "<body><div style='position:sticky;top:0;width:10px;height:10px'></div></body>",
            "<body><div style='position:absolute;left:20px;top:20px;width:100px;height:80px;transform:translate(1px,2px)'><div style='position:fixed;left:5px;top:7px;width:10px;height:10px'></div></div></body>",
        ] {
            let (_, snapshot, _) = testing::layout(html, "", (200.0, 200.0), Some(1.0));
            let stack = snapshot.capture_layer_stack(identity(), 10_000);
            assert_eq!(stack.native_viewport_aabb_observations(&identity(), [0.0, 1.0], LayerNestedScrollEvidence::AllZero, 1024), Err(LayerViewportAabbError::RootScrollUnavailable));
        }
    }

    #[test]
    fn refuses_stale_missing_scroll_invalid_and_malformed_inputs() {
        let (_, snapshot, _) = testing::layout(
            "<body><div>hello</div></body>",
            "",
            (100.0, 100.0),
            Some(1.0),
        );
        let mut stack = snapshot.capture_layer_stack(identity(), 10_000);
        let mut stale = identity();
        stale.revision += 1;
        assert_eq!(
            stack.native_viewport_aabb_observations(
                &stale,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                10
            ),
            Err(LayerViewportAabbError::IdentityMismatch)
        );
        assert_eq!(
            stack.native_viewport_aabb_observations(
                &identity(),
                [0.0, 0.0],
                LayerNestedScrollEvidence::Unavailable,
                10
            ),
            Err(LayerViewportAabbError::NestedScrollUnavailable)
        );
        assert_eq!(
            stack.native_viewport_aabb_observations(
                &identity(),
                [f64::NAN, 0.0],
                LayerNestedScrollEvidence::AllZero,
                10
            ),
            Err(LayerViewportAabbError::InvalidViewport)
        );
        stack.items[0].document_bounds[0] = f32::NAN;
        let observed = stack
            .native_viewport_aabb_observations(
                &identity(),
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                10,
            )
            .unwrap();
        assert_eq!(
            observed.items[0].relation,
            LayerViewportAabbRelation::Unavailable
        );
        stack.items.push(stack.items[0].clone());
        stack.total_items = stack.items.len();
        assert_eq!(
            stack.native_viewport_aabb_observations(
                &identity(),
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                10
            ),
            Err(LayerViewportAabbError::CaptureUnavailable)
        );
    }
}
