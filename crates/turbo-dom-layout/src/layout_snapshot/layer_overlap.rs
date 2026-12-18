//! Bounded overlap candidates from one captured native paint schedule.
use super::LayerStackSnapshot;

const MAX_CANDIDATES: usize = 512;
const MAX_CAPTURED_ITEMS: usize = 10_000;

/// One later native paint item whose transformed fragment bounds overlap.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerBoxOverlapCandidate {
    pub fragment_id: usize,
    pub source_id: Option<u64>,
    /// Index in the captured native paint schedule.
    pub paint_index: usize,
    /// Axis-aligned intersection `[x, y, width, height]` in document CSS pixels.
    pub bounds_intersection: [f64; 4],
}

/// Bounding-box evidence only. This never establishes actual pixel occlusion.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerBoxOverlaps {
    /// Caller-supplied snapshot, frame, document and revision join labels.
    pub identity: super::LayerCaptureIdentity,
    pub target_fragment_id: usize,
    pub target_paint_index: usize,
    pub candidates: Vec<LayerBoxOverlapCandidate>,
    /// Count among captured items only, even when the capture was truncated.
    pub total_captured_candidates: usize,
    pub candidates_truncated: bool,
    pub source_items_truncated: bool,
    /// Shadows, outlines, filters and other out-of-box paint are not included.
    pub outside_box_paint_included: bool,
    pub clips_applied: bool,
    pub pixel_occlusion_established: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LayerBoxOverlapError {
    #[error("layer capture was not produced or exceeds its work bound")]
    CaptureUnavailable,
    #[error("target fragment is absent or ambiguous")]
    TargetUnavailable,
    #[error("captured fragment bounds are invalid")]
    InvalidBounds,
}

fn bounds(rect: [f32; 4]) -> Result<[f64; 4], LayerBoxOverlapError> {
    if rect.iter().any(|value| !value.is_finite()) || rect[2] < 0.0 || rect[3] < 0.0 {
        return Err(LayerBoxOverlapError::InvalidBounds);
    }
    let [x, y, width, height] = rect.map(f64::from);
    Ok([x, y, x + width, y + height])
}

fn intersection(target: [f64; 4], candidate: [f64; 4]) -> Option<[f64; 4]> {
    let left = target[0].max(candidate[0]);
    let top = target[1].max(candidate[1]);
    let right = target[2].min(candidate[2]);
    let bottom = target[3].min(candidate[3]);
    (left < right && top < bottom).then_some([left, top, right - left, bottom - top])
}

impl LayerStackSnapshot {
    fn validate_overlap_capture(&self) -> Result<(), LayerBoxOverlapError> {
        if self.work_budget_exceeded
            || self.items.len() > MAX_CAPTURED_ITEMS
            || self.items.len() > self.total_items
        {
            return Err(LayerBoxOverlapError::CaptureUnavailable);
        }
        Ok(())
    }

    fn overlap_target(
        &self,
        target_fragment_id: usize,
    ) -> Result<(usize, &super::LayerItem), LayerBoxOverlapError> {
        let mut matches = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.fragment_id == target_fragment_id);
        let (target_paint_index, target) = matches
            .next()
            .ok_or(LayerBoxOverlapError::TargetUnavailable)?;
        if matches.next().is_some() {
            return Err(LayerBoxOverlapError::TargetUnavailable);
        }
        Ok((target_paint_index, target))
    }

    /// Find later captured paint items with overlapping transformed fragment bounds.
    ///
    /// This uses axis-aligned bounds, not exact polygons, clips or painted pixels.
    /// It may omit shadows, outlines and effects outside fragment bounds. Returned
    /// order is native paint order; results are scoped to this frame and capture.
    pub fn box_overlap_candidates(
        &self,
        target_fragment_id: usize,
        max_candidates: usize,
    ) -> Result<LayerBoxOverlaps, LayerBoxOverlapError> {
        self.validate_overlap_capture()?;
        let (target_paint_index, target) = self.overlap_target(target_fragment_id)?;
        let target = bounds(target.document_bounds)?;
        let mut candidates = Vec::new();
        let mut total_captured_candidates = 0;
        for (paint_index, item) in self.items.iter().enumerate().skip(target_paint_index + 1) {
            let candidate = bounds(item.document_bounds)?;
            if let Some(bounds_intersection) = intersection(target, candidate) {
                total_captured_candidates += 1;
                if candidates.len() < max_candidates.min(MAX_CANDIDATES) {
                    candidates.push(LayerBoxOverlapCandidate {
                        fragment_id: item.fragment_id,
                        source_id: item.source_id,
                        paint_index,
                        bounds_intersection,
                    });
                }
            }
        }
        Ok(LayerBoxOverlaps {
            identity: self.identity.clone(),
            target_fragment_id,
            target_paint_index,
            candidates_truncated: candidates.len() < total_captured_candidates,
            candidates,
            total_captured_candidates,
            source_items_truncated: self.items_truncated || self.items.len() < self.total_items,
            outside_box_paint_included: false,
            clips_applied: false,
            pixel_occlusion_established: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::intersection;

    #[test]
    fn split_overlap_geometry_keeps_touching_edges_disjoint() {
        assert_eq!(
            intersection([0.0, 0.0, 10.0, 10.0], [2.0, 3.0, 12.0, 14.0]),
            Some([2.0, 3.0, 8.0, 7.0])
        );
        assert_eq!(
            intersection([0.0, 0.0, 10.0, 10.0], [10.0, 0.0, 20.0, 10.0]),
            None
        );
        assert_eq!(
            intersection([0.0, 0.0, 10.0, 10.0], [0.0, 10.0, 10.0, 20.0]),
            None
        );
        assert_eq!(
            intersection([0.0, 0.0, 10.0, 10.0], [20.0, 20.0, 30.0, 30.0]),
            None
        );
    }
}
