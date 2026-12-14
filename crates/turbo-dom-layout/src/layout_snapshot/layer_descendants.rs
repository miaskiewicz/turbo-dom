//! Bounded layout-descendant fragment bounds from one native capture.
use super::{LayerCaptureIdentity, LayerStackSnapshot};
use std::collections::HashMap;

const MAX_ITEMS: usize = 10_000;
const MAX_DEPTH: usize = 64;

/// Unclipped axis-aligned union of nonempty native descendant fragments.
/// This is layout evidence, not visual or pixel coverage.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeDescendantBounds {
    pub identity: LayerCaptureIdentity,
    pub target_fragment_id: usize,
    pub descendant_fragments: usize,
    pub nonempty_descendant_fragments: usize,
    /// Document-space `[x, y, width, height]`; absent when all are empty.
    pub unclipped_document_bounds: Option<[f64; 4]>,
    pub clips_applied: bool,
    pub nested_scroll_applied: bool,
    pub outside_fragment_effects_included: bool,
    pub pixel_visibility_established: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NativeDescendantBoundsError {
    #[error("layer capture is missing, truncated or over budget")]
    CaptureUnavailable,
    #[error("target fragment is unavailable")]
    TargetUnavailable,
    #[error("fragment ancestry is malformed or exceeds its bound")]
    InvalidAncestry,
    #[error("descendant fragment bounds are invalid")]
    InvalidBounds,
}

impl LayerStackSnapshot {
    /// Union the native document-space bounds of layout descendants only.
    /// Requires unmodified, complete producer output. Clipping, nested scroll,
    /// paint outside boxes, browser parity and visibility are not established.
    pub fn native_descendant_fragment_bounds(
        &self,
        target_fragment_id: usize,
    ) -> Result<NativeDescendantBounds, NativeDescendantBoundsError> {
        use NativeDescendantBoundsError as Error;
        if self.work_budget_exceeded
            || self.items_truncated
            || self.items.len() != self.total_items
            || self.items.len() > MAX_ITEMS
        {
            return Err(Error::CaptureUnavailable);
        }
        let mut items = HashMap::with_capacity(self.items.len());
        let mut roots = 0usize;
        for item in &self.items {
            if items.insert(item.fragment_id, item).is_some() {
                return Err(Error::InvalidAncestry);
            }
            roots += usize::from(item.layout_parent.is_none());
        }
        if !items.contains_key(&target_fragment_id) {
            return Err(Error::TargetUnavailable);
        }
        if roots != 1 {
            return Err(Error::InvalidAncestry);
        }
        let mut descendant_fragments = 0;
        let mut nonempty_descendant_fragments = 0;
        let mut union: Option<[f64; 4]> = None;
        for item in &self.items {
            let mut current = Some(item.fragment_id);
            let mut is_descendant = false;
            let mut complete = false;
            for _ in 0..=MAX_DEPTH {
                let Some(id) = current else {
                    complete = true;
                    break;
                };
                if id == target_fragment_id && item.fragment_id != target_fragment_id {
                    is_descendant = true;
                }
                current = items.get(&id).ok_or(Error::InvalidAncestry)?.layout_parent;
            }
            if !complete {
                return Err(Error::InvalidAncestry);
            }
            if !is_descendant {
                continue;
            }
            descendant_fragments += 1;
            let [x, y, width, height] = item.document_bounds.map(f64::from);
            if ![x, y, width, height].iter().all(|value| value.is_finite())
                || width < 0.0
                || height < 0.0
            {
                return Err(Error::InvalidBounds);
            }
            if width == 0.0 || height == 0.0 {
                continue;
            }
            nonempty_descendant_fragments += 1;
            let rect = [x, y, x + width, y + height];
            union = Some(match union {
                None => rect,
                Some(previous) => [
                    previous[0].min(rect[0]),
                    previous[1].min(rect[1]),
                    previous[2].max(rect[2]),
                    previous[3].max(rect[3]),
                ],
            });
        }
        Ok(NativeDescendantBounds {
            identity: self.identity.clone(),
            target_fragment_id,
            descendant_fragments,
            nonempty_descendant_fragments,
            unclipped_document_bounds: union
                .map(|[left, top, right, bottom]| [left, top, right - left, bottom - top]),
            clips_applied: false,
            nested_scroll_applied: false,
            outside_fragment_effects_included: false,
            pixel_visibility_established: false,
        })
    }
}
