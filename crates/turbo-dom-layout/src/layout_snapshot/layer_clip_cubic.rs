//! Same-snapshot cubic path samples with explicit conservative edge uncertainty.
use super::{
    layer_clip_points::Shape, LayerCaptureIdentity, LayerNestedScrollEvidence, LayoutSnapshot,
    NativeLayerClipChain, NativeLayerClipKind, NativeLayerClipPointError,
    NativeLayerVectorClipPointError,
};
use kurbo::{ParamCurve, Shape as KurboShape};
use std::collections::BTreeMap;

const MAX_SEGMENTS: usize = 64;
const MAX_CONTOURS: usize = 16;
const DEPTH: u8 = 4;
const EDGE_GUARD: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum NativeLayerCubicPointRelation {
    Inside,
    Outside,
    NearVectorEdge,
}

/// Actual native path knots and cubic controls; no polyline conversion.
/// Controls are aligned to ending vertices, in the owner's local CSS-pixel frame.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerCubicClipInput {
    pub clip_index: usize,
    pub owner_fragment_id: usize,
    pub owner_source_id: u64,
    pub points: Vec<[f32; 2]>,
    pub cubic_controls: Vec<Option<[[f32; 2]; 2]>>,
    pub contour_starts: Vec<usize>,
    pub even_odd: bool,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerCubicClipPoint {
    pub point_css_px: [f64; 2],
    pub target_contains_point: bool,
    pub clip_relation: NativeLayerCubicPointRelation,
    pub first_excluding_clip: Option<usize>,
    pub first_near_edge_clip: Option<usize>,
}

/// Native geometric samples only. Near-edge uncertainty is a conservative local
/// control-hull guard, not a measured pixel distance or coverage certificate.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerCubicClipPointBatch {
    pub chain: NativeLayerClipChain,
    pub target_rect: [f32; 4],
    pub target_layout_transform: [f32; 6],
    pub vector_inputs: Vec<NativeLayerCubicClipInput>,
    pub local_edge_guard_css_px: f64,
    pub curve_subdivision_depth: u8,
    pub input_segment_count: usize,
    pub samples: Vec<NativeLayerCubicClipPoint>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NativeLayerCubicClipPointError {
    #[error(transparent)]
    Vector(#[from] NativeLayerVectorClipPointError),
    #[error("native cubic inputs exceed 64 segments or 16 contours")]
    SegmentBudget,
    #[error("no proven cubic input applies to this target")]
    NoCubicInputs,
}

struct CurveInput {
    input: NativeLayerCubicClipInput,
    path: kurbo::BezPath,
    lines: Vec<kurbo::Line>,
    curve_boxes: Vec<[f64; 4]>,
}
fn near_box(point: [f64; 2], rect: [f64; 4]) -> bool {
    let dx = (rect[0] - point[0]).max(0.0).max(point[0] - rect[2]);
    let dy = (rect[1] - point[1]).max(0.0).max(point[1] - rect[3]);
    dx * dx + dy * dy <= EDGE_GUARD * EDGE_GUARD
}
impl CurveInput {
    fn new(input: NativeLayerCubicClipInput) -> Self {
        let mut path = kurbo::BezPath::new();
        for (contour, &start) in input.contour_starts.iter().enumerate() {
            let end = input
                .contour_starts
                .get(contour + 1)
                .copied()
                .unwrap_or(input.points.len());
            let p = input.points[start];
            path.move_to((f64::from(p[0]), f64::from(p[1])));
            for i in start + 1..end {
                let p = input.points[i];
                if let Some([a, b]) = input.cubic_controls[i] {
                    path.curve_to(
                        (f64::from(a[0]), f64::from(a[1])),
                        (f64::from(b[0]), f64::from(b[1])),
                        (f64::from(p[0]), f64::from(p[1])),
                    );
                } else {
                    path.line_to((f64::from(p[0]), f64::from(p[1])));
                }
            }
            path.close_path();
        }
        let mut lines = Vec::new();
        let mut curve_boxes = Vec::new();
        for segment in path.segments() {
            match segment {
                kurbo::PathSeg::Line(line) => lines.push(line),
                kurbo::PathSeg::Cubic(curve) => {
                    let mut pieces = vec![curve];
                    for _ in 0..DEPTH {
                        pieces = pieces
                            .into_iter()
                            .flat_map(|c| {
                                let (a, b) = c.subdivide();
                                [a, b]
                            })
                            .collect();
                    }
                    for c in pieces {
                        let p = [c.p0, c.p1, c.p2, c.p3];
                        curve_boxes.push([
                            p.iter().map(|p| p.x).fold(f64::INFINITY, f64::min),
                            p.iter().map(|p| p.y).fold(f64::INFINITY, f64::min),
                            p.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max),
                            p.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max),
                        ]);
                    }
                }
                kurbo::PathSeg::Quad(_) => {
                    unreachable!("constructed paths use only lines and cubic controls")
                }
            }
        }
        Self {
            input,
            path,
            lines,
            curve_boxes,
        }
    }
    fn relation(&self, point: [f64; 2]) -> NativeLayerCubicPointRelation {
        for line in &self.lines {
            let dx = line.p1.x - line.p0.x;
            let dy = line.p1.y - line.p0.y;
            let len = dx * dx + dy * dy;
            let t = if len == 0.0 {
                0.0
            } else {
                ((point[0] - line.p0.x) * dx + (point[1] - line.p0.y) * dy) / len
            }
            .clamp(0.0, 1.0);
            let x = point[0] - (line.p0.x + t * dx);
            let y = point[1] - (line.p0.y + t * dy);
            if x * x + y * y <= EDGE_GUARD * EDGE_GUARD {
                return NativeLayerCubicPointRelation::NearVectorEdge;
            }
        }
        if self.curve_boxes.iter().any(|&b| near_box(point, b)) {
            return NativeLayerCubicPointRelation::NearVectorEdge;
        }
        let winding = self.path.winding(kurbo::Point::new(point[0], point[1]));
        if if self.input.even_odd {
            winding % 2 != 0
        } else {
            winding != 0
        } {
            NativeLayerCubicPointRelation::Inside
        } else {
            NativeLayerCubicPointRelation::Outside
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerScrolledCubicClipPoint {
    pub point_viewport_css_px: [f64; 2],
    pub target_contains_point: bool,
    pub clip_relation: NativeLayerCubicPointRelation,
    pub first_excluding_clip: Option<usize>,
    pub first_near_edge_clip: Option<usize>,
}

/// Actual unscrolled controls and separate guarded native scroll translations.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerScrolledCubicClipPointBatch {
    pub chain: NativeLayerClipChain,
    pub target_rect: [f32; 4],
    pub target_layout_transform: [f32; 6],
    pub vector_inputs: Vec<NativeLayerCubicClipInput>,
    pub local_edge_guard_css_px: f64,
    pub curve_subdivision_depth: u8,
    pub input_segment_count: usize,
    pub target_scroll_translation: [f32; 2],
    pub clip_scroll_translations: Vec<[f32; 2]>,
    pub scroll_root_source_id: u64,
    pub viewport_scroll_css_px: [f64; 2],
    pub element_scroll_offsets: Vec<super::NativeLayerScrollOffset>,
    pub samples: Vec<NativeLayerScrolledCubicClipPoint>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NativeLayerScrolledCubicClipPointError {
    #[error(transparent)]
    Admission(#[from] super::LayerNativeHitError),
    #[error(transparent)]
    Cubic(#[from] NativeLayerCubicClipPointError),
    #[error("native cubic owner scroll projection is unavailable")]
    ProjectionUnavailable,
}

struct PreparedCubicInputs {
    chain: NativeLayerClipChain,
    target_rect: [f32; 4],
    target_layout_transform: [f32; 6],
    target_shape: Shape,
    shapes: Vec<Shape>,
    indices: Vec<Option<usize>>,
    vectors: Vec<CurveInput>,
    actual_segment_count: usize,
}
fn shifted(point: [f64; 2], translation: [f32; 2]) -> [f64; 2] {
    [
        point[0] + f64::from(translation[0]),
        point[1] + f64::from(translation[1]),
    ]
}
impl PreparedCubicInputs {
    fn observe(
        &self,
        points: &[[f64; 2]],
        target_translation: [f32; 2],
        clip_translations: &[[f32; 2]],
    ) -> Result<Vec<NativeLayerCubicClipPoint>, NativeLayerCubicClipPointError> {
        if clip_translations.len() != self.shapes.len() {
            return Err(NativeLayerVectorClipPointError::VectorInputUnavailable.into());
        }
        let mut samples = Vec::new();
        for &point in points {
            let target_contains_point = self
                .target_shape
                .contains(shifted(point, target_translation))
                .map_err(NativeLayerVectorClipPointError::from)?;
            let mut first_excluding_clip = None;
            let mut first_near_edge_clip = None;
            for (index, shape) in self.shapes.iter().enumerate() {
                let relation = self.clip_relation(index, shape, point, clip_translations[index])?;
                match relation {
                    NativeLayerCubicPointRelation::Outside => {
                        first_excluding_clip.get_or_insert(index);
                    }
                    NativeLayerCubicPointRelation::NearVectorEdge => {
                        first_near_edge_clip.get_or_insert(index);
                    }
                    NativeLayerCubicPointRelation::Inside => {}
                }
            }
            let clip_relation = if first_excluding_clip.is_some() {
                NativeLayerCubicPointRelation::Outside
            } else if first_near_edge_clip.is_some() {
                NativeLayerCubicPointRelation::NearVectorEdge
            } else {
                NativeLayerCubicPointRelation::Inside
            };
            samples.push(NativeLayerCubicClipPoint {
                point_css_px: point,
                target_contains_point,
                clip_relation,
                first_excluding_clip,
                first_near_edge_clip,
            });
        }
        Ok(samples)
    }
    fn finish(self, samples: Vec<NativeLayerCubicClipPoint>) -> NativeLayerCubicClipPointBatch {
        NativeLayerCubicClipPointBatch {
            chain: self.chain,
            target_rect: self.target_rect,
            target_layout_transform: self.target_layout_transform,
            vector_inputs: self.vectors.into_iter().map(|v| v.input).collect(),
            local_edge_guard_css_px: EDGE_GUARD,
            curve_subdivision_depth: DEPTH,
            input_segment_count: self.actual_segment_count,
            samples,
        }
    }
    fn clip_relation(
        &self,
        index: usize,
        shape: &Shape,
        point: [f64; 2],
        translation: [f32; 2],
    ) -> Result<NativeLayerCubicPointRelation, NativeLayerCubicClipPointError> {
        Ok(
            if !shape
                .contains(shifted(point, translation))
                .map_err(NativeLayerVectorClipPointError::from)?
            {
                NativeLayerCubicPointRelation::Outside
            } else if let Some(vector) = self.indices[index] {
                let p = shape
                    .local_point(shifted(point, translation))
                    .map_err(NativeLayerVectorClipPointError::from)?;
                let o = self.chain.clips[index].owner_border_origin.map(f64::from);
                self.vectors[vector].relation([p[0] - o[0], p[1] - o[1]])
            } else {
                NativeLayerCubicPointRelation::Inside
            },
        )
    }
}

impl LayoutSnapshot {
    /// Observe actual native cubic/linear path fill away from a conservative
    /// edge guard. Cubic winding uses the original controls; subdivision only
    /// builds enclosing uncertainty boxes, never replacement line geometry.
    /// At most 64 total path segments, 16 contours and 256 points are admitted.
    /// Curved edge boxes use depth 4 and a 2px owner-local expansion. Near-edge
    /// samples remain unresolved. Arcs/approximations and unavailable metadata
    /// reject. Host zero-scroll and revision authority remain host assertions.
    pub fn native_cubic_vector_clip_point_observations(
        &self,
        identity: LayerCaptureIdentity,
        target_fragment_id: usize,
        points: &[[f64; 2]],
        root_scroll: [f64; 2],
        nested_scroll: LayerNestedScrollEvidence,
    ) -> Result<NativeLayerCubicClipPointBatch, NativeLayerCubicClipPointError> {
        if root_scroll != [0.0; 2] || nested_scroll != LayerNestedScrollEvidence::AllZero {
            return Err(NativeLayerVectorClipPointError::Point(
                NativeLayerClipPointError::ScrollUnavailable,
            )
            .into());
        }
        if points.len() > 256 {
            return Err(NativeLayerVectorClipPointError::Point(
                NativeLayerClipPointError::PointBudget,
            )
            .into());
        }
        if points.iter().flatten().any(|v| !v.is_finite()) {
            return Err(NativeLayerVectorClipPointError::Point(
                NativeLayerClipPointError::InvalidPoint,
            )
            .into());
        }
        self.native_vector_paint_metadata()?;
        let layers = self.capture_layer_stack(identity, 10_000);
        let prepared = self.prepare_native_cubic_vector_inputs(&layers, target_fragment_id)?;
        let samples = prepared.observe(points, [0.0; 2], &vec![[0.0; 2]; prepared.shapes.len()])?;
        Ok(prepared.finish(samples))
    }

    /// Observe cubic/linear path fill with a complete guarded effective scroll
    /// map. Static preparation is separate; no false zero-scroll assertion is
    /// made. Original controls/contours/matrices and per-owner translations are
    /// retained. The same conservative local edge guard and segment budget apply.
    /// Existing hit and linear queries stay strict. Arcs, general transform
    /// lists/3D, fixed/sticky, frames, coverage and host freshness authority remain
    /// unsupported; source/style/tree checks match the guarded vector profile.
    #[allow(clippy::too_many_arguments)]
    pub fn native_scrolled_cubic_vector_clip_point_observations(
        &self,
        layers: &super::LayerStackSnapshot,
        tree: &turbo_dom::Tree,
        document: u32,
        styles: &crate::cssom_view::scroll::SourceStyles,
        identity: &LayerCaptureIdentity,
        observed_revision: u64,
        scroll: &super::LayerNativeHitScroll,
        target_fragment_id: usize,
        points: &[[f64; 2]],
    ) -> Result<NativeLayerScrolledCubicClipPointBatch, NativeLayerScrolledCubicClipPointError>
    {
        if points.len() > 256 {
            return Err(NativeLayerCubicClipPointError::Vector(
                NativeLayerVectorClipPointError::Point(NativeLayerClipPointError::PointBudget),
            )
            .into());
        }
        if points.iter().flatten().any(|v| !v.is_finite()) {
            return Err(NativeLayerCubicClipPointError::Vector(
                NativeLayerVectorClipPointError::Point(NativeLayerClipPointError::InvalidPoint),
            )
            .into());
        }
        let offsets = self.native_layer_vector_clip_scroll_admission(
            layers,
            tree,
            document,
            styles,
            identity,
            observed_revision,
            scroll,
        )?;
        let prepared = self.prepare_native_cubic_vector_inputs(layers, target_fragment_id)?;
        let owners: BTreeMap<_, _> = layers
            .items
            .iter()
            .map(|item| (item.fragment_id, item))
            .collect();
        let project = |id: Option<u64>| {
            let id = super::SourceId(
                id.ok_or(NativeLayerScrolledCubicClipPointError::ProjectionUnavailable)?,
            );
            let value =
                crate::cssom_view::scroll::scroll_translation(self, styles, id, &offsets)
                    .map_err(|_| NativeLayerScrolledCubicClipPointError::ProjectionUnavailable)?;
            if value.iter().any(|v| !v.is_finite()) {
                return Err(NativeLayerScrolledCubicClipPointError::ProjectionUnavailable);
            }
            Ok(value)
        };
        let target_scroll_translation = project(
            owners
                .get(&target_fragment_id)
                .and_then(|item| item.source_id),
        )?;
        let clip_scroll_translations = prepared
            .chain
            .clips
            .iter()
            .map(|clip| {
                project(
                    owners
                        .get(&clip.owner_fragment_id)
                        .and_then(|item| item.source_id),
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        let samples = prepared
            .observe(points, target_scroll_translation, &clip_scroll_translations)?
            .into_iter()
            .map(|s| NativeLayerScrolledCubicClipPoint {
                point_viewport_css_px: s.point_css_px,
                target_contains_point: s.target_contains_point,
                clip_relation: s.clip_relation,
                first_excluding_clip: s.first_excluding_clip,
                first_near_edge_clip: s.first_near_edge_clip,
            })
            .collect();
        Ok(NativeLayerScrolledCubicClipPointBatch {
            chain: prepared.chain,
            target_rect: prepared.target_rect,
            target_layout_transform: prepared.target_layout_transform,
            vector_inputs: prepared.vectors.into_iter().map(|v| v.input).collect(),
            local_edge_guard_css_px: EDGE_GUARD,
            curve_subdivision_depth: DEPTH,
            input_segment_count: prepared.actual_segment_count,
            target_scroll_translation,
            clip_scroll_translations,
            scroll_root_source_id: scroll.root.0,
            viewport_scroll_css_px: scroll.viewport,
            element_scroll_offsets: scroll
                .element_offsets
                .iter()
                .map(|(id, offset)| super::NativeLayerScrollOffset {
                    source_id: id.0,
                    offset_css_px: *offset,
                })
                .collect(),
            samples,
        })
    }

    fn prepare_native_cubic_vector_inputs(
        &self,
        layers: &super::LayerStackSnapshot,
        target_fragment_id: usize,
    ) -> Result<PreparedCubicInputs, NativeLayerCubicClipPointError> {
        let metadata = self.native_vector_paint_metadata()?;
        let chain = layers
            .native_rect_clip_chain(target_fragment_id)
            .map_err(NativeLayerVectorClipPointError::from)?;
        let owners: BTreeMap<_, _> = layers
            .items
            .iter()
            .map(|item| (item.fragment_id, item))
            .collect();
        let target = owners
            .get(&target_fragment_id)
            .ok_or(NativeLayerVectorClipPointError::VectorInputUnavailable)?;
        let target_shape = Shape::new(
            target.border_or_fragment_rect.map(f64::from),
            [[0.0; 2]; 4],
            target.world_transform,
        )
        .map_err(NativeLayerVectorClipPointError::from)?;
        let CubicShapes {
            shapes,
            indices,
            vectors,
        } = prepare_cubic_shapes(metadata, &chain, &owners)?;
        let actual_segment_count = vectors.iter().map(|v| v.path.segments().count()).sum();
        Ok(PreparedCubicInputs {
            chain,
            target_rect: target.border_or_fragment_rect,
            target_layout_transform: target.world_transform,
            target_shape,
            shapes,
            indices,
            vectors,
            actual_segment_count,
        })
    }
}

fn invalid_contours(polygon: &crate::layout::value::PolygonClip) -> bool {
    polygon.curves.len() != polygon.points.len()
        || polygon.contour_starts.first() != Some(&0)
        || polygon.contour_starts.windows(2).any(|p| p[0] >= p[1])
        || polygon
            .contour_starts
            .last()
            .is_none_or(|&start| start >= polygon.points.len())
}

fn resolve_cubic_polygon(
    spec: &crate::layout::value::PolygonSpec,
    owner: &super::LayerItem,
    segments: &mut usize,
    contours: &mut usize,
) -> Result<crate::layout::value::PolygonClip, NativeLayerCubicClipPointError> {
    *segments = segments.saturating_add(spec.point_count());
    *contours = contours.saturating_add(spec.contour_count());
    if *segments > MAX_SEGMENTS || *contours > MAX_CONTOURS {
        return Err(NativeLayerCubicClipPointError::SegmentBudget);
    }
    let polygon = spec
        .resolve(
            owner.border_or_fragment_rect[2],
            owner.border_or_fragment_rect[3],
            1.0,
        )
        .ok_or(NativeLayerVectorClipPointError::VectorInputUnavailable)?;
    if polygon.approximate_arc {
        return Err(NativeLayerVectorClipPointError::CurvedVectorUnsupported.into());
    }
    if invalid_contours(&polygon) {
        return Err(NativeLayerVectorClipPointError::VectorInputUnavailable.into());
    }
    Ok(polygon)
}

struct CubicShapes {
    shapes: Vec<Shape>,
    indices: Vec<Option<usize>>,
    vectors: Vec<CurveInput>,
}
fn prepare_cubic_shapes(
    metadata: &super::SnapshotPaintMetadata,
    chain: &super::NativeLayerClipChain,
    owners: &BTreeMap<usize, &super::LayerItem>,
) -> Result<CubicShapes, NativeLayerCubicClipPointError> {
    let mut shapes = Vec::new();
    let mut indices = Vec::new();
    let mut vectors = Vec::new();
    let mut segments = 0_usize;
    let mut contours = 0_usize;
    let mut has_cubic = false;
    for (index, entry) in chain.clips.iter().enumerate() {
        let owner = owners
            .get(&entry.owner_fragment_id)
            .ok_or(NativeLayerVectorClipPointError::VectorInputUnavailable)?;
        let [x, y, w, h] = entry.clip.rect.map(f64::from);
        shapes.push(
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
            .map_err(NativeLayerVectorClipPointError::from)?,
        );
        let spec = if entry.kind == NativeLayerClipKind::SelfClip {
            metadata
                .polygon_styles()
                .get(&crate::NodeId(owner.layout_node_id))
        } else {
            None
        };
        if let Some(spec) = spec {
            let polygon = resolve_cubic_polygon(spec, owner, &mut segments, &mut contours)?;
            has_cubic |= polygon.curves.iter().any(Option::is_some);
            indices.push(Some(vectors.len()));
            vectors.push(CurveInput::new(NativeLayerCubicClipInput {
                clip_index: index,
                owner_fragment_id: entry.owner_fragment_id,
                owner_source_id: owner
                    .source_id
                    .ok_or(NativeLayerVectorClipPointError::VectorInputUnavailable)?,
                points: polygon.points,
                cubic_controls: polygon.curves,
                contour_starts: polygon.contour_starts,
                even_odd: polygon.even_odd,
            }));
        } else {
            indices.push(None);
        }
    }
    if !has_cubic {
        return Err(NativeLayerCubicClipPointError::NoCubicInputs);
    }
    Ok(CubicShapes {
        shapes,
        indices,
        vectors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{layout_snapshot::GeometryKind, live::testing};
    use std::fmt::Write;
    fn identity() -> LayerCaptureIdentity {
        LayerCaptureIdentity {
            snapshot_id: 1,
            frame_id: 2,
            document_id: u64::from(testing::DOCUMENT),
            revision: 4,
        }
    }
    #[test]
    fn prepared_owner_projection_requires_one_translation_per_shape() {
        let (_, snapshot, target) = capture(
            r#"<!doctype html><body style='margin:0'><div id=t style="width:100px;height:100px;clip-path:path('M0 0 L100 0 L100 100 C0 100 0 0 0 0 Z')"></div></body>"#,
            true,
        );
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let prepared = snapshot
            .prepare_native_cubic_vector_inputs(&layers, target)
            .unwrap();
        let translations = vec![[0.0; 2]; prepared.shapes.len()];
        assert!(prepared
            .observe(&[[50.0, 50.0]], [0.0; 2], &translations)
            .is_ok());
        let too_many = vec![[0.0; 2]; prepared.shapes.len() + 1];
        assert_eq!(
            prepared.observe(&[[50.0, 50.0]], [0.0; 2], &too_many),
            Err(NativeLayerVectorClipPointError::VectorInputUnavailable.into())
        );
        assert!(!translations.is_empty());
        assert_eq!(
            prepared.observe(&[[50.0, 50.0]], [0.0; 2], &translations[1..]),
            Err(NativeLayerVectorClipPointError::VectorInputUnavailable.into())
        );
    }

    fn oracle() -> serde_json::Value {
        serde_json::from_str(include_str!(
            "../../tests/fixtures/layer-cubic-vector-clips-chrome158.json"
        ))
        .unwrap()
    }
    fn capture(html: &str, paint: bool) -> (turbo_dom::Tree, LayoutSnapshot, usize) {
        let (tree, snapshot, _) = if paint {
            testing::painted_clip_layout_in_viewport(html, (300.0, 300.0))
        } else {
            testing::certified_clip_layout_in_viewport(html, (300.0, 300.0))
        };
        let id = testing::id(&tree, "#t");
        let target = snapshot
            .fragments()
            .iter()
            .find(|f| f.source_id == Some(id) && f.kind == GeometryKind::BorderBox)
            .unwrap()
            .index;
        (tree, snapshot, target)
    }
    #[test]
    fn coverage_cubic_repeated_vertex_and_nonfinite_queries_use_real_capture() {
        let html = "<!doctype html><body style='margin:0'><div id=t style=\"width:100px;height:100px;clip-path:path('M0 0 L0 0 L100 0 L100 100 L0 100 C0 75 0 25 0 0 Z')\"></div></body>";
        let (_, snapshot, target) = capture(html, true);
        let result = snapshot
            .native_cubic_vector_clip_point_observations(
                identity(),
                target,
                &[[50.0, 50.0], [0.0, 0.0]],
                [0.0; 2],
                LayerNestedScrollEvidence::AllZero,
            )
            .unwrap();
        assert_eq!(
            result.samples[0].clip_relation,
            NativeLayerCubicPointRelation::Inside
        );
        assert_eq!(
            result.samples[1].clip_relation,
            NativeLayerCubicPointRelation::NearVectorEdge
        );
        assert!(result
            .vector_inputs
            .iter()
            .any(|input| input.points.windows(2).any(|pair| pair[0] == pair[1])));
        for point in [
            [f64::NAN, 0.0],
            [0.0, f64::INFINITY],
            [f64::NEG_INFINITY, 0.0],
        ] {
            assert_eq!(
                snapshot
                    .native_cubic_vector_clip_point_observations(
                        identity(),
                        target,
                        &[point],
                        [0.0; 2],
                        LayerNestedScrollEvidence::AllZero,
                    )
                    .unwrap_err(),
                NativeLayerCubicClipPointError::Vector(NativeLayerVectorClipPointError::Point(
                    NativeLayerClipPointError::InvalidPoint
                ))
            );
        }
    }

    #[test]
    fn actual_cubic_controls_and_near_edge_uncertainty_are_retained() {
        let control = oracle();
        let html = control["results"][0]["html"].as_str().unwrap();
        let (tree, snapshot, target) = capture(html, true);
        let result = snapshot
            .native_cubic_vector_clip_point_observations(
                identity(),
                target,
                &[[75.0, 90.0], [76.0, 90.0], [80.0, 90.0]],
                [0.0; 2],
                LayerNestedScrollEvidence::AllZero,
            )
            .unwrap();
        assert_eq!(
            result.vector_inputs[0].owner_source_id,
            testing::id(&tree, "#parent").0
        );
        assert!(result.vector_inputs[0]
            .cubic_controls
            .iter()
            .any(Option::is_some));
        assert_eq!(
            result.samples[0].clip_relation,
            NativeLayerCubicPointRelation::NearVectorEdge
        );
        assert_eq!(
            result.samples[1].clip_relation,
            NativeLayerCubicPointRelation::NearVectorEdge
        );
        assert_eq!(
            result.samples[2].clip_relation,
            NativeLayerCubicPointRelation::Inside
        );
        assert_eq!(result.local_edge_guard_css_px, 2.0);
        assert_eq!(result.curve_subdivision_depth, 4);
        assert!(result.input_segment_count <= 64);
        assert!(matches!(
            snapshot.native_linear_vector_clip_point_observations(
                identity(),
                target,
                &[],
                [0.0; 2],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerVectorClipPointError::CurvedVectorUnsupported)
        ));
        assert!(
            !result.chain.pixel_visibility_established
                && !result.chain.css_clip_paths_complete
                && !result.chain.frame_clips_included
        );
        drop(snapshot);
        drop(tree);
        #[cfg(feature = "serde")]
        {
            let json = serde_json::to_value(&result).unwrap();
            assert_eq!(json["samples"][0]["clip_relation"], "near_vector_edge");
        }
    }
    #[test]
    fn missing_metadata_arcs_and_nonzero_scroll_remain_unavailable() {
        let control = oracle();
        let case = &control["results"][0];
        let html = case["html"].as_str().unwrap();
        let (_, ordinary, target) = capture(html, false);
        assert!(matches!(
            ordinary.native_cubic_vector_clip_point_observations(
                identity(),
                target,
                &[],
                [0.0; 2],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerCubicClipPointError::Vector(
                NativeLayerVectorClipPointError::PaintMetadataUnavailable
            ))
        ));
        let arc = html.replace(
            case["clip"].as_str().unwrap(),
            "path('M0 0 A50 50 0 0 1 100 100 Z')",
        );
        let (_, arc, target) = capture(&arc, true);
        assert!(matches!(
            arc.native_cubic_vector_clip_point_observations(
                identity(),
                target,
                &[],
                [0.0; 2],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerCubicClipPointError::Vector(
                NativeLayerVectorClipPointError::UnsupportedPaintMetadata
            ))
        ));
        let linear = html.replace(
            case["clip"].as_str().unwrap(),
            "polygon(0 0,100% 0,100% 100%,0 100%)",
        );
        let (_, linear, target) = capture(&linear, true);
        assert!(matches!(
            linear.native_cubic_vector_clip_point_observations(
                identity(),
                target,
                &[],
                [0.0; 2],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerCubicClipPointError::NoCubicInputs)
        ));
        let (_, snapshot, target) = capture(html, true);
        assert!(matches!(
            snapshot.native_cubic_vector_clip_point_observations(
                identity(),
                target,
                &[],
                [1.0, 0.0],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerCubicClipPointError::Vector(
                NativeLayerVectorClipPointError::Point(
                    NativeLayerClipPointError::ScrollUnavailable
                )
            ))
        ));
    }
    #[test]
    fn cubic_work_and_sample_limits_fail_before_observation() {
        let mut path = String::from("M0 0");
        for i in 1..=65 {
            write!(path, " L{i} 0").unwrap();
        }
        path.push_str(" C100 0 100 100 0 100 Z");
        let html=format!("<!doctype html><body style='margin:0'><div id=parent style=\"position:relative;width:100px;height:100px;clip-path:path('{path}')\"><div id=t style='position:absolute;width:100px;height:100px'></div></div></body>");
        let (_, snapshot, target) = capture(&html, true);
        assert!(matches!(
            snapshot.native_cubic_vector_clip_point_observations(
                identity(),
                target,
                &[],
                [0.0; 2],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerCubicClipPointError::SegmentBudget)
        ));
        let control = oracle();
        let (_, snapshot, target) = capture(control["results"][0]["html"].as_str().unwrap(), true);
        assert!(matches!(
            snapshot.native_cubic_vector_clip_point_observations(
                identity(),
                target,
                &[[0.0; 2]; 257],
                [0.0; 2],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerCubicClipPointError::Vector(
                NativeLayerVectorClipPointError::Point(NativeLayerClipPointError::PointBudget)
            ))
        ));
    }
    #[test]
    fn cubic_samples_and_bounds_match_fresh_pinned_chrome() {
        use sha2::{Digest, Sha256};
        let control = oracle();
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
                    "../../../../scripts/layer-cubic-vector-clips-chrome-control.mjs"
                ))
            )
        );
        assert_eq!(control["viewport"], serde_json::json!([300, 300]));
        assert_eq!(control["deviceScaleFactor"], 1);
        assert_eq!(control["results"].as_array().unwrap().len(), 3);
        let mut count = 0;
        let mut positive = 0;
        let mut negative = 0;
        for case in control["results"].as_array().unwrap() {
            assert_eq!(case["result"]["rootScroll"], serde_json::json!([0, 0]));
            assert!(case["result"]["elementOffsets"]
                .as_array()
                .unwrap()
                .iter()
                .all(|v| *v == serde_json::json!([0, 0])));
            let (_, snapshot, target) = capture(case["html"].as_str().unwrap(), true);
            let samples = case["result"]["samples"].as_array().unwrap();
            let points = samples
                .iter()
                .map(|s| {
                    [
                        s["point"][0].as_f64().unwrap(),
                        s["point"][1].as_f64().unwrap(),
                    ]
                })
                .collect::<Vec<_>>();
            let result = snapshot
                .native_cubic_vector_clip_point_observations(
                    identity(),
                    target,
                    &points,
                    [0.0; 2],
                    LayerNestedScrollEvidence::AllZero,
                )
                .unwrap();
            let [x, y, w, h] = result.target_rect.map(f64::from);
            let [a, b, c, d, e, f] = result.target_layout_transform.map(f64::from);
            let mut min = [f64::INFINITY; 2];
            let mut max = [f64::NEG_INFINITY; 2];
            for [x, y] in [[x, y], [x + w, y], [x + w, y + h], [x, y + h]] {
                let p = [a * x + c * y + e, b * x + d * y + f];
                for axis in 0..2 {
                    min[axis] = min[axis].min(p[axis]);
                    max[axis] = max[axis].max(p[axis]);
                }
            }
            let rect = [min[0], min[1], max[0] - min[0], max[1] - min[1]];
            for (native, chrome) in rect
                .into_iter()
                .zip(case["result"]["targetRect"].as_array().unwrap())
            {
                assert!(
                    (native - chrome.as_f64().unwrap()).abs() <= 1.0 / 64.0,
                    "{}: {rect:?}",
                    case["name"]
                );
            }
            assert_eq!(result.samples.len(), samples.len());
            for (native, chrome) in result.samples.iter().zip(samples) {
                assert_ne!(
                    native.clip_relation,
                    NativeLayerCubicPointRelation::NearVectorEdge,
                    "{}: {native:?}",
                    case["name"]
                );
                let hit = chrome["hits"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|name| name.as_str() == Some("t"));
                assert_eq!(
                    native.target_contains_point
                        && native.clip_relation == NativeLayerCubicPointRelation::Inside,
                    hit,
                    "{}: {native:?} Chrome {chrome}",
                    case["name"]
                );
                if hit {
                    positive += 1;
                } else {
                    negative += 1;
                }
                count += 1;
            }
        }
        assert_eq!(count, 19);
        assert!(positive >= 15 && negative >= 4);
    }
}

#[cfg(test)]
#[path = "layer_clip_cubic_scroll_tests.rs"]
mod scroll_tests;
