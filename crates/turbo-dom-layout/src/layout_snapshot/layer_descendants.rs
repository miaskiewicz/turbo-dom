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
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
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
        self.validate_descendant_capture()?;
        let (items, roots) = descendant_item_map(&self.items)?;
        validate_descendant_target(&items, target_fragment_id, roots)?;
        let mut descendant_fragments = 0;
        let mut nonempty_descendant_fragments = 0;
        let mut union: Option<[f64; 4]> = None;
        for item in &self.items {
            let is_descendant =
                descendant_chain_contains(&items, item.fragment_id, target_fragment_id)?;
            if !is_descendant {
                continue;
            }
            descendant_fragments += 1;
            let Some(rect) = descendant_item_bounds(item.document_bounds)? else {
                continue;
            };
            nonempty_descendant_fragments += 1;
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

fn validate_descendant_target(
    items: &HashMap<usize, &super::LayerItem>,
    target_fragment_id: usize,
    roots: usize,
) -> Result<(), NativeDescendantBoundsError> {
    use NativeDescendantBoundsError as Error;
    if !items.contains_key(&target_fragment_id) {
        return Err(Error::TargetUnavailable);
    }
    if roots != 1 {
        return Err(Error::InvalidAncestry);
    }
    Ok(())
}

fn descendant_item_bounds(
    bounds: [f32; 4],
) -> Result<Option<[f64; 4]>, NativeDescendantBoundsError> {
    use NativeDescendantBoundsError as Error;
    let [x, y, width, height] = bounds.map(f64::from);
    if ![x, y, width, height].iter().all(|value| value.is_finite()) || width < 0.0 || height < 0.0 {
        return Err(Error::InvalidBounds);
    }
    if width == 0.0 || height == 0.0 {
        return Ok(None);
    }
    Ok(Some([x, y, x + width, y + height]))
}

fn descendant_chain_contains(
    items: &HashMap<usize, &super::LayerItem>,
    fragment_id: usize,
    target_fragment_id: usize,
) -> Result<bool, NativeDescendantBoundsError> {
    use NativeDescendantBoundsError as Error;
    let mut current = Some(fragment_id);
    let mut is_descendant = false;
    let mut complete = false;
    for _ in 0..=MAX_DEPTH {
        let Some(id) = current else {
            complete = true;
            break;
        };
        if id == target_fragment_id && fragment_id != target_fragment_id {
            is_descendant = true;
        }
        current = items.get(&id).ok_or(Error::InvalidAncestry)?.layout_parent;
    }
    if !complete {
        return Err(Error::InvalidAncestry);
    }
    Ok(is_descendant)
}

fn descendant_item_map(
    items_input: &[super::LayerItem],
) -> Result<(HashMap<usize, &super::LayerItem>, usize), NativeDescendantBoundsError> {
    use NativeDescendantBoundsError as Error;
    let mut items = HashMap::with_capacity(items_input.len());
    let mut roots = 0usize;
    for item in items_input {
        if items.insert(item.fragment_id, item).is_some() {
            return Err(Error::InvalidAncestry);
        }
        roots += usize::from(item.layout_parent.is_none());
    }
    Ok((items, roots))
}

/// One bounded batch in native paint order. Bounds still follow layout ancestry.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeDescendantBoundsBatch {
    pub identity: LayerCaptureIdentity,
    pub total_entries: usize,
    pub entries: Vec<NativeDescendantBounds>,
    pub entries_truncated: bool,
}

impl LayerStackSnapshot {
    fn validate_descendant_capture(&self) -> Result<(), NativeDescendantBoundsError> {
        use NativeDescendantBoundsError as Error;
        if self.work_budget_exceeded
            || self.items_truncated
            || self.items.len() != self.total_items
            || self.items.len() > MAX_ITEMS
        {
            return Err(Error::CaptureUnavailable);
        }
        Ok(())
    }

    /// Compute every native layout-descendant union in linear work over a complete
    /// capture. `max_entries` limits copied output, not the bounded input scan.
    pub fn native_descendant_fragment_bounds_batch(
        &self,
        max_entries: usize,
    ) -> Result<NativeDescendantBoundsBatch, NativeDescendantBoundsError> {
        use std::collections::VecDeque;
        use NativeDescendantBoundsError as Error;
        self.validate_descendant_capture()?;
        let count = self.items.len();
        let indices = descendant_batch_indices(&self.items)?;
        let (parents, mut pending, own) = descendant_batch_inputs(&self.items, &indices)?;
        let mut queue = pending
            .iter()
            .enumerate()
            .filter_map(|(index, &children)| (children == 0).then_some(index))
            .collect::<VecDeque<_>>();
        let mut descendants = vec![0usize; count];
        let mut nonempty = vec![0usize; count];
        let mut bounds = vec![None; count];
        let mut depth = vec![1usize; count];
        let mut visited = 0usize;
        while let Some(index) = queue.pop_front() {
            visited += 1;
            if depth[index] > MAX_DEPTH {
                return Err(Error::InvalidAncestry);
            }
            if let Some(parent) = parents[index] {
                descendants[parent] += descendants[index] + 1;
                nonempty[parent] += nonempty[index] + usize::from(own[index].is_some());
                bounds[parent] = union(bounds[parent], union(bounds[index], own[index]));
                depth[parent] = depth[parent].max(depth[index] + 1);
                pending[parent] -= 1;
                if pending[parent] == 0 {
                    queue.push_back(parent);
                }
            }
        }
        if visited != count {
            return Err(Error::InvalidAncestry);
        }
        let entries = self
            .items
            .iter()
            .enumerate()
            .take(max_entries.min(MAX_ITEMS))
            .map(|(index, item)| NativeDescendantBounds {
                identity: self.identity.clone(),
                target_fragment_id: item.fragment_id,
                descendant_fragments: descendants[index],
                nonempty_descendant_fragments: nonempty[index],
                unclipped_document_bounds: bounds[index]
                    .map(|[left, top, right, bottom]| [left, top, right - left, bottom - top]),
                clips_applied: false,
                nested_scroll_applied: false,
                outside_fragment_effects_included: false,
                pixel_visibility_established: false,
            })
            .collect::<Vec<_>>();
        Ok(NativeDescendantBoundsBatch {
            identity: self.identity.clone(),
            total_entries: count,
            entries_truncated: entries.len() < count,
            entries,
        })
    }
}

fn descendant_batch_indices(
    items: &[super::LayerItem],
) -> Result<HashMap<usize, usize>, NativeDescendantBoundsError> {
    use NativeDescendantBoundsError as Error;
    let count = items.len();
    let mut indices = HashMap::with_capacity(count);
    for (index, item) in items.iter().enumerate() {
        if indices.insert(item.fragment_id, index).is_some() {
            return Err(Error::InvalidAncestry);
        }
    }
    Ok(indices)
}

type DescendantBatchInputs = (Vec<Option<usize>>, Vec<usize>, Vec<Option<[f64; 4]>>);
fn descendant_batch_inputs(
    items: &[super::LayerItem],
    indices: &HashMap<usize, usize>,
) -> Result<DescendantBatchInputs, NativeDescendantBoundsError> {
    use NativeDescendantBoundsError as Error;
    let count = items.len();
    let mut parents = vec![None; count];
    let mut pending = vec![0usize; count];
    let mut roots = 0usize;
    let mut own = Vec::with_capacity(count);
    for (index, item) in items.iter().enumerate() {
        if let Some(parent) = item.layout_parent {
            let parent = *indices.get(&parent).ok_or(Error::InvalidAncestry)?;
            parents[index] = Some(parent);
            pending[parent] += 1;
        } else {
            roots += 1;
        }
        own.push(descendant_item_bounds(item.document_bounds)?);
    }
    if roots != 1 {
        return Err(Error::InvalidAncestry);
    }
    Ok((parents, pending, own))
}

fn union(first: Option<[f64; 4]>, second: Option<[f64; 4]>) -> Option<[f64; 4]> {
    match (first, second) {
        (None, other) | (other, None) => other,
        (Some(a), Some(b)) => Some([
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]),
    }
}

#[cfg(test)]
mod coverage_tests {
    use super::*;
    use crate::live::{source_id, testing};

    fn captured() -> (LayerStackSnapshot, usize) {
        let (tree, snapshot, _) = testing::layout(
            "<!doctype html><body><div id=p><div style='width:10px;height:20px'></div><div style='width:30px;height:10px'></div><div style='width:0;height:0'></div></div></body>",
            "body{margin:0}#p{width:100px}", (200.0, 200.0), Some(1.0),
        );
        let id = source_id(1, tree.query_selector("#p").unwrap()).0;
        let layers = snapshot.capture_layer_stack(
            LayerCaptureIdentity {
                snapshot_id: 1,
                frame_id: 1,
                document_id: 1,
                revision: 1,
            },
            100,
        );
        let target = layers
            .items
            .iter()
            .find(|item| item.source_id == Some(id))
            .unwrap()
            .fragment_id;
        (layers, target)
    }

    #[test]
    fn real_descendant_union_counts_empty_boxes_without_expanding_bounds() {
        let (layers, target) = captured();
        let bounds = layers.native_descendant_fragment_bounds(target).unwrap();
        assert_eq!(bounds.descendant_fragments, 3);
        assert_eq!(bounds.nonempty_descendant_fragments, 2);
        assert_eq!(
            bounds.unclipped_document_bounds,
            Some([0.0, 0.0, 30.0, 30.0])
        );
        let batch = layers.native_descendant_fragment_bounds_batch(100).unwrap();
        assert_eq!(
            batch
                .entries
                .iter()
                .find(|entry| entry.target_fragment_id == target),
            Some(&bounds)
        );
        assert_eq!(
            layers.native_descendant_fragment_bounds(usize::MAX),
            Err(NativeDescendantBoundsError::TargetUnavailable)
        );
    }

    #[test]
    fn public_descendant_records_fail_closed_when_host_data_is_malformed() {
        use NativeDescendantBoundsError as Error;
        let (layers, target) = captured();
        assert!(layers.native_descendant_fragment_bounds(target).is_ok());
        let mut duplicate = layers.clone();
        duplicate.items[1].fragment_id = duplicate.items[0].fragment_id;
        assert_eq!(
            duplicate.native_descendant_fragment_bounds(target),
            Err(Error::InvalidAncestry)
        );
        assert_eq!(
            duplicate.native_descendant_fragment_bounds_batch(100),
            Err(Error::InvalidAncestry)
        );
        let mut roots = layers.clone();
        roots
            .items
            .iter_mut()
            .find(|item| item.fragment_id == target)
            .unwrap()
            .layout_parent = None;
        assert_eq!(
            roots.native_descendant_fragment_bounds(target),
            Err(Error::InvalidAncestry)
        );
        assert_eq!(
            roots.native_descendant_fragment_bounds_batch(100),
            Err(Error::InvalidAncestry)
        );
        for invalid in [f32::NAN, -1.0] {
            let mut bounds = layers.clone();
            bounds
                .items
                .iter_mut()
                .find(|item| item.layout_parent == Some(target))
                .unwrap()
                .document_bounds[2] = invalid;
            assert_eq!(
                bounds.native_descendant_fragment_bounds(target),
                Err(Error::InvalidBounds)
            );
            assert_eq!(
                bounds.native_descendant_fragment_bounds_batch(100),
                Err(Error::InvalidBounds)
            );
        }
        let mut truncated = layers;
        truncated.items_truncated = true;
        assert_eq!(
            truncated.native_descendant_fragment_bounds_batch(100),
            Err(Error::CaptureUnavailable)
        );
    }
}
