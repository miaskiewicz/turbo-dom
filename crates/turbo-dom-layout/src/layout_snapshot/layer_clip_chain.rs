//! Native rectangle clip-stack evidence for one captured paint participant.
use super::{LayerCaptureIdentity, LayerClip, LayerItem, LayerStackSnapshot};
use std::collections::{BTreeMap, BTreeSet};

const MAX_ITEMS: usize = 10_000;
const MAX_DEPTH: usize = 64;
const MAX_CLIPS: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum NativeLayerClipKind {
    SelfClip,
    DescendantOverflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum NativeLayerClipOrigin {
    PaintAncestry,
    ReplayedForPromotion,
}

/// One native rounded-rectangle input, in painter application order.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerClipEntry {
    pub owner_fragment_id: usize,
    pub kind: NativeLayerClipKind,
    pub origin: NativeLayerClipOrigin,
    /// Rectangle is relative to the owner's untransformed border-box origin.
    pub clip: LayerClip,
    pub owner_border_origin: [f32; 2],
    /// Layout transform in document coordinates. Native raster snapping may differ.
    pub owner_layout_transform: [f32; 6],
}

/// Complete native rectangle inputs for one paint item, not a pixel intersection.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerClipChain {
    pub identity: LayerCaptureIdentity,
    pub target_fragment_id: usize,
    pub clips: Vec<NativeLayerClipEntry>,
    pub native_raster_clip_placement_established: bool,
    pub css_clip_paths_complete: bool,
    pub frame_clips_included: bool,
    pub pixel_visibility_established: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NativeLayerClipChainError {
    #[error("layer capture is missing, truncated or over budget")]
    CaptureUnavailable,
    #[error("target fragment is unavailable")]
    TargetUnavailable,
    #[error("paint ancestry or clip references are malformed")]
    InvalidReferences,
    #[error("native clip geometry is invalid")]
    InvalidGeometry,
    #[error("native clip chain exceeds its budget")]
    ChainBudget,
}

fn push_clip(
    output: &mut Vec<NativeLayerClipEntry>,
    owner: &LayerItem,
    clip: &LayerClip,
    kind: NativeLayerClipKind,
    origin: NativeLayerClipOrigin,
) -> Result<(), NativeLayerClipChainError> {
    if output.len() >= MAX_CLIPS {
        return Err(NativeLayerClipChainError::ChainBudget);
    }
    if clip
        .rect
        .iter()
        .chain(clip.radii.iter().flatten())
        .chain(&owner.border_or_fragment_rect)
        .chain(&owner.world_transform)
        .any(|value| !value.is_finite())
        || clip.rect[2] < 0.0
        || clip.rect[3] < 0.0
        || clip.radii.iter().flatten().any(|value| *value < 0.0)
    {
        return Err(NativeLayerClipChainError::InvalidGeometry);
    }
    output.push(NativeLayerClipEntry {
        owner_fragment_id: owner.fragment_id,
        kind,
        origin,
        clip: clip.clone(),
        owner_border_origin: [
            owner.border_or_fragment_rect[0],
            owner.border_or_fragment_rect[1],
        ],
        owner_layout_transform: owner.world_transform,
    });
    Ok(())
}

fn is_layout_ancestor(
    items: &BTreeMap<usize, (usize, &LayerItem)>,
    owner: usize,
    item: &LayerItem,
) -> Result<bool, NativeLayerClipChainError> {
    let mut current = item.layout_parent;
    let mut seen = BTreeSet::new();
    let mut found = false;
    while let Some(id) = current {
        if seen.len() >= MAX_DEPTH || !seen.insert(id) {
            return Err(NativeLayerClipChainError::InvalidReferences);
        }
        found |= id == owner;
        current = items
            .get(&id)
            .ok_or(NativeLayerClipChainError::InvalidReferences)?
            .1
            .layout_parent;
    }
    Ok(found)
}

impl LayerStackSnapshot {
    /// Reconstruct the native rectangular clip inputs applied to one paint item.
    ///
    /// A complete, nontruncated native schedule is required. This includes
    /// clip-only ancestors replayed when paint items are promoted. CSS clip paths,
    /// masks, frame viewports, raster coverage and browser parity are not proven.
    /// Callers must supply unmodified producer output; public fields cannot prove
    /// that a host did not omit clip data before calling this method.
    pub fn native_rect_clip_chain(
        &self,
        target_fragment_id: usize,
    ) -> Result<NativeLayerClipChain, NativeLayerClipChainError> {
        if self.work_budget_exceeded
            || self.items_truncated
            || self.items.len() != self.total_items
            || self.items.len() > MAX_ITEMS
        {
            return Err(NativeLayerClipChainError::CaptureUnavailable);
        }
        let items = clip_items(&self.items)?;
        let path = clip_path(&items, target_fragment_id)?;
        let clips = path_clips(&items, &path)?;
        Ok(NativeLayerClipChain {
            identity: self.identity.clone(),
            target_fragment_id,
            clips,
            native_raster_clip_placement_established: false,
            css_clip_paths_complete: false,
            frame_clips_included: false,
            pixel_visibility_established: false,
        })
    }
}

type ClipItems<'a> = BTreeMap<usize, (usize, &'a LayerItem)>;
fn clip_items(input: &[LayerItem]) -> Result<ClipItems<'_>, NativeLayerClipChainError> {
    let mut items = BTreeMap::new();
    let mut root_count = 0usize;
    for (index, item) in input.iter().enumerate() {
        if items.insert(item.fragment_id, (index, item)).is_some() {
            return Err(NativeLayerClipChainError::InvalidReferences);
        }
        root_count += usize::from(item.paint_parent.is_none());
    }
    if root_count != 1 {
        return Err(NativeLayerClipChainError::InvalidReferences);
    }
    Ok(items)
}
fn clip_path<'a>(
    items: &ClipItems<'a>,
    target_fragment_id: usize,
) -> Result<Vec<(usize, &'a LayerItem)>, NativeLayerClipChainError> {
    let mut path = Vec::new();
    let mut visited = BTreeSet::new();
    let mut current = target_fragment_id;
    loop {
        if path.len() >= MAX_DEPTH {
            return Err(NativeLayerClipChainError::ChainBudget);
        }
        if !visited.insert(current) {
            return Err(NativeLayerClipChainError::InvalidReferences);
        }
        let (index, item) = items.get(&current).copied().ok_or(if path.is_empty() {
            NativeLayerClipChainError::TargetUnavailable
        } else {
            NativeLayerClipChainError::InvalidReferences
        })?;
        if item.replayed_clips_truncated || item.replayed_clip_fragments.len() > MAX_DEPTH {
            return Err(NativeLayerClipChainError::CaptureUnavailable);
        }
        path.push((index, item));
        let Some(parent) = clip_parent(items, item, index)? else {
            break;
        };
        current = parent;
    }
    path.reverse();
    Ok(path)
}
fn clip_parent(
    items: &ClipItems<'_>,
    item: &LayerItem,
    index: usize,
) -> Result<Option<usize>, NativeLayerClipChainError> {
    match item.paint_parent {
        Some(parent) => {
            let (parent_index, _) = items
                .get(&parent)
                .copied()
                .ok_or(NativeLayerClipChainError::InvalidReferences)?;
            if parent_index >= index {
                return Err(NativeLayerClipChainError::InvalidReferences);
            }
            Ok(Some(parent))
        }
        None => Ok(None),
    }
}
fn replay_clips(
    clips: &mut Vec<NativeLayerClipEntry>,
    items: &ClipItems<'_>,
    item: &LayerItem,
) -> Result<(), NativeLayerClipChainError> {
    let mut replayed = BTreeSet::new();
    for id in &item.replayed_clip_fragments {
        if !replayed.insert(*id) || !is_layout_ancestor(items, *id, item)? {
            return Err(NativeLayerClipChainError::InvalidReferences);
        }
        replay_owner(clips, items, *id)?;
    }
    Ok(())
}

fn path_clips(
    items: &ClipItems<'_>,
    path: &[(usize, &LayerItem)],
) -> Result<Vec<NativeLayerClipEntry>, NativeLayerClipChainError> {
    let mut clips = Vec::new();
    for (path_index, (_, item)) in path.iter().enumerate() {
        replay_clips(&mut clips, items, item)?;
        ancestry_clips(&mut clips, item, path_index + 1 < path.len())?;
    }
    Ok(clips)
}
fn ancestry_clips(
    clips: &mut Vec<NativeLayerClipEntry>,
    item: &LayerItem,
    has_descendant: bool,
) -> Result<(), NativeLayerClipChainError> {
    if let Some(clip) = &item.self_clip {
        push_clip(
            clips,
            item,
            clip,
            NativeLayerClipKind::SelfClip,
            NativeLayerClipOrigin::PaintAncestry,
        )?;
    }
    if has_descendant {
        if let Some(clip) = &item.descendant_overflow_clip {
            push_clip(
                clips,
                item,
                clip,
                NativeLayerClipKind::DescendantOverflow,
                NativeLayerClipOrigin::PaintAncestry,
            )?;
        }
    }
    Ok(())
}
fn replay_owner(
    clips: &mut Vec<NativeLayerClipEntry>,
    items: &ClipItems<'_>,
    id: usize,
) -> Result<(), NativeLayerClipChainError> {
    let (_, owner) = items
        .get(&id)
        .copied()
        .ok_or(NativeLayerClipChainError::InvalidReferences)?;
    if owner.self_clip.is_none() && owner.descendant_overflow_clip.is_none() {
        return Err(NativeLayerClipChainError::InvalidReferences);
    }
    if let Some(clip) = &owner.self_clip {
        push_clip(
            clips,
            owner,
            clip,
            NativeLayerClipKind::SelfClip,
            NativeLayerClipOrigin::ReplayedForPromotion,
        )?;
    }
    if let Some(clip) = &owner.descendant_overflow_clip {
        push_clip(
            clips,
            owner,
            clip,
            NativeLayerClipKind::DescendantOverflow,
            NativeLayerClipOrigin::ReplayedForPromotion,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod boundary_tests {
    use super::*;

    fn capture() -> LayerStackSnapshot {
        let (_, snapshot, _) = crate::live::testing::layout(
            "<!doctype html><body><div style='width:10px;height:10px'></div></body>",
            "",
            (100.0, 100.0),
            Some(1.0),
        );
        snapshot.capture_layer_stack(
            LayerCaptureIdentity {
                snapshot_id: 1,
                frame_id: 2,
                document_id: 3,
                revision: 4,
            },
            10_000,
        )
    }

    #[test]
    fn clip_chain_rejects_missing_root_and_overlong_acyclic_ancestry() {
        let mut stack = capture();
        let mut item = stack.items[0].clone();
        item.fragment_id = 0;
        item.paint_parent = Some(0);
        stack.items = vec![item.clone()];
        stack.total_items = 1;
        assert_eq!(
            stack.native_rect_clip_chain(0),
            Err(NativeLayerClipChainError::InvalidReferences)
        );
        stack.items = (0..=MAX_DEPTH)
            .map(|index| {
                let mut next = item.clone();
                next.fragment_id = index;
                next.paint_parent = index.checked_sub(1);
                next
            })
            .collect();
        stack.total_items = stack.items.len();
        assert_eq!(
            stack.native_rect_clip_chain(MAX_DEPTH),
            Err(NativeLayerClipChainError::ChainBudget)
        );
    }

    #[test]
    fn public_overlap_and_viewport_joins_reject_capture_metadata_corruption() {
        let original = capture();
        let target = original.items[0].fragment_id;
        let mut stack = original.clone();
        stack.work_budget_exceeded = true;
        assert_eq!(
            stack.box_overlap_candidates(target, 10),
            Err(super::super::LayerBoxOverlapError::CaptureUnavailable)
        );
        let mut stack = original.clone();
        stack.items.push(stack.items[0].clone());
        stack.total_items = stack.items.len();
        assert_eq!(
            stack.box_overlap_candidates(target, 10),
            Err(super::super::LayerBoxOverlapError::TargetUnavailable)
        );
        let mut stack = original.clone();
        stack.total_items += 1;
        assert_eq!(
            stack.native_viewport_aabb_observations(
                &stack.identity,
                [0.0, 0.0],
                super::super::LayerNestedScrollEvidence::AllZero,
                10,
            ),
            Err(super::super::LayerViewportAabbError::CaptureUnavailable)
        );
    }

    #[test]
    fn clip_push_budget_preserves_the_existing_evidence() {
        let stack = capture();
        let owner = &stack.items[0];
        let clip = LayerClip {
            rect: [0.0, 0.0, 10.0, 10.0],
            radii: [[0.0; 2]; 4],
        };
        let mut output = Vec::new();
        for _ in 0..MAX_CLIPS {
            push_clip(
                &mut output,
                owner,
                &clip,
                NativeLayerClipKind::SelfClip,
                NativeLayerClipOrigin::PaintAncestry,
            )
            .unwrap();
        }
        let before = output.clone();
        assert_eq!(
            push_clip(
                &mut output,
                owner,
                &clip,
                NativeLayerClipKind::SelfClip,
                NativeLayerClipOrigin::PaintAncestry,
            ),
            Err(NativeLayerClipChainError::ChainBudget)
        );
        assert_eq!(output, before);
    }

    fn clipped_item(
        id: usize,
        paint_parent: Option<usize>,
        layout_parent: Option<usize>,
    ) -> LayerItem {
        let mut item = capture().items[0].clone();
        item.fragment_id = id;
        item.paint_parent = paint_parent;
        item.layout_parent = layout_parent;
        item.replayed_clip_fragments.clear();
        item.replayed_clips_truncated = false;
        item.self_clip = None;
        item.descendant_overflow_clip = None;
        item
    }

    fn rectangle(x: f32) -> LayerClip {
        LayerClip {
            rect: [x, 0.0, 10.0, 10.0],
            radii: [[0.0; 2]; 4],
        }
    }

    fn stack_with(items: Vec<LayerItem>) -> LayerStackSnapshot {
        let mut stack = capture();
        stack.items = items;
        stack.total_items = stack.items.len();
        stack.items_truncated = false;
        stack.work_budget_exceeded = false;
        stack
    }

    fn promoted_stack() -> LayerStackSnapshot {
        let root = clipped_item(0, None, None);
        let mut owner = clipped_item(1, Some(0), Some(0));
        owner.self_clip = Some(rectangle(1.0));
        owner.descendant_overflow_clip = Some(rectangle(2.0));
        let mut target = clipped_item(2, Some(0), Some(1));
        target.replayed_clip_fragments = vec![1];
        stack_with(vec![root, owner, target])
    }

    #[test]
    fn chain_public_inputs_reject_duplicate_missing_and_forward_references() {
        let original = promoted_stack();
        assert_eq!(
            original.native_rect_clip_chain(99),
            Err(NativeLayerClipChainError::TargetUnavailable)
        );
        let mut duplicate = original.clone();
        duplicate.items[2].fragment_id = 1;
        assert_eq!(
            duplicate.native_rect_clip_chain(1),
            Err(NativeLayerClipChainError::InvalidReferences)
        );
        let mut forward = original.clone();
        forward.items[1].paint_parent = Some(2);
        assert_eq!(
            forward.native_rect_clip_chain(1),
            Err(NativeLayerClipChainError::InvalidReferences)
        );
        let mut missing = original;
        missing.items[2].paint_parent = Some(99);
        assert_eq!(
            missing.native_rect_clip_chain(2),
            Err(NativeLayerClipChainError::InvalidReferences)
        );
    }

    #[test]
    fn chain_public_inputs_refuse_truncated_and_overlong_replay_lists() {
        let mut stack = promoted_stack();
        stack.items[2].replayed_clips_truncated = true;
        assert_eq!(
            stack.native_rect_clip_chain(2),
            Err(NativeLayerClipChainError::CaptureUnavailable)
        );
        stack.items[2].replayed_clips_truncated = false;
        stack.items[2].replayed_clip_fragments = vec![1; MAX_DEPTH + 1];
        assert_eq!(
            stack.native_rect_clip_chain(2),
            Err(NativeLayerClipChainError::CaptureUnavailable)
        );
    }

    #[test]
    fn promoted_chain_preserves_owner_kind_geometry_and_application_order() {
        let stack = promoted_stack();
        let chain = stack.native_rect_clip_chain(2).unwrap();
        assert_eq!(chain.clips.len(), 2);
        assert_eq!(chain.clips[0].kind, NativeLayerClipKind::SelfClip);
        assert_eq!(chain.clips[1].kind, NativeLayerClipKind::DescendantOverflow);
        assert_eq!(chain.clips[0].clip, rectangle(1.0));
        assert_eq!(chain.clips[1].clip, rectangle(2.0));
        for clip in &chain.clips {
            assert_eq!(clip.owner_fragment_id, 1);
            assert_eq!(clip.origin, NativeLayerClipOrigin::ReplayedForPromotion);
        }
        assert!(!chain.pixel_visibility_established);
        let mut self_only = stack.clone();
        self_only.items[1].descendant_overflow_clip = None;
        let chain = self_only.native_rect_clip_chain(2).unwrap();
        assert_eq!(chain.clips.len(), 1);
        assert_eq!(chain.clips[0].kind, NativeLayerClipKind::SelfClip);
        let mut overflow_only = stack;
        overflow_only.items[1].self_clip = None;
        let chain = overflow_only.native_rect_clip_chain(2).unwrap();
        assert_eq!(chain.clips.len(), 1);
        assert_eq!(chain.clips[0].kind, NativeLayerClipKind::DescendantOverflow);
    }

    #[test]
    fn chain_replays_reject_duplicate_nonancestor_and_unclipped_owners() {
        let mut stack = promoted_stack();
        stack.items[2].replayed_clip_fragments = vec![1, 1];
        assert_eq!(
            stack.native_rect_clip_chain(2),
            Err(NativeLayerClipChainError::InvalidReferences)
        );
        stack.items[2].replayed_clip_fragments = vec![1];
        stack.items[1].self_clip = None;
        stack.items[1].descendant_overflow_clip = None;
        assert_eq!(
            stack.native_rect_clip_chain(2),
            Err(NativeLayerClipChainError::InvalidReferences)
        );
        let mut sibling = clipped_item(3, Some(0), Some(0));
        sibling.self_clip = Some(rectangle(3.0));
        stack.items.push(sibling);
        stack.total_items = stack.items.len();
        stack.items[2].replayed_clip_fragments = vec![3];
        assert_eq!(
            stack.native_rect_clip_chain(2),
            Err(NativeLayerClipChainError::InvalidReferences)
        );
    }

    #[test]
    fn ancestry_clips_apply_self_then_overflow_and_propagate_invalid_geometry() {
        let mut root = clipped_item(0, None, None);
        root.self_clip = Some(rectangle(1.0));
        root.descendant_overflow_clip = Some(rectangle(2.0));
        let mut leaf = clipped_item(1, Some(0), Some(0));
        leaf.self_clip = Some(rectangle(3.0));
        leaf.descendant_overflow_clip = Some(rectangle(4.0));
        let mut stack = stack_with(vec![root, leaf]);
        let chain = stack.native_rect_clip_chain(1).unwrap();
        assert_eq!(
            chain
                .clips
                .iter()
                .map(|clip| clip.clip.rect[0])
                .collect::<Vec<_>>(),
            [1.0, 2.0, 3.0]
        );
        assert!(chain
            .clips
            .iter()
            .all(|clip| clip.origin == NativeLayerClipOrigin::PaintAncestry));
        stack.items[0].self_clip.as_mut().unwrap().rect[2] = -1.0;
        assert_eq!(
            stack.native_rect_clip_chain(1),
            Err(NativeLayerClipChainError::InvalidGeometry)
        );
        stack.items[0].self_clip = None;
        stack.items[0]
            .descendant_overflow_clip
            .as_mut()
            .unwrap()
            .radii[0][0] = -1.0;
        assert_eq!(
            stack.native_rect_clip_chain(1),
            Err(NativeLayerClipChainError::InvalidGeometry)
        );
    }

    #[test]
    fn replay_owner_failures_preserve_error_kind_and_do_not_claim_success() {
        let mut stack = promoted_stack();
        stack.items[1].self_clip.as_mut().unwrap().rect[0] = f32::NAN;
        assert_eq!(
            stack.native_rect_clip_chain(2),
            Err(NativeLayerClipChainError::InvalidGeometry)
        );
        stack.items[1].self_clip = None;
        stack.items[1]
            .descendant_overflow_clip
            .as_mut()
            .unwrap()
            .rect[3] = -1.0;
        assert_eq!(
            stack.native_rect_clip_chain(2),
            Err(NativeLayerClipChainError::InvalidGeometry)
        );
        let items = clip_items(&stack.items).unwrap();
        assert_eq!(
            replay_owner(&mut Vec::new(), &items, 99),
            Err(NativeLayerClipChainError::InvalidReferences)
        );
    }

    #[test]
    fn parent_order_validation_stops_cycles_before_a_path_can_revisit() {
        let mut stack = promoted_stack();
        stack.items[1].paint_parent = Some(2);
        stack.items[2].paint_parent = Some(1);
        let items = clip_items(&stack.items).unwrap();
        assert_eq!(
            clip_parent(&items, &stack.items[1], 1),
            Err(NativeLayerClipChainError::InvalidReferences)
        );
        assert_eq!(
            stack.native_rect_clip_chain(2),
            Err(NativeLayerClipChainError::InvalidReferences)
        );
    }
}
