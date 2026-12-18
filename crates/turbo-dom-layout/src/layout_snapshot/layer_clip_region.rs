//! Polygon intersections of captured flat rectangular native clips.
use super::{
    LayerCaptureIdentity, LayerNestedScrollEvidence, LayerStackSnapshot, NativeLayerClipChainError,
};

const MAX_VERTICES: usize = 4096;
type Point = [f64; 2];

/// Intersection of the target fragment rectangle and captured rectangular clips.
/// Coordinates are document CSS pixels, with floating-point geometry precision.
/// This does not certify a complete browser clip chain, painted coverage,
/// visibility, hit eligibility, frame clips, or occlusion. Empty means only that
/// these native geometric inputs have no positive-area intersection.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerClipRegion {
    pub identity: LayerCaptureIdentity,
    pub target_fragment_id: usize,
    pub polygon: Vec<[f64; 2]>,
    pub area: f64,
    pub clips_examined: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NativeLayerClipRegionError {
    #[error("clip evidence identity does not match the capture")]
    IdentityMismatch,
    #[error("zero root and nested scroll evidence is unavailable")]
    ScrollUnavailable,
    #[error("rounded clip geometry is unsupported")]
    RoundedClip,
    #[error("native geometry is invalid, singular, or numerically unrepresentable")]
    InvalidGeometry,
    #[error("clip polygon exceeds its vertex budget")]
    VertexBudget,
    #[error(transparent)]
    ClipChain(#[from] NativeLayerClipChainError),
}

fn cross(a: Point, b: Point, p: Point) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

fn area(polygon: &[Point]) -> f64 {
    // Translate to the first point to reduce cancellation for distant geometry.
    let Some(&origin) = polygon.first() else {
        return 0.0;
    };
    polygon
        .windows(2)
        .map(|p| cross(origin, p[0], p[1]))
        .sum::<f64>()
        .abs()
        * 0.5
}

fn quad(rect: [f64; 4], matrix: [f32; 6]) -> Result<Vec<Point>, NativeLayerClipRegionError> {
    let [x, y, w, h] = rect;
    let [a, b, c, d, e, f] = matrix.map(f64::from);
    let determinant = a * d - b * c;
    if rect.iter().any(|v| !v.is_finite())
        || w < 0.0
        || h < 0.0
        || !determinant.is_finite()
        || determinant == 0.0
    {
        return Err(NativeLayerClipRegionError::InvalidGeometry);
    }
    let mut points = vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
    for p in &mut points {
        *p = [a * p[0] + c * p[1] + e, b * p[0] + d * p[1] + f];
        if p.iter().any(|v| !v.is_finite()) {
            return Err(NativeLayerClipRegionError::InvalidGeometry);
        }
    }
    if determinant < 0.0 {
        points.reverse();
    }
    Ok(points)
}

fn intersect(
    mut subject: Vec<Point>,
    clip: &[Point],
) -> Result<Vec<Point>, NativeLayerClipRegionError> {
    if area(clip) == 0.0 {
        return Ok(Vec::new());
    }
    for i in 0..clip.len() {
        let a = clip[i];
        let b = clip[(i + 1) % clip.len()];
        let output = intersect_edge(&subject, a, b)?;
        if output.len() > MAX_VERTICES {
            return Err(NativeLayerClipRegionError::VertexBudget);
        }
        subject = output;
    }
    Ok(subject)
}

impl LayerStackSnapshot {
    /// Intersect a fragment's affine rectangle with all captured flat rectangle
    /// clip inputs. Unlike independent AABB tests, this preserves rotated edges
    /// and intersects the clips together. Rounded clips fail explicitly.
    /// The caller attests zero root/nested scroll for this exact revision.
    /// Identity equality checks join labels only; they do not prove freshness.
    pub fn native_rect_clip_region(
        &self,
        identity: &LayerCaptureIdentity,
        target_fragment_id: usize,
        root_scroll: [f64; 2],
        nested_scroll: LayerNestedScrollEvidence,
    ) -> Result<NativeLayerClipRegion, NativeLayerClipRegionError> {
        if identity != &self.identity {
            return Err(NativeLayerClipRegionError::IdentityMismatch);
        }
        if root_scroll != [0.0, 0.0] || nested_scroll != LayerNestedScrollEvidence::AllZero {
            return Err(NativeLayerClipRegionError::ScrollUnavailable);
        }
        let chain = self.native_rect_clip_chain(target_fragment_id)?;
        let target = self
            .items
            .iter()
            .find(|item| item.fragment_id == target_fragment_id)
            .ok_or(NativeLayerClipChainError::TargetUnavailable)?;
        let mut polygon = quad(
            target.border_or_fragment_rect.map(f64::from),
            target.world_transform,
        )?;
        polygon = intersect_clips(polygon, &chain.clips)?;
        let area = finish_polygon(&mut polygon)?;
        Ok(NativeLayerClipRegion {
            identity: self.identity.clone(),
            target_fragment_id,
            polygon,
            area,
            clips_examined: chain.clips.len(),
        })
    }
}

fn intersect_edge(
    subject: &[Point],
    a: Point,
    b: Point,
) -> Result<Vec<Point>, NativeLayerClipRegionError> {
    let mut output = Vec::new();
    if let Some(&last) = subject.last() {
        let mut previous = last;
        let mut previous_side = cross(a, b, previous);
        for &current in subject {
            let current_side = cross(a, b, current);
            if !previous_side.is_finite() || !current_side.is_finite() {
                return Err(NativeLayerClipRegionError::InvalidGeometry);
            }
            if (previous_side >= 0.0) != (current_side >= 0.0) {
                let t = previous_side / (previous_side - current_side);
                let point = [
                    previous[0] + t * (current[0] - previous[0]),
                    previous[1] + t * (current[1] - previous[1]),
                ];
                if point.iter().any(|v| !v.is_finite()) {
                    return Err(NativeLayerClipRegionError::InvalidGeometry);
                }
                output.push(point);
            }
            if current_side >= 0.0 {
                output.push(current);
            }
            previous = current;
            previous_side = current_side;
        }
    }
    Ok(output)
}
fn intersect_clips(
    mut polygon: Vec<Point>,
    clips: &[super::NativeLayerClipEntry],
) -> Result<Vec<Point>, NativeLayerClipRegionError> {
    for entry in clips {
        if entry
            .clip
            .radii
            .iter()
            .flatten()
            .any(|&radius| radius != 0.0)
        {
            return Err(NativeLayerClipRegionError::RoundedClip);
        }
        let [x, y, w, h] = entry.clip.rect.map(f64::from);
        let clip = quad(
            [
                x + f64::from(entry.owner_border_origin[0]),
                y + f64::from(entry.owner_border_origin[1]),
                w,
                h,
            ],
            entry.owner_layout_transform,
        )?;
        polygon = intersect(polygon, &clip)?;
    }
    Ok(polygon)
}

fn finish_polygon(polygon: &mut Vec<Point>) -> Result<f64, NativeLayerClipRegionError> {
    let area = area(polygon);
    if !area.is_finite() {
        return Err(NativeLayerClipRegionError::InvalidGeometry);
    }
    if area == 0.0 {
        polygon.clear();
    }
    Ok(area)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{layout_snapshot::LayerFragmentKind, live::testing};

    fn identity() -> LayerCaptureIdentity {
        LayerCaptureIdentity {
            snapshot_id: 1,
            frame_id: 2,
            document_id: 3,
            revision: 4,
        }
    }
    fn target(stack: &LayerStackSnapshot, source: u64) -> usize {
        stack
            .items
            .iter()
            .find(|item| {
                item.source_id == Some(source) && item.kind == LayerFragmentKind::BorderBox
            })
            .unwrap()
            .fragment_id
    }
    #[test]
    fn intersects_regions_together_and_preserves_affine_edges() {
        let rect = |r| quad(r, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]).unwrap();
        let subject = rect([0.0, 0.0, 100.0, 100.0]);
        let left = intersect(subject, &rect([0.0, 0.0, 40.0, 100.0])).unwrap();
        assert_eq!(area(&left), 4000.0);
        assert!(intersect(left, &rect([60.0, 0.0, 40.0, 100.0]))
            .unwrap()
            .is_empty());
        let reflected = quad([0.0, 0.0, 10.0, 10.0], [-1.0, 0.0, 0.0, 1.0, 10.0, 0.0]).unwrap();
        assert_eq!(
            area(&intersect(rect([5.0, 0.0, 10.0, 10.0]), &reflected).unwrap()),
            50.0
        );
        let edge = intersect(rect([0.0, 0.0, 10.0, 10.0]), &rect([10.0, 0.0, 10.0, 10.0])).unwrap();
        assert_eq!(area(&edge), 0.0);
    }
    #[test]
    fn rotated_native_clip_removes_aabb_false_positive() {
        let html="<!doctype html><body style='margin:0'><div style='position:absolute;left:100px;top:50px;width:50px;height:50px;overflow:hidden;transform:rotate(45deg);transform-origin:0 0'><div id=outside style='position:absolute;left:55px;top:10px;width:10px;height:10px'></div><div id=partial style='position:absolute;left:45px;top:10px;width:10px;height:10px'></div></div></body>";
        let (tree, snapshot, _) = testing::layout(html, "", (300.0, 300.0), Some(1.0));
        let stack = snapshot.capture_layer_stack(identity(), 10_000);
        let outside = target(&stack, testing::id(&tree, "#outside").0);
        assert_eq!(
            stack
                .native_rect_clip_aabb_observation(
                    &identity(),
                    outside,
                    [0.0, 0.0],
                    LayerNestedScrollEvidence::AllZero
                )
                .unwrap()
                .relation,
            super::super::NativeLayerClipAabbRelation::IntersectsAll
        );
        let observe = |id| {
            stack
                .native_rect_clip_region(
                    &identity(),
                    id,
                    [0.0, 0.0],
                    LayerNestedScrollEvidence::AllZero,
                )
                .unwrap()
        };
        assert!(observe(outside).polygon.is_empty());
        let partial = observe(target(&stack, testing::id(&tree, "#partial").0));
        assert!((partial.area - 50.0).abs() < 0.001, "{partial:?}");
        assert_eq!(partial.polygon.len(), 4);
        assert!(partial.clips_examined > 0);
    }
    #[test]
    fn region_samples_match_pinned_chrome_hits() {
        use sha2::{Digest, Sha256};
        let control: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/layer-clip-region-chrome158.json"
        ))
        .unwrap();
        assert_eq!(control["browser"], "158.0.8127.88");
        assert_eq!(
            control["executableSha256"],
            "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
        );
        assert_eq!(
            control["probeSha256"],
            format!(
                "{:x}",
                Sha256::digest(include_bytes!(
                    "../../../../scripts/layer-clip-region-chrome-control.mjs"
                ))
            )
        );
        let (tree, snapshot, _) = testing::layout(
            control["html"].as_str().unwrap(),
            "",
            (300.0, 300.0),
            Some(1.0),
        );
        let stack = snapshot.capture_layer_stack(identity(), 10_000);
        for selector in ["#partial", "#outside"] {
            let id = target(&stack, testing::id(&tree, selector).0);
            let region = stack
                .native_rect_clip_region(
                    &identity(),
                    id,
                    [0.0, 0.0],
                    LayerNestedScrollEvidence::AllZero,
                )
                .unwrap();
            for sample in control["samples"].as_array().unwrap() {
                let point = [
                    sample["viewport"][0].as_f64().unwrap(),
                    sample["viewport"][1].as_f64().unwrap(),
                ];
                let inside = !region.polygon.is_empty()
                    && (0..region.polygon.len()).all(|i| {
                        cross(
                            region.polygon[i],
                            region.polygon[(i + 1) % region.polygon.len()],
                            point,
                        ) > 0.0
                    });
                let hit = sample["hits"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|name| name.as_str() == Some(&selector[1..]));
                assert_eq!(inside, hit, "{selector}: {sample}");
            }
            #[cfg(feature = "serde")]
            {
                let serialized = serde_json::to_value(&region).unwrap();
                assert_eq!(serialized["identity"]["revision"], 4);
                assert!(serialized["area"].is_number());
            }
        }
    }
    #[test]
    fn fails_closed_on_rounded_stale_scroll_and_singular_inputs() {
        let (tree,snapshot,_)=testing::layout("<!doctype html><body><div id=p style='overflow:hidden;position:relative;width:50px;height:50px;border-radius:5px'><div id=c style='width:10px;height:10px'></div></div></body>","",(100.0,100.0),Some(1.0));
        let mut stack = snapshot.capture_layer_stack(identity(), 10_000);
        let id = target(&stack, testing::id(&tree, "#c").0);
        let observe = |s: &LayerStackSnapshot, i: &LayerCaptureIdentity, scroll, nested| {
            s.native_rect_clip_region(i, id, scroll, nested)
        };
        assert_eq!(
            observe(
                &stack,
                &identity(),
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerClipRegionError::RoundedClip)
        );
        let mut stale = identity();
        stale.revision += 1;
        assert_eq!(
            observe(
                &stack,
                &stale,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerClipRegionError::IdentityMismatch)
        );
        assert_eq!(
            observe(
                &stack,
                &identity(),
                [0.0, 1.0],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerClipRegionError::ScrollUnavailable)
        );
        assert_eq!(
            observe(
                &stack,
                &identity(),
                [0.0, 0.0],
                LayerNestedScrollEvidence::Unavailable
            ),
            Err(NativeLayerClipRegionError::ScrollUnavailable)
        );
        stack
            .items
            .iter_mut()
            .find(|item| item.fragment_id == id)
            .unwrap()
            .world_transform = [0.0; 6];
        assert_eq!(
            observe(
                &stack,
                &identity(),
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerClipRegionError::InvalidGeometry)
        );
    }
    #[test]
    fn real_zero_axis_overflow_clip_has_empty_region() {
        for (width, height) in [(0, 20), (20, 0), (20, 20)] {
            let html = format!("<!doctype html><body style='margin:0'><div style='position:relative;overflow:hidden;width:{width}px;height:{height}px'><div id=t style='position:absolute;width:10px;height:10px'></div></div></body>");
            let (tree, snapshot, _) = testing::layout(&html, "", (100.0, 100.0), Some(1.0));
            let stack = snapshot.capture_layer_stack(identity(), 10_000);
            let id = target(&stack, testing::id(&tree, "#t").0);
            let region = stack
                .native_rect_clip_region(
                    &identity(),
                    id,
                    [0.0, 0.0],
                    LayerNestedScrollEvidence::AllZero,
                )
                .unwrap();
            assert_eq!(region.clips_examined, 1);
            if width == 0 || height == 0 {
                assert_eq!(region.polygon, Vec::<Point>::new());
                assert_eq!(region.area, 0.0);
            } else {
                assert_eq!(region.area, 100.0);
            }
        }
    }
}

#[cfg(test)]
mod final_numeric_boundary_tests {
    use super::{area, intersect, quad, NativeLayerClipRegionError as Error, MAX_VERTICES};

    #[test]
    fn finite_affine_inputs_reject_projected_overflow() {
        let twice = [2.0, 0.0, 0.0, 2.0, 0.0, 0.0];
        assert!(quad([1e100, 0.0, 1.0, 1.0], twice).is_ok());
        assert_eq!(
            quad([f64::MAX, 0.0, 1.0, 1.0], twice),
            Err(Error::InvalidGeometry)
        );
    }

    #[test]
    fn finite_polygon_inputs_reject_overflowing_side_and_intersection_math() {
        let diamond = [[-1.0, 0.0], [0.0, -1.0], [1.0, 0.0], [0.0, 1.0]];
        assert_eq!(
            intersect(
                vec![[f64::MAX, f64::MAX], [f64::MAX, 0.0], [0.0, f64::MAX]],
                &diamond
            ),
            Err(Error::InvalidGeometry)
        );
        let unit = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let clipped = intersect(vec![[0.0, 2.0], [1.0, 2.0], [0.0, -2.0]], &unit).unwrap();
        assert!(area(&clipped) > 0.0);
        assert_eq!(
            intersect(vec![[0.0, 1e308], [1.0, 1e308], [0.0, -1e308]], &unit),
            Err(Error::InvalidGeometry)
        );
    }

    #[test]
    fn polygon_clipping_keeps_its_exact_vertex_limit() {
        let clip = [[-2.0, -2.0], [2.0, -2.0], [2.0, 2.0], [-2.0, 2.0]];
        let polygon = |count: usize| {
            (0..count)
                .map(|i| {
                    let angle = std::f64::consts::TAU * i as f64 / count as f64;
                    [angle.cos(), angle.sin()]
                })
                .collect()
        };
        assert_eq!(
            intersect(polygon(MAX_VERTICES), &clip).unwrap().len(),
            MAX_VERTICES
        );
        assert_eq!(
            intersect(polygon(MAX_VERTICES + 1), &clip),
            Err(Error::VertexBudget)
        );
    }
}
