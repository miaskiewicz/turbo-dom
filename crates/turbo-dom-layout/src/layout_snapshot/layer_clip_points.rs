//! Analytic point evidence for native affine rounded-rectangle clip inputs.
use super::{
    LayerCaptureIdentity, LayerNestedScrollEvidence, LayerStackSnapshot, NativeLayerClipChain,
    NativeLayerClipChainError,
};

const MAX_POINTS: usize = 256;

/// Closed geometric containment, independent of painted pixels and hit testing.
/// Zero-area target/clip rectangles contain no points. No edge antialiasing or
/// raster sample convention is implied by a point exactly on a boundary.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerClipPoint {
    pub point_css_px: [f64; 2],
    pub target_contains_point: bool,
    pub clips_contain_point: bool,
    /// Index in the returned native clip chain, in painter application order.
    pub first_excluding_clip: Option<usize>,
}

/// Owned inputs and sample classifications from one native rectangle clip chain.
/// Rounded elliptical corners are included analytically, without tessellation.
/// The chain's CSS/vector/frame completeness and visibility flags stay false.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerClipPointBatch {
    pub chain: NativeLayerClipChain,
    pub target_rect: [f32; 4],
    pub target_layout_transform: [f32; 6],
    pub samples: Vec<NativeLayerClipPoint>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NativeLayerClipPointError {
    #[error("clip evidence identity does not match the capture")]
    IdentityMismatch,
    #[error("zero root and nested scroll evidence is unavailable")]
    ScrollUnavailable,
    #[error("clip sample count exceeds 256")]
    PointBudget,
    #[error("clip point is not finite")]
    InvalidPoint,
    #[error("native geometry is invalid, singular, or numerically unrepresentable")]
    InvalidGeometry,
    #[error("captured corner radii overlap or are invalid")]
    InvalidRadii,
    #[error(transparent)]
    ClipChain(#[from] NativeLayerClipChainError),
}

pub(super) struct Shape {
    rect: [f64; 4],
    radii: [[f64; 2]; 4],
    matrix: [f64; 6],
    determinant: f64,
}
impl Shape {
    pub(super) fn new(
        rect: [f64; 4],
        mut radii: [[f64; 2]; 4],
        matrix: [f32; 6],
    ) -> Result<Self, NativeLayerClipPointError> {
        let matrix = matrix.map(f64::from);
        let [a, b, c, d, _, _] = matrix;
        let determinant = a * d - b * c;
        if rect.iter().chain(matrix.iter()).any(|v| !v.is_finite())
            || rect[2] < 0.0
            || rect[3] < 0.0
            || determinant == 0.0
            || !determinant.is_finite()
        {
            return Err(NativeLayerClipPointError::InvalidGeometry);
        }
        validate_projection(rect, matrix)?;
        validate_radii(rect, &mut radii)?;
        Ok(Self {
            rect,
            radii,
            matrix,
            determinant,
        })
    }
    pub(super) fn local_point(
        &self,
        point: [f64; 2],
    ) -> Result<[f64; 2], NativeLayerClipPointError> {
        let [a, b, c, d, e, f] = self.matrix;
        let dx = point[0] - e;
        let dy = point[1] - f;
        let x = (d * dx - c * dy) / self.determinant;
        let y = (a * dy - b * dx) / self.determinant;
        if !x.is_finite() || !y.is_finite() {
            return Err(NativeLayerClipPointError::InvalidGeometry);
        }
        Ok([x, y])
    }

    pub(super) fn contains(&self, point: [f64; 2]) -> Result<bool, NativeLayerClipPointError> {
        let [x, y] = self.local_point(point)?;
        let [left, top, width, height] = self.rect;
        let right = left + width;
        let bottom = top + height;
        if width == 0.0 || height == 0.0 || x < left || x > right || y < top || y > bottom {
            return Ok(false);
        }
        Ok(self.contains_corners(x, y, left, top, right, bottom))
    }
    fn contains_corners(
        &self,
        x: f64,
        y: f64,
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
    ) -> bool {
        for (i, [rx, ry]) in self.radii.into_iter().enumerate() {
            if rx == 0.0 || ry == 0.0 {
                continue;
            }
            let (cx, cy, in_x, in_y) =
                corner_position(i, [rx, ry], [x, y], [left, top, right, bottom]);
            if in_x && in_y {
                let dx = (x - cx) / rx;
                let dy = (y - cy) / ry;
                return dx * dx + dy * dy <= 1.0;
            }
        }
        true
    }
}

impl LayerStackSnapshot {
    /// Classify at most 256 document-space points against the actual affine
    /// target rectangle and captured rounded-rectangle clip inputs. Radii must
    /// already be resolved and nonoverlapping; they are not silently refitted.
    /// Root/nested scroll must be zero and host-attested at this identity.
    /// Labels alone do not prove freshness. No guest code or events run.
    ///
    /// This does not inspect CSS/vector/frame clips or establish painted
    /// coverage, visibility, occlusion, pointer eligibility or browser hits.
    pub fn native_rounded_clip_point_observations(
        &self,
        identity: &LayerCaptureIdentity,
        target_fragment_id: usize,
        points: &[[f64; 2]],
        root_scroll: [f64; 2],
        nested_scroll: LayerNestedScrollEvidence,
    ) -> Result<NativeLayerClipPointBatch, NativeLayerClipPointError> {
        validate_capture(identity, &self.identity, root_scroll, nested_scroll)?;
        validate_points(points)?;
        let chain = self.native_rect_clip_chain(target_fragment_id)?;
        let target = self
            .items
            .iter()
            .find(|item| item.fragment_id == target_fragment_id)
            .ok_or(NativeLayerClipChainError::TargetUnavailable)?;
        let target_shape = Shape::new(
            target.border_or_fragment_rect.map(f64::from),
            [[0.0; 2]; 4],
            target.world_transform,
        )?;
        let shapes = rounded_shapes(&chain)?;
        let samples = rounded_samples(points, &target_shape, &shapes)?;
        Ok(NativeLayerClipPointBatch {
            chain,
            target_rect: target.border_or_fragment_rect,
            target_layout_transform: target.world_transform,
            samples,
        })
    }
}

fn validate_projection(rect: [f64; 4], matrix: [f64; 6]) -> Result<(), NativeLayerClipPointError> {
    let [a, b, c, d, _, _] = matrix;
    // A positive rectangle whose projected axes collapse cannot support
    // a reliable point observation at this floating-point precision.
    if rect[2] > 0.0 && rect[3] > 0.0 {
        let project = |x, y| [a * x + c * y + matrix[4], b * x + d * y + matrix[5]];
        let origin = project(rect[0], rect[1]);
        let right = project(rect[0] + rect[2], rect[1]);
        let bottom = project(rect[0], rect[1] + rect[3]);
        let area = (right[0] - origin[0]) * (bottom[1] - origin[1])
            - (right[1] - origin[1]) * (bottom[0] - origin[0]);
        if !area.is_finite() || area == 0.0 {
            return Err(NativeLayerClipPointError::InvalidGeometry);
        }
    }
    Ok(())
}
fn validate_radii(
    rect: [f64; 4],
    radii: &mut [[f64; 2]; 4],
) -> Result<(), NativeLayerClipPointError> {
    if radii.iter().flatten().any(|r| !r.is_finite() || *r < 0.0) {
        return Err(NativeLayerClipPointError::InvalidRadii);
    }
    // A CSS corner with either zero radius is square.
    for corner in radii.iter_mut() {
        if corner[0] == 0.0 || corner[1] == 0.0 {
            *corner = [0.0; 2];
        }
    }
    let [tl, tr, br, bl] = *radii;
    if tl[0] + tr[0] > rect[2]
        || bl[0] + br[0] > rect[2]
        || tl[1] + bl[1] > rect[3]
        || tr[1] + br[1] > rect[3]
    {
        return Err(NativeLayerClipPointError::InvalidRadii);
    }
    Ok(())
}
fn corner_position(
    i: usize,
    [rx, ry]: [f64; 2],
    [x, y]: [f64; 2],
    [left, top, right, bottom]: [f64; 4],
) -> (f64, f64, bool, bool) {
    let cx = if i == 0 || i == 3 {
        left + rx
    } else {
        right - rx
    };
    let cy = if i < 2 { top + ry } else { bottom - ry };
    let in_x = if i == 0 || i == 3 { x < cx } else { x > cx };
    let in_y = if i < 2 { y < cy } else { y > cy };
    (cx, cy, in_x, in_y)
}
fn rounded_samples(
    points: &[[f64; 2]],
    target_shape: &Shape,
    shapes: &[Shape],
) -> Result<Vec<NativeLayerClipPoint>, NativeLayerClipPointError> {
    let mut samples = Vec::with_capacity(points.len());
    for &point in points {
        let target_contains_point = target_shape.contains(point)?;
        let mut first_excluding_clip = None;
        for (index, shape) in shapes.iter().enumerate() {
            if !shape.contains(point)? {
                first_excluding_clip = Some(index);
                break;
            }
        }
        samples.push(NativeLayerClipPoint {
            point_css_px: point,
            target_contains_point,
            clips_contain_point: first_excluding_clip.is_none(),
            first_excluding_clip,
        });
    }
    Ok(samples)
}

fn validate_points(points: &[[f64; 2]]) -> Result<(), NativeLayerClipPointError> {
    if points.len() > MAX_POINTS {
        return Err(NativeLayerClipPointError::PointBudget);
    }
    if points.iter().flatten().any(|v| !v.is_finite()) {
        return Err(NativeLayerClipPointError::InvalidPoint);
    }
    Ok(())
}

fn rounded_shapes(
    chain: &super::NativeLayerClipChain,
) -> Result<Vec<Shape>, NativeLayerClipPointError> {
    let shapes = chain
        .clips
        .iter()
        .map(|entry| {
            let [x, y, w, h] = entry.clip.rect.map(f64::from);
            Shape::new(
                [
                    x + f64::from(entry.owner_border_origin[0]),
                    y + f64::from(entry.owner_border_origin[1]),
                    w,
                    h,
                ],
                entry.clip.radii.map(|r| r.map(f64::from)),
                entry.owner_layout_transform,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(shapes)
}

fn validate_capture(
    identity: &LayerCaptureIdentity,
    actual: &LayerCaptureIdentity,
    root_scroll: [f64; 2],
    nested_scroll: LayerNestedScrollEvidence,
) -> Result<(), NativeLayerClipPointError> {
    if identity != actual {
        return Err(NativeLayerClipPointError::IdentityMismatch);
    }
    if root_scroll != [0.0, 0.0] || nested_scroll != LayerNestedScrollEvidence::AllZero {
        return Err(NativeLayerClipPointError::ScrollUnavailable);
    }
    Ok(())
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
    #[test]
    fn analytic_ellipse_corners_reflections_and_boundary_rules() {
        let shape = Shape::new(
            [0.0, 0.0, 100.0, 60.0],
            [[30.0, 15.0]; 4],
            [-1.0, 0.0, 0.0, 1.0, 100.0, 0.0],
        )
        .unwrap();
        assert!(!shape.contains([99.0, 1.0]).unwrap());
        assert!(shape.contains([80.0, 10.0]).unwrap());
        assert!(shape.contains([50.0, 30.0]).unwrap());
        assert!(shape.contains([70.0, 0.0]).unwrap());
        let zero = Shape::new(
            [0.0, 0.0, 0.0, 20.0],
            [[0.0; 2]; 4],
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        )
        .unwrap();
        assert!(!zero.contains([0.0, 10.0]).unwrap());
        let square = Shape::new(
            [0.0, 0.0, 10.0, 10.0],
            [[0.0, 5.0]; 4],
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        )
        .unwrap();
        assert!(square.contains([0.0, 0.0]).unwrap());
        assert!(matches!(
            Shape::new(
                [0.0, 0.0, 10.0, 10.0],
                [[6.0; 2]; 4],
                [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
            ),
            Err(NativeLayerClipPointError::InvalidRadii)
        ));
    }
    fn fixture() -> (LayerStackSnapshot, usize) {
        let (tree,snapshot,_)=testing::layout("<!doctype html><body style='margin:0'><div style='position:relative;width:100px;height:60px;overflow:hidden;border-radius:30px / 15px'><div id=target style='position:absolute;width:100px;height:60px;z-index:999'></div></div></body>","",(300.0,300.0),Some(1.0));
        let stack = snapshot.capture_layer_stack(identity(), 10_000);
        let source = testing::id(&tree, "#target").0;
        let target = stack
            .items
            .iter()
            .find(|i| i.source_id == Some(source) && i.kind == LayerFragmentKind::BorderBox)
            .unwrap()
            .fragment_id;
        (stack, target)
    }
    #[test]
    fn reports_owned_round_clip_inputs_without_claiming_visibility() {
        let (stack, target) = fixture();
        let batch = stack
            .native_rounded_clip_point_observations(
                &identity(),
                target,
                &[[1.0, 1.0], [20.0, 10.0], [50.0, 30.0]],
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
            )
            .unwrap();
        assert!(batch.samples.iter().all(|s| s.target_contains_point));
        assert!(!batch.samples[0].clips_contain_point);
        assert!(batch.samples[0].first_excluding_clip.is_some());
        assert!(batch.samples[1].clips_contain_point && batch.samples[2].clips_contain_point);
        assert!(batch.chain.clips.iter().any(|clip| clip
            .clip
            .radii
            .iter()
            .flatten()
            .any(|r| *r > 0.0)));
        assert!(
            !batch.chain.pixel_visibility_established
                && !batch.chain.frame_clips_included
                && !batch.chain.css_clip_paths_complete
        );
        drop(stack);
        assert!(!batch.chain.clips.is_empty());
        #[cfg(feature = "serde")]
        {
            let json = serde_json::to_value(&batch).unwrap();
            assert_eq!(json["chain"]["identity"]["revision"], 4);
            assert_eq!(json["chain"]["pixel_visibility_established"], false);
        }
    }
    #[test]
    fn rounded_clip_samples_match_four_pinned_chrome_controls() {
        use sha2::{Digest, Sha256};
        let control: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/layer-rounded-clips-chrome158.json"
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
                    "../../../../scripts/layer-rounded-clips-chrome-control.mjs"
                ))
            )
        );
        assert_eq!(control["viewport"], serde_json::json!([300, 300]));
        assert_eq!(control["deviceScaleFactor"], 1);
        assert_eq!(control["results"].as_array().unwrap().len(), 4);
        let mut count = 0;
        let mut excluded = 0;
        let mut included = 0;
        for case in control["results"].as_array().unwrap() {
            let (tree, snapshot, _) = testing::certified_clip_layout_in_viewport(
                case["html"].as_str().unwrap(),
                (300.0, 300.0),
            );
            let stack = snapshot.capture_layer_stack(identity(), 10_000);
            let source = testing::id(&tree, "#target").0;
            let target = stack
                .items
                .iter()
                .find(|i| i.source_id == Some(source) && i.kind == LayerFragmentKind::BorderBox)
                .unwrap()
                .fragment_id;
            let samples = case["result"]["samples"].as_array().unwrap();
            let points = samples
                .iter()
                .map(|sample| {
                    [
                        sample["viewport"][0].as_f64().unwrap(),
                        sample["viewport"][1].as_f64().unwrap(),
                    ]
                })
                .collect::<Vec<_>>();
            let batch = stack
                .native_rounded_clip_point_observations(
                    &identity(),
                    target,
                    &points,
                    [0.0, 0.0],
                    LayerNestedScrollEvidence::AllZero,
                )
                .unwrap();
            assert!(
                batch.chain.clips.iter().any(|clip| clip
                    .clip
                    .radii
                    .iter()
                    .flatten()
                    .any(|r| *r > 0.0)),
                "{}",
                case["name"]
            );
            for (native, chrome) in batch.samples.iter().zip(samples) {
                let hit = chrome["hits"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|name| name.as_str() == Some("target"));
                assert!(native.target_contains_point, "{}: {native:?}", case["name"]);
                assert_eq!(
                    native.clips_contain_point, hit,
                    "{}: {native:?} Chrome {chrome}",
                    case["name"]
                );
                if native.clips_contain_point {
                    included += 1;
                } else {
                    excluded += 1;
                    assert!(native.first_excluding_clip.is_some());
                }
                count += 1;
            }
        }
        assert_eq!(count, 25);
        assert!(included >= 10 && excluded >= 10);
    }
    #[test]
    fn rejects_stale_scroll_budget_invalid_points_and_singular_target() {
        let (mut stack, target) = fixture();
        let query =
            |s: &LayerStackSnapshot, i: &LayerCaptureIdentity, p: &[[f64; 2]], scroll, nested| {
                s.native_rounded_clip_point_observations(i, target, p, scroll, nested)
            };
        let mut stale = identity();
        stale.revision += 1;
        assert_eq!(
            query(
                &stack,
                &stale,
                &[],
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerClipPointError::IdentityMismatch)
        );
        assert_eq!(
            query(
                &stack,
                &identity(),
                &[],
                [0.0, 1.0],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerClipPointError::ScrollUnavailable)
        );
        assert_eq!(
            query(
                &stack,
                &identity(),
                &[],
                [0.0, 0.0],
                LayerNestedScrollEvidence::Unavailable
            ),
            Err(NativeLayerClipPointError::ScrollUnavailable)
        );
        assert_eq!(
            query(
                &stack,
                &identity(),
                &[[0.0; 2]; 257],
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerClipPointError::PointBudget)
        );
        assert_eq!(
            query(
                &stack,
                &identity(),
                &[[f64::NAN, 0.0]],
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerClipPointError::InvalidPoint)
        );
        stack
            .items
            .iter_mut()
            .find(|i| i.fragment_id == target)
            .unwrap()
            .world_transform = [0.0; 6];
        assert_eq!(
            query(
                &stack,
                &identity(),
                &[],
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerClipPointError::InvalidGeometry)
        );
    }
}

#[cfg(test)]
mod final_numeric_boundary_tests {
    use super::{NativeLayerClipPointError as Error, Shape};

    #[test]
    fn rounded_rectangle_rejects_negative_and_nonfinite_radii() {
        let rect = [0.0, 0.0, 10.0, 10.0];
        let identity = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        assert!(Shape::new(rect, [[1.0; 2]; 4], identity).is_ok());
        for invalid in [-1.0, f64::NAN, f64::INFINITY] {
            let mut radii = [[1.0; 2]; 4];
            radii[0][0] = invalid;
            assert!(matches!(
                Shape::new(rect, radii, identity),
                Err(Error::InvalidRadii)
            ));
        }
    }

    #[test]
    fn inverse_query_rejects_overflow_from_finite_coordinates() {
        let shape = Shape::new(
            [0.0, 0.0, 1.0, 1.0],
            [[0.0; 2]; 4],
            [1e-30, 0.0, 0.0, 1e-30, 0.0, 0.0],
        )
        .unwrap();
        assert!(shape
            .local_point([1.0, 1.0])
            .unwrap()
            .into_iter()
            .all(f64::is_finite));
        assert_eq!(
            shape.local_point([f64::MAX, f64::MAX]),
            Err(Error::InvalidGeometry)
        );
    }
}
