//! Conservative AABB relations for native rectangle clip inputs.
use super::{
    LayerCaptureIdentity, LayerNestedScrollEvidence, LayerStackSnapshot, NativeLayerClipChainError,
    NativeLayerClipEntry,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum NativeLayerClipAabbRelation {
    EmptyTarget,
    EmptyClip,
    NoClip,
    OutsideAny,
    IntersectsAll,
}

/// Native layout AABB comparison; not a clipped-region or pixel-visibility proof.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerClipAabbObservation {
    pub identity: LayerCaptureIdentity,
    pub target_fragment_id: usize,
    pub relation: NativeLayerClipAabbRelation,
    pub clips_examined: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NativeLayerClipAabbError {
    #[error("clip evidence identity does not match the capture")]
    IdentityMismatch,
    #[error("zero root and nested scroll evidence is unavailable")]
    ScrollUnavailable,
    #[error("native clip or target geometry is invalid or singular")]
    InvalidGeometry,
    #[error(transparent)]
    ClipChain(#[from] NativeLayerClipChainError),
}

impl LayerStackSnapshot {
    /// Compare one captured target's native document-space AABB against the AABBs
    /// of its native rectangle clip inputs. The host must attest zero root and
    /// nested scroll at this exact identity/revision; labels alone do not prove it.
    /// Edge-only contact is outside. Rounded corners, CSS/vector and frame clips,
    /// raster snapping, effects, occlusion and pixel visibility are not established.
    /// `IntersectsAll` is only an AABB relation, not evidence that pixels survive.
    pub fn native_rect_clip_aabb_observation(
        &self,
        identity: &LayerCaptureIdentity,
        target_fragment_id: usize,
        root_scroll: [f64; 2],
        nested_scroll: LayerNestedScrollEvidence,
    ) -> Result<NativeLayerClipAabbObservation, NativeLayerClipAabbError> {
        if identity != &self.identity {
            return Err(NativeLayerClipAabbError::IdentityMismatch);
        }
        if root_scroll != [0.0, 0.0] || nested_scroll != LayerNestedScrollEvidence::AllZero {
            return Err(NativeLayerClipAabbError::ScrollUnavailable);
        }
        let chain = self.native_rect_clip_chain(target_fragment_id)?;
        let target = self
            .items
            .iter()
            .find(|item| item.fragment_id == target_fragment_id)
            .ok_or(NativeLayerClipChainError::TargetUnavailable)?;
        let [x, y, width, height] = target.document_bounds.map(f64::from);
        validate_bounds([x, y, width, height])?;
        let (mut relation, target_right, target_bottom) =
            initial_relation(width, height, x, y, chain.clips.is_empty())?;
        relation = observe_clips(&chain.clips, relation, [x, y, target_right, target_bottom])?;
        Ok(NativeLayerClipAabbObservation {
            identity: self.identity.clone(),
            target_fragment_id,
            relation,
            clips_examined: chain.clips.len(),
        })
    }
}

fn validate_bounds([x, y, width, height]: [f64; 4]) -> Result<(), NativeLayerClipAabbError> {
    if [x, y, width, height]
        .into_iter()
        .any(|value| !value.is_finite())
        || width < 0.0
        || height < 0.0
    {
        return Err(NativeLayerClipAabbError::InvalidGeometry);
    }
    Ok(())
}

fn initial_relation(
    width: f64,
    height: f64,
    x: f64,
    y: f64,
    no_clips: bool,
) -> Result<(NativeLayerClipAabbRelation, f64, f64), NativeLayerClipAabbError> {
    let relation = if width == 0.0 || height == 0.0 {
        NativeLayerClipAabbRelation::EmptyTarget
    } else if no_clips {
        NativeLayerClipAabbRelation::NoClip
    } else {
        NativeLayerClipAabbRelation::IntersectsAll
    };
    let target_right = x + width;
    let target_bottom = y + height;
    if !target_right.is_finite() || !target_bottom.is_finite() {
        return Err(NativeLayerClipAabbError::InvalidGeometry);
    }
    Ok((relation, target_right, target_bottom))
}

fn clip_bounds(
    entry: &NativeLayerClipEntry,
    cx: f64,
    cy: f64,
    cw: f64,
    ch: f64,
) -> Result<[f64; 4], NativeLayerClipAabbError> {
    let [a, b, c, d, e, f] = entry.owner_layout_transform.map(f64::from);
    let determinant = a * d - b * c;
    if !determinant.is_finite() || determinant == 0.0 {
        return Err(NativeLayerClipAabbError::InvalidGeometry);
    }
    let left = f64::from(entry.owner_border_origin[0]) + cx;
    let top = f64::from(entry.owner_border_origin[1]) + cy;
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for [px, py] in [
        [left, top],
        [left + cw, top],
        [left + cw, top + ch],
        [left, top + ch],
    ] {
        let xx = a * px + c * py + e;
        let yy = b * px + d * py + f;
        if !xx.is_finite() || !yy.is_finite() {
            return Err(NativeLayerClipAabbError::InvalidGeometry);
        }
        min_x = min_x.min(xx);
        min_y = min_y.min(yy);
        max_x = max_x.max(xx);
        max_y = max_y.max(yy);
    }
    if min_x >= max_x || min_y >= max_y {
        return Err(NativeLayerClipAabbError::InvalidGeometry);
    }
    Ok([min_x, min_y, max_x, max_y])
}

fn observe_clips(
    clips: &[NativeLayerClipEntry],
    mut relation: NativeLayerClipAabbRelation,
    target: [f64; 4],
) -> Result<NativeLayerClipAabbRelation, NativeLayerClipAabbError> {
    for entry in clips {
        relation = observe_clip(entry, relation, target)?;
    }
    Ok(relation)
}
fn observe_clip(
    entry: &NativeLayerClipEntry,
    mut relation: NativeLayerClipAabbRelation,
    target: [f64; 4],
) -> Result<NativeLayerClipAabbRelation, NativeLayerClipAabbError> {
    let [cx, cy, cw, ch] = entry.clip.rect.map(f64::from);
    if cw == 0.0 || ch == 0.0 {
        if relation != NativeLayerClipAabbRelation::EmptyTarget {
            relation = NativeLayerClipAabbRelation::EmptyClip;
        }
        return Ok(relation);
    }
    let [min_x, min_y, max_x, max_y] = clip_bounds(entry, cx, cy, cw, ch)?;
    if is_outside(relation, [min_x, min_y, max_x, max_y], target) {
        relation = NativeLayerClipAabbRelation::OutsideAny;
    }
    Ok(relation)
}
fn is_outside(
    relation: NativeLayerClipAabbRelation,
    [min_x, min_y, max_x, max_y]: [f64; 4],
    [x, y, target_right, target_bottom]: [f64; 4],
) -> bool {
    relation == NativeLayerClipAabbRelation::IntersectsAll
        && (max_x <= x || max_y <= y || min_x >= target_right || min_y >= target_bottom)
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
    fn public_capture_rejects_malformed_target_bounds() {
        let (_, snapshot, _) = testing::layout(
            "<!doctype html><body><div style='width:10px;height:10px'></div></body>",
            "",
            (100.0, 100.0),
            Some(1.0),
        );
        let original = snapshot.capture_layer_stack(identity(), 10_000);
        for bounds in [
            [f32::NAN, 0.0, 1.0, 1.0],
            [0.0, 0.0, -1.0, 1.0],
            [0.0, 0.0, 1.0, -1.0],
        ] {
            let mut stack = original.clone();
            let target = stack.items[0].fragment_id;
            stack.items[0].document_bounds = bounds;
            assert_eq!(
                stack.native_rect_clip_aabb_observation(
                    &identity(),
                    target,
                    [0.0, 0.0],
                    LayerNestedScrollEvidence::AllZero,
                ),
                Err(NativeLayerClipAabbError::InvalidGeometry)
            );
        }
    }

    #[test]
    fn compares_clipped_and_empty_target_bounds_without_claiming_pixels() {
        let html = "<!doctype html><body style='margin:0'><div id=p style='position:relative;overflow:hidden;width:50px;height:50px'><div id=i style='position:absolute;left:10px;top:10px;width:10px;height:10px'></div><div id=o style='position:absolute;left:60px;top:10px;width:10px;height:10px'></div><div id=e style='position:absolute;left:10px;top:30px;width:0;height:10px'></div></div></body>";
        let (tree, snapshot, _) = testing::layout(html, "", (100.0, 100.0), Some(1.0));
        let stack = snapshot.capture_layer_stack(identity(), 10_000);
        let target = |selector| {
            let source = testing::id(&tree, selector).0;
            stack
                .items
                .iter()
                .find(|item| {
                    item.source_id == Some(source) && item.kind == LayerFragmentKind::BorderBox
                })
                .unwrap()
                .fragment_id
        };
        let observe = |selector| {
            stack
                .native_rect_clip_aabb_observation(
                    &identity(),
                    target(selector),
                    [0.0, 0.0],
                    LayerNestedScrollEvidence::AllZero,
                )
                .unwrap()
        };
        assert_eq!(
            observe("#i").relation,
            NativeLayerClipAabbRelation::IntersectsAll
        );
        assert_eq!(
            observe("#o").relation,
            NativeLayerClipAabbRelation::OutsideAny
        );
        assert_eq!(
            observe("#e").relation,
            NativeLayerClipAabbRelation::EmptyTarget
        );
        assert!(observe("#i").clips_examined > 0);
    }

    #[test]
    fn zero_clip_and_rotated_clip_are_reported_as_aabb_relations() {
        let html = "<!doctype html><body style='margin:0'><div id=z style='position:relative;overflow:hidden;width:0;height:50px'><div id=c style='position:absolute;width:10px;height:10px'></div></div><div style='position:relative;overflow:hidden;width:50px;height:50px;transform:rotate(45deg)'><div id=o style='position:absolute;left:150px;width:10px;height:10px'></div></div></body>";
        let (tree, snapshot, _) = testing::layout(html, "", (300.0, 300.0), Some(1.0));
        let stack = snapshot.capture_layer_stack(identity(), 10_000);
        let relation = |selector| {
            let source = testing::id(&tree, selector).0;
            let item = stack
                .items
                .iter()
                .find(|item| {
                    item.source_id == Some(source) && item.kind == LayerFragmentKind::BorderBox
                })
                .unwrap();
            stack
                .native_rect_clip_aabb_observation(
                    &identity(),
                    item.fragment_id,
                    [0.0, 0.0],
                    LayerNestedScrollEvidence::AllZero,
                )
                .unwrap()
                .relation
        };
        assert_eq!(relation("#c"), NativeLayerClipAabbRelation::EmptyClip);
        assert_eq!(relation("#o"), NativeLayerClipAabbRelation::OutsideAny);
    }

    #[test]
    fn refuses_stale_scroll_and_singular_clip_transform() {
        let html = "<!doctype html><body><div id=p style='position:relative;overflow:hidden;width:50px;height:50px'><div id=i style='position:absolute;left:10px;top:10px;width:10px;height:10px'></div></div></body>";
        let (tree, snapshot, _) = testing::layout(html, "", (100.0, 100.0), Some(1.0));
        let mut stack = snapshot.capture_layer_stack(identity(), 10_000);
        let target_source = testing::id(&tree, "#i").0;
        let target = stack
            .items
            .iter()
            .find(|item| {
                item.source_id == Some(target_source) && item.kind == LayerFragmentKind::BorderBox
            })
            .unwrap()
            .fragment_id;
        let mut stale = identity();
        stale.revision += 1;
        assert_eq!(
            stack.native_rect_clip_aabb_observation(
                &stale,
                target,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerClipAabbError::IdentityMismatch)
        );
        assert_eq!(
            stack.native_rect_clip_aabb_observation(
                &identity(),
                target,
                [0.0, 1.0],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerClipAabbError::ScrollUnavailable)
        );
        assert_eq!(
            stack.native_rect_clip_aabb_observation(
                &identity(),
                target,
                [0.0, 0.0],
                LayerNestedScrollEvidence::Unavailable
            ),
            Err(NativeLayerClipAabbError::ScrollUnavailable)
        );
        let source = testing::id(&tree, "#p").0;
        let parent = stack
            .items
            .iter_mut()
            .find(|item| {
                item.source_id == Some(source) && item.kind == LayerFragmentKind::BorderBox
            })
            .unwrap();
        parent.world_transform = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        assert_eq!(
            stack.native_rect_clip_aabb_observation(
                &identity(),
                target,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerClipAabbError::InvalidGeometry)
        );
    }
    #[test]
    fn real_unclipped_box_reports_no_clip() {
        let (tree, snapshot, _) = testing::layout(
            "<!doctype html><body style='margin:0'><div id=t style='width:10px;height:20px'></div></body>",
            "", (100.0, 100.0), Some(1.0),
        );
        let stack = snapshot.capture_layer_stack(identity(), 10_000);
        let source = testing::id(&tree, "#t").0;
        let item = stack
            .items
            .iter()
            .find(|item| {
                item.source_id == Some(source) && item.kind == LayerFragmentKind::BorderBox
            })
            .unwrap();
        let observation = stack
            .native_rect_clip_aabb_observation(
                &identity(),
                item.fragment_id,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
            )
            .unwrap();
        assert_eq!(observation.relation, NativeLayerClipAabbRelation::NoClip);
        assert_eq!(observation.clips_examined, 0);
    }

    #[test]
    fn real_extreme_translation_rejects_collapsed_clip_corners() {
        for (translation, invalid) in [("100px", false), ("1e38px", true)] {
            let html = format!("<!doctype html><body style='margin:0'><div style='position:relative;overflow:hidden;width:20px;height:20px;transform:translateX({translation})'><div id=t style='position:absolute;width:10px;height:10px'></div></div></body>");
            let (tree, snapshot, _) = testing::layout(&html, "", (100.0, 100.0), Some(1.0));
            let stack = snapshot.capture_layer_stack(identity(), 10_000);
            let source = testing::id(&tree, "#t").0;
            let item = stack
                .items
                .iter()
                .find(|item| {
                    item.source_id == Some(source) && item.kind == LayerFragmentKind::BorderBox
                })
                .unwrap();
            let observed = stack.native_rect_clip_aabb_observation(
                &identity(),
                item.fragment_id,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
            );
            if invalid {
                let chain = stack.native_rect_clip_chain(item.fragment_id).unwrap();
                assert_eq!(chain.clips.len(), 1);
                assert_eq!(chain.clips[0].clip.rect[2..], [20.0, 20.0]);
                let [a, b, c, d, x, _] = chain.clips[0].owner_layout_transform;
                assert_eq!(a * d - b * c, 1.0);
                assert!(x.is_finite() && x > 1e37);
                assert_eq!(observed, Err(NativeLayerClipAabbError::InvalidGeometry));
            } else {
                assert_eq!(
                    observed.unwrap().relation,
                    NativeLayerClipAabbRelation::IntersectsAll
                );
            }
        }
    }
}
