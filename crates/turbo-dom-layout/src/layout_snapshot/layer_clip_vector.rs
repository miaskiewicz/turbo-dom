//! Same-snapshot point evidence for native closed linear vector clips.
use super::{
    layer_clip_points::Shape, LayerCaptureIdentity, LayerNestedScrollEvidence, LayoutSnapshot,
    NativeLayerClipChain, NativeLayerClipChainError, NativeLayerClipKind,
    NativeLayerClipPointError,
};
use std::collections::BTreeMap;

const MAX_VECTOR_POINTS: usize = 4096;
const MAX_CONTOURS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum NativeLayerVectorPointRelation {
    Inside,
    Outside,
    /// A point lies on a linear input edge. This does not certify fill at the
    /// edge, a final filled-region boundary or a raster/hit-test convention.
    OnVectorEdge,
}

/// Private native paint metadata resolved against its proven owner reference box.
/// Points are CSS pixels relative to the owner's untransformed border origin.
/// Contours are implicitly closed; fill uses evenodd or nonzero winding.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerLinearClipInput {
    pub clip_index: usize,
    pub owner_fragment_id: usize,
    pub owner_source_id: u64,
    pub points: Vec<[f32; 2]>,
    pub contour_starts: Vec<usize>,
    pub even_odd: bool,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerVectorClipPoint {
    pub point_css_px: [f64; 2],
    pub target_contains_point: bool,
    pub clip_relation: NativeLayerVectorPointRelation,
    pub first_excluding_clip: Option<usize>,
    pub first_vector_edge_clip: Option<usize>,
}

/// Owned native inputs and point classifications, not painted coverage,
/// visibility, native hits, occlusion or complete browser CSS/frame clipping.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerVectorClipPointBatch {
    pub chain: NativeLayerClipChain,
    pub target_rect: [f32; 4],
    pub target_layout_transform: [f32; 6],
    pub linear_inputs: Vec<NativeLayerLinearClipInput>,
    pub samples: Vec<NativeLayerVectorClipPoint>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NativeLayerVectorClipPointError {
    #[error("native capture is unavailable or over budget")]
    CaptureUnavailable,
    #[error("same-snapshot native paint metadata is unavailable")]
    PaintMetadataUnavailable,
    #[error("native paint metadata contains unsupported or incomplete effects")]
    UnsupportedPaintMetadata,
    #[error("no proven linear vector clip applies to this target")]
    NoVectorInputs,
    #[error("native vector reference box or contours are unavailable")]
    VectorInputUnavailable,
    #[error("curved or approximate native vector input is unsupported")]
    CurvedVectorUnsupported,
    #[error("native vector inputs exceed 4096 vertices or 256 contours")]
    VectorBudget,
    #[error(transparent)]
    ClipChain(#[from] NativeLayerClipChainError),
    #[error(transparent)]
    Point(#[from] NativeLayerClipPointError),
}

fn linear_relation(
    input: &NativeLayerLinearClipInput,
    point: [f64; 2],
) -> NativeLayerVectorPointRelation {
    let mut winding = 0_i32;
    for (contour, &start) in input.contour_starts.iter().enumerate() {
        let end = input
            .contour_starts
            .get(contour + 1)
            .copied()
            .unwrap_or(input.points.len());
        for i in start..end {
            let a = input.points[i].map(f64::from);
            let b = input.points[if i + 1 == end { start } else { i + 1 }].map(f64::from);
            let cross = (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0]);
            if on_linear_edge(cross, point, a, b) {
                return NativeLayerVectorPointRelation::OnVectorEdge;
            }
            winding += winding_step(a, b, point, cross);
        }
    }
    if if input.even_odd {
        winding % 2 != 0
    } else {
        winding != 0
    } {
        NativeLayerVectorPointRelation::Inside
    } else {
        NativeLayerVectorPointRelation::Outside
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerScrolledVectorClipPoint {
    pub point_viewport_css_px: [f64; 2],
    pub target_contains_point: bool,
    pub clip_relation: NativeLayerVectorPointRelation,
    pub first_excluding_clip: Option<usize>,
    pub first_vector_edge_clip: Option<usize>,
}

/// Original unscrolled contours and separate native owner translations.
/// Offset freshness/clamping remain host assertions, not a live-host certificate.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NativeLayerScrolledVectorClipPointBatch {
    pub chain: NativeLayerClipChain,
    pub target_rect: [f32; 4],
    pub target_layout_transform: [f32; 6],
    pub linear_inputs: Vec<NativeLayerLinearClipInput>,
    pub target_scroll_translation: [f32; 2],
    pub clip_scroll_translations: Vec<[f32; 2]>,
    pub scroll_root_source_id: u64,
    pub viewport_scroll_css_px: [f64; 2],
    pub element_scroll_offsets: Vec<super::NativeLayerScrollOffset>,
    pub samples: Vec<NativeLayerScrolledVectorClipPoint>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NativeLayerScrolledVectorClipPointError {
    #[error(transparent)]
    Admission(#[from] super::LayerNativeHitError),
    #[error(transparent)]
    Vector(#[from] NativeLayerVectorClipPointError),
    #[error("native vector owner scroll projection is unavailable")]
    ProjectionUnavailable,
}

struct PreparedVectorInputs {
    batch: NativeLayerVectorClipPointBatch,
    target_shape: Shape,
    shapes: Vec<Shape>,
    indices: Vec<Option<usize>>,
}

fn shifted(point: [f64; 2], translation: [f32; 2]) -> [f64; 2] {
    [
        point[0] + f64::from(translation[0]),
        point[1] + f64::from(translation[1]),
    ]
}

impl PreparedVectorInputs {
    fn observe(
        &self,
        points: &[[f64; 2]],
        target_translation: [f32; 2],
        clip_translations: &[[f32; 2]],
    ) -> Result<Vec<NativeLayerVectorClipPoint>, NativeLayerVectorClipPointError> {
        if clip_translations.len() != self.shapes.len() {
            return Err(NativeLayerVectorClipPointError::VectorInputUnavailable);
        }
        let mut samples = Vec::with_capacity(points.len());
        for &point in points {
            let target_contains_point = self
                .target_shape
                .contains(shifted(point, target_translation))?;
            let mut first_excluding_clip = None;
            let mut first_vector_edge_clip = None;
            for (index, shape) in self.shapes.iter().enumerate() {
                let relation = self.clip_relation(index, shape, point, clip_translations[index])?;
                match relation {
                    NativeLayerVectorPointRelation::Outside => {
                        first_excluding_clip.get_or_insert(index);
                    }
                    NativeLayerVectorPointRelation::OnVectorEdge => {
                        first_vector_edge_clip.get_or_insert(index);
                    }
                    NativeLayerVectorPointRelation::Inside => {}
                }
            }
            let clip_relation = if first_excluding_clip.is_some() {
                NativeLayerVectorPointRelation::Outside
            } else if first_vector_edge_clip.is_some() {
                NativeLayerVectorPointRelation::OnVectorEdge
            } else {
                NativeLayerVectorPointRelation::Inside
            };
            samples.push(NativeLayerVectorClipPoint {
                point_css_px: point,
                target_contains_point,
                clip_relation,
                first_excluding_clip,
                first_vector_edge_clip,
            });
        }
        Ok(samples)
    }
    fn clip_relation(
        &self,
        index: usize,
        shape: &Shape,
        point: [f64; 2],
        translation: [f32; 2],
    ) -> Result<NativeLayerVectorPointRelation, NativeLayerVectorClipPointError> {
        Ok(if !shape.contains(shifted(point, translation))? {
            NativeLayerVectorPointRelation::Outside
        } else if let Some(vector) = self.indices[index] {
            let p = shape.local_point(shifted(point, translation))?;
            let origin = self.batch.chain.clips[index]
                .owner_border_origin
                .map(f64::from);
            linear_relation(
                &self.batch.linear_inputs[vector],
                [p[0] - origin[0], p[1] - origin[1]],
            )
        } else {
            NativeLayerVectorPointRelation::Inside
        })
    }
}

impl LayoutSnapshot {
    /// Classify at most 256 zero-scroll document points using actual captured
    /// rounded rectangles and closed linear polygon/path paint sidecars. This
    /// requires the opt-in same-snapshot native paint capture and its unique
    /// source/reference-box proof. No guest CSS or callbacks are consulted.
    /// Resolved input totals are bounded to 4096 vertices and 256 contours.
    /// Curves, arc approximations and incomplete/unsupported metadata reject.
    /// A vector-edge sample remains explicitly unresolved, not counted inside.
    /// Host labels and zero-scroll assertions do not prove live freshness.
    pub fn native_linear_vector_clip_point_observations(
        &self,
        identity: LayerCaptureIdentity,
        target_fragment_id: usize,
        points: &[[f64; 2]],
        root_scroll: [f64; 2],
        nested_scroll: LayerNestedScrollEvidence,
    ) -> Result<NativeLayerVectorClipPointBatch, NativeLayerVectorClipPointError> {
        if root_scroll != [0.0, 0.0] || nested_scroll != LayerNestedScrollEvidence::AllZero {
            return Err(NativeLayerClipPointError::ScrollUnavailable.into());
        }
        if points.len() > 256 {
            return Err(NativeLayerClipPointError::PointBudget.into());
        }
        if points.iter().flatten().any(|v| !v.is_finite()) {
            return Err(NativeLayerClipPointError::InvalidPoint.into());
        }
        self.validate_vector_capture()?;
        let layers = self.capture_layer_stack(identity, 10_000);
        let mut prepared = self.prepare_native_linear_vector_inputs(&layers, target_fragment_id)?;
        prepared.batch.samples =
            prepared.observe(points, [0.0; 2], &vec![[0.0; 2]; prepared.shapes.len()])?;
        Ok(prepared.batch)
    }

    /// Classify viewport points using private same-snapshot linear vector inputs
    /// and a complete guarded host-effective scroll map. Original contours and
    /// matrices are retained; each point is translated for its actual owner.
    /// A separate admission profile allows native polygon/path sidecars and
    /// bounded canonical 2D matrices only for this geometric query. Existing
    /// hit and clip-query guards stay unchanged. No zero-scroll API is invoked.
    /// Curves, arbitrary transform lists/3D, fixed/sticky, frames, coverage and
    /// independently proved scroll freshness/clamping remain unsupported.
    #[allow(clippy::too_many_arguments)]
    pub fn native_scrolled_linear_vector_clip_point_observations(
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
    ) -> Result<NativeLayerScrolledVectorClipPointBatch, NativeLayerScrolledVectorClipPointError>
    {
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
        let offsets = self.native_layer_vector_clip_scroll_admission(
            layers,
            tree,
            document,
            styles,
            identity,
            observed_revision,
            scroll,
        )?;
        let prepared = self.prepare_native_linear_vector_inputs(layers, target_fragment_id)?;
        let owners: BTreeMap<_, _> = layers
            .items
            .iter()
            .map(|item| (item.fragment_id, item))
            .collect();
        let project = |id: Option<u64>| {
            let id = super::SourceId(
                id.ok_or(NativeLayerScrolledVectorClipPointError::ProjectionUnavailable)?,
            );
            crate::cssom_view::scroll::scroll_translation(self, styles, id, &offsets)
                .map_err(|_| NativeLayerScrolledVectorClipPointError::ProjectionUnavailable)
        };
        let target_scroll_translation = project(
            owners
                .get(&target_fragment_id)
                .and_then(|item| item.source_id),
        )?;
        let clip_scroll_translations = prepared
            .batch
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
            .map(|s| NativeLayerScrolledVectorClipPoint {
                point_viewport_css_px: s.point_css_px,
                target_contains_point: s.target_contains_point,
                clip_relation: s.clip_relation,
                first_excluding_clip: s.first_excluding_clip,
                first_vector_edge_clip: s.first_vector_edge_clip,
            })
            .collect();
        Ok(NativeLayerScrolledVectorClipPointBatch {
            chain: prepared.batch.chain,
            target_rect: prepared.batch.target_rect,
            target_layout_transform: prepared.batch.target_layout_transform,
            linear_inputs: prepared.batch.linear_inputs,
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

    fn validate_vector_capture(&self) -> Result<(), NativeLayerVectorClipPointError> {
        if self.fragments().len() > 10_000 || self.sources().len() > 4096 {
            return Err(NativeLayerVectorClipPointError::CaptureUnavailable);
        }
        if self.paint_metadata().is_none() {
            return Err(NativeLayerVectorClipPointError::PaintMetadataUnavailable);
        }
        Ok(())
    }
    pub(super) fn native_vector_paint_metadata(
        &self,
    ) -> Result<&super::SnapshotPaintMetadata, NativeLayerVectorClipPointError> {
        if self.fragments().len() > 10_000 || self.sources().len() > 4096 {
            return Err(NativeLayerVectorClipPointError::CaptureUnavailable);
        }
        let metadata = self
            .paint_metadata()
            .ok_or(NativeLayerVectorClipPointError::PaintMetadataUnavailable)?;
        let effects = metadata.unsupported_effects();
        if effects.len() > 4096
            || effects
                .iter()
                .try_fold(0_usize, |sum, e| sum.checked_add(e.value.len()))
                .is_none_or(|bytes| bytes > 65_536)
        {
            return Err(NativeLayerVectorClipPointError::CaptureUnavailable);
        }
        if !metadata.supports_vector_clip_paint()
            || metadata.unsupported_effects().iter().any(|effect| {
                let value = effect.value.trim_matches([' ', '\t', '\n', '\r', '\u{c}']);
                effect.property != "clip-path"
                    || !(value.starts_with("polygon(") || value.starts_with("path("))
            })
        {
            return Err(NativeLayerVectorClipPointError::UnsupportedPaintMetadata);
        }
        Ok(metadata)
    }

    fn prepare_native_linear_vector_inputs(
        &self,
        layers: &super::LayerStackSnapshot,
        target_fragment_id: usize,
    ) -> Result<PreparedVectorInputs, NativeLayerVectorClipPointError> {
        let metadata = self.native_vector_paint_metadata()?;
        let chain = layers.native_rect_clip_chain(target_fragment_id)?;
        let owners: BTreeMap<_, _> = layers
            .items
            .iter()
            .map(|item| (item.fragment_id, item))
            .collect();
        let target = owners
            .get(&target_fragment_id)
            .ok_or(NativeLayerClipChainError::TargetUnavailable)?;
        let target_shape = Shape::new(
            target.border_or_fragment_rect.map(f64::from),
            [[0.0; 2]; 4],
            target.world_transform,
        )?;
        let VectorShapes {
            shapes,
            indices,
            linear_inputs,
        } = prepare_vector_shapes(metadata, &chain, &owners)?;
        Ok(PreparedVectorInputs {
            batch: NativeLayerVectorClipPointBatch {
                chain,
                target_rect: target.border_or_fragment_rect,
                target_layout_transform: target.world_transform,
                linear_inputs,
                samples: Vec::new(),
            },
            target_shape,
            shapes,
            indices,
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

fn resolve_vector_polygon(
    spec: &crate::layout::value::PolygonSpec,
    owner: &super::LayerItem,
    vertices: &mut usize,
    contours: &mut usize,
) -> Result<crate::layout::value::PolygonClip, NativeLayerVectorClipPointError> {
    *vertices = vertices.saturating_add(spec.point_count());
    *contours = contours.saturating_add(spec.contour_count());
    if *vertices > MAX_VECTOR_POINTS || *contours > MAX_CONTOURS {
        return Err(NativeLayerVectorClipPointError::VectorBudget);
    }
    let polygon = spec
        .resolve(
            owner.border_or_fragment_rect[2],
            owner.border_or_fragment_rect[3],
            1.0,
        )
        .ok_or(NativeLayerVectorClipPointError::VectorInputUnavailable)?;
    if polygon.approximate_arc || polygon.curves.iter().any(Option::is_some) {
        return Err(NativeLayerVectorClipPointError::CurvedVectorUnsupported);
    }
    if invalid_contours(&polygon) {
        return Err(NativeLayerVectorClipPointError::VectorInputUnavailable);
    }
    Ok(polygon)
}

struct VectorShapes {
    shapes: Vec<Shape>,
    indices: Vec<Option<usize>>,
    linear_inputs: Vec<NativeLayerLinearClipInput>,
}
fn prepare_vector_shapes(
    metadata: &super::SnapshotPaintMetadata,
    chain: &super::NativeLayerClipChain,
    owners: &BTreeMap<usize, &super::LayerItem>,
) -> Result<VectorShapes, NativeLayerVectorClipPointError> {
    let mut shapes = Vec::with_capacity(chain.clips.len());
    let mut indices = Vec::with_capacity(chain.clips.len());
    let mut linear_inputs = Vec::new();
    let mut vertices = 0_usize;
    let mut contours = 0_usize;
    for (index, entry) in chain.clips.iter().enumerate() {
        let owner = owners
            .get(&entry.owner_fragment_id)
            .ok_or(NativeLayerVectorClipPointError::VectorInputUnavailable)?;
        let [x, y, w, h] = entry.clip.rect.map(f64::from);
        shapes.push(Shape::new(
            [
                x + f64::from(entry.owner_border_origin[0]),
                y + f64::from(entry.owner_border_origin[1]),
                w,
                h,
            ],
            entry.clip.radii.map(|r| r.map(f64::from)),
            entry.owner_layout_transform,
        )?);
        let spec = if entry.kind == NativeLayerClipKind::SelfClip {
            metadata
                .polygon_styles()
                .get(&crate::NodeId(owner.layout_node_id))
        } else {
            None
        };
        if let Some(spec) = spec {
            let polygon = resolve_vector_polygon(spec, owner, &mut vertices, &mut contours)?;
            indices.push(Some(linear_inputs.len()));
            linear_inputs.push(NativeLayerLinearClipInput {
                clip_index: index,
                owner_fragment_id: entry.owner_fragment_id,
                owner_source_id: owner
                    .source_id
                    .ok_or(NativeLayerVectorClipPointError::VectorInputUnavailable)?,
                points: polygon.points,
                contour_starts: polygon.contour_starts,
                even_odd: polygon.even_odd,
            });
        } else {
            indices.push(None);
        }
    }
    if linear_inputs.is_empty() {
        return Err(NativeLayerVectorClipPointError::NoVectorInputs);
    }
    Ok(VectorShapes {
        shapes,
        indices,
        linear_inputs,
    })
}

fn on_linear_edge(cross: f64, point: [f64; 2], a: [f64; 2], b: [f64; 2]) -> bool {
    cross == 0.0
        && point[0] >= a[0].min(b[0])
        && point[0] <= a[0].max(b[0])
        && point[1] >= a[1].min(b[1])
        && point[1] <= a[1].max(b[1])
}

fn winding_step(a: [f64; 2], b: [f64; 2], point: [f64; 2], cross: f64) -> i32 {
    let mut winding = 0;
    if a[1] <= point[1] {
        if b[1] > point[1] && cross > 0.0 {
            winding += 1;
        }
    } else if b[1] <= point[1] && cross < 0.0 {
        winding -= 1;
    }
    winding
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
            r"<!doctype html><body style='margin:0'><div id=t style='width:100px;height:100px;clip-path:polygon(0 0,100% 0,100% 100%,0 100%)'></div></body>",
            true,
        );
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let prepared = snapshot
            .prepare_native_linear_vector_inputs(&layers, target)
            .unwrap();
        let translations = vec![[0.0; 2]; prepared.shapes.len()];
        assert!(prepared
            .observe(&[[50.0, 50.0]], [0.0; 2], &translations)
            .is_ok());
        let too_many = vec![[0.0; 2]; prepared.shapes.len() + 1];
        assert_eq!(
            prepared.observe(&[[50.0, 50.0]], [0.0; 2], &too_many),
            Err(NativeLayerVectorClipPointError::VectorInputUnavailable)
        );
        assert!(!translations.is_empty());
        assert_eq!(
            prepared.observe(&[[50.0, 50.0]], [0.0; 2], &translations[1..]),
            Err(NativeLayerVectorClipPointError::VectorInputUnavailable)
        );
    }

    fn oracle() -> serde_json::Value {
        serde_json::from_str(include_str!(
            "../../tests/fixtures/layer-linear-vector-clips-chrome158.json"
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
    fn coverage_vector_nonfinite_queries_and_no_vector_inputs_stay_unavailable() {
        let html = "<!doctype html><body style='margin:0'><div id=t style='width:100px;height:100px;clip-path:polygon(0 0,100% 0,100% 100%,0 100%)'></div></body>";
        let (_, snapshot, target) = capture(html, true);
        let result = snapshot
            .native_linear_vector_clip_point_observations(
                identity(),
                target,
                &[[50.0, 50.0]],
                [0.0; 2],
                LayerNestedScrollEvidence::AllZero,
            )
            .unwrap();
        assert!(result.samples[0].target_contains_point);
        assert_eq!(
            result.samples[0].clip_relation,
            NativeLayerVectorPointRelation::Inside
        );
        for point in [
            [f64::NAN, 0.0],
            [0.0, f64::INFINITY],
            [f64::NEG_INFINITY, 0.0],
        ] {
            assert_eq!(
                snapshot
                    .native_linear_vector_clip_point_observations(
                        identity(),
                        target,
                        &[point],
                        [0.0; 2],
                        LayerNestedScrollEvidence::AllZero,
                    )
                    .unwrap_err(),
                NativeLayerVectorClipPointError::Point(NativeLayerClipPointError::InvalidPoint)
            );
        }
        let plain = html.replace(
            "clip-path:polygon(0 0,100% 0,100% 100%,0 100%)",
            "clip-path:none",
        );
        let (_, plain, target) = capture(&plain, true);
        assert_eq!(
            plain
                .native_linear_vector_clip_point_observations(
                    identity(),
                    target,
                    &[],
                    [0.0; 2],
                    LayerNestedScrollEvidence::AllZero,
                )
                .unwrap_err(),
            NativeLayerVectorClipPointError::NoVectorInputs
        );
    }

    #[test]
    fn coverage_vector_capture_inventory_caps_use_real_large_trees() {
        for count in [64, 4096, 10_001] {
            let html = format!("<!doctype html><body style='margin:0'>{}<div id=t style='width:100px;height:100px;clip-path:polygon(0 0,100% 0,100% 100%,0 100%)'></div></body>", "<div style='height:1px'></div>".repeat(count));
            let (_, snapshot, target) = capture(&html, true);
            let result = snapshot.native_linear_vector_clip_point_observations(
                identity(),
                target,
                &[],
                [0.0; 2],
                LayerNestedScrollEvidence::AllZero,
            );
            if count == 64 {
                assert_eq!(result.unwrap().linear_inputs.len(), 1);
            } else {
                assert!(snapshot.sources().len() > 4096);
                if count > 10_000 {
                    assert!(snapshot.fragments().len() > 10_000);
                }
                assert_eq!(
                    result.unwrap_err(),
                    NativeLayerVectorClipPointError::CaptureUnavailable
                );
                assert_eq!(
                    snapshot
                        .native_cubic_vector_clip_point_observations(
                            identity(),
                            target,
                            &[],
                            [0.0; 2],
                            LayerNestedScrollEvidence::AllZero,
                        )
                        .unwrap_err(),
                    crate::layout_snapshot::NativeLayerCubicClipPointError::Vector(
                        NativeLayerVectorClipPointError::CaptureUnavailable
                    )
                );
            }
        }
    }

    #[test]
    fn coverage_vector_unsupported_effect_bytes_have_a_real_budget_boundary() {
        for repetitions in [3, 7000] {
            let filters = "blur(1px) ".repeat(repetitions);
            let html = format!("<!doctype html><body style='margin:0'><div id=t style='width:100px;height:100px;clip-path:polygon(0 0,100% 0,100% 100%,0 100%);filter:{filters}'></div></body>");
            let (_, snapshot, target) = capture(&html, true);
            let effects = snapshot.paint_metadata().unwrap().unsupported_effects();
            let bytes: usize = effects.iter().map(|effect| effect.value.len()).sum();
            assert_eq!(bytes > 65_536, repetitions == 7000);
            let expected = if repetitions == 7000 {
                NativeLayerVectorClipPointError::CaptureUnavailable
            } else {
                NativeLayerVectorClipPointError::UnsupportedPaintMetadata
            };
            assert_eq!(
                snapshot
                    .native_linear_vector_clip_point_observations(
                        identity(),
                        target,
                        &[],
                        [0.0; 2],
                        LayerNestedScrollEvidence::AllZero,
                    )
                    .unwrap_err(),
                expected
            );
        }
    }

    #[test]
    fn coverage_vector_availability_reports_actual_capture_modes() {
        for (clip, paint, unavailable) in [
            ("none", false, false),
            ("polygon(0 0,100% 0,100% 100%,0 100%)", false, true),
            ("polygon(0 0,100% 0,100% 100%,0 100%)", true, false),
            ("path('M0 0 A50 50 0 0 1 100 100 Z')", true, true),
        ] {
            let html = format!("<!doctype html><body style='margin:0'><div id=t style=\"width:100px;height:100px;clip-path:{clip}\"></div></body>");
            let (_, snapshot, _) = capture(&html, paint);
            assert_eq!(
                snapshot.has_unavailable_vector_clips(),
                unavailable,
                "{clip}, paint={paint}"
            );
        }
    }

    #[test]
    fn linear_fill_rules_and_edge_observations_do_not_claim_coverage() {
        let mut input = NativeLayerLinearClipInput {
            clip_index: 0,
            owner_fragment_id: 1,
            owner_source_id: 2,
            points: vec![
                [0.0, 0.0],
                [100.0, 0.0],
                [100.0, 100.0],
                [0.0, 100.0],
                [30.0, 30.0],
                [70.0, 30.0],
                [70.0, 70.0],
                [30.0, 70.0],
            ],
            contour_starts: vec![0, 4],
            even_odd: true,
        };
        assert_eq!(
            linear_relation(&input, [50.0, 50.0]),
            NativeLayerVectorPointRelation::Outside
        );
        input.even_odd = false;
        assert_eq!(
            linear_relation(&input, [50.0, 50.0]),
            NativeLayerVectorPointRelation::Inside
        );
        input.points[4..].reverse();
        assert_eq!(
            linear_relation(&input, [50.0, 50.0]),
            NativeLayerVectorPointRelation::Outside
        );
        assert_eq!(
            linear_relation(&input, [30.0, 50.0]),
            NativeLayerVectorPointRelation::OnVectorEdge
        );
        assert_eq!(
            linear_relation(&input, [10.0, 10.0]),
            NativeLayerVectorPointRelation::Inside
        );
    }
    #[test]
    fn positive_rectangles_that_collapse_numerically_are_unavailable() {
        assert!(matches!(
            Shape::new(
                [1.0e30, 0.0, 1.0e-20, 1.0],
                [[0.0; 2]; 4],
                [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
            ),
            Err(NativeLayerClipPointError::InvalidGeometry)
        ));
        assert!(matches!(
            Shape::new(
                [0.0, 0.0, 1.0, 1.0],
                [[0.0; 2]; 4],
                [1.0, 0.0, 0.0, 1.0, 1.0e30, 0.0]
            ),
            Err(NativeLayerClipPointError::InvalidGeometry)
        ));
    }
    #[test]
    fn private_sidecar_join_retains_source_contours_and_unknown_edges() {
        let control = oracle();
        let html = control["results"][0]["html"].as_str().unwrap();
        let (tree, snapshot, target) = capture(html, true);
        let result = snapshot
            .native_linear_vector_clip_point_observations(
                identity(),
                target,
                &[[140.0, 50.0], [100.0, 90.0], [120.0, 90.0]],
                [0.0; 2],
                LayerNestedScrollEvidence::AllZero,
            )
            .unwrap();
        assert_eq!(result.linear_inputs.len(), 1);
        assert_eq!(
            result.linear_inputs[0].owner_source_id,
            testing::id(&tree, "#parent").0
        );
        assert_eq!(result.linear_inputs[0].points.len(), 6);
        assert_eq!(
            result.samples[0].clip_relation,
            NativeLayerVectorPointRelation::Inside
        );
        assert_eq!(
            result.samples[1].clip_relation,
            NativeLayerVectorPointRelation::Outside
        );
        assert_eq!(
            result.samples[2].clip_relation,
            NativeLayerVectorPointRelation::OnVectorEdge
        );
        assert!(result.samples[2].first_vector_edge_clip.is_some());
        assert!(
            !result.chain.css_clip_paths_complete
                && !result.chain.frame_clips_included
                && !result.chain.pixel_visibility_established
        );
        drop(tree);
        drop(snapshot);
        #[cfg(feature = "serde")]
        {
            let json = serde_json::to_value(&result).unwrap();
            assert_eq!(json["samples"][2]["clip_relation"], "on_vector_edge");
        }
    }
    #[test]
    fn declines_missing_metadata_curves_unmodeled_effects_and_scroll() {
        let control = oracle();
        let case = &control["results"][0];
        let html = case["html"].as_str().unwrap();
        let (_, ordinary, target) = capture(html, false);
        assert!(matches!(
            ordinary.native_linear_vector_clip_point_observations(
                identity(),
                target,
                &[],
                [0.0; 2],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerVectorClipPointError::PaintMetadataUnavailable)
        ));
        let curve = html.replace(
            case["clip"].as_str().unwrap(),
            "path('M0 0 C100 0 100 100 0 100 Z')",
        );
        let (_, curved, target) = capture(&curve, true);
        assert!(matches!(
            curved.native_linear_vector_clip_point_observations(
                identity(),
                target,
                &[],
                [0.0; 2],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerVectorClipPointError::CurvedVectorUnsupported)
        ));
        let unknown = html.replace(case["clip"].as_str().unwrap(), "url(#unknown)");
        let (_, unknown, target) = capture(&unknown, true);
        assert!(matches!(
            unknown.native_linear_vector_clip_point_observations(
                identity(),
                target,
                &[],
                [0.0; 2],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerVectorClipPointError::UnsupportedPaintMetadata)
        ));
        let (_, snapshot, target) = capture(html, true);
        assert!(matches!(
            snapshot.native_linear_vector_clip_point_observations(
                identity(),
                target,
                &[],
                [1.0, 0.0],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerVectorClipPointError::Point(
                NativeLayerClipPointError::ScrollUnavailable
            ))
        ));
        assert!(matches!(
            snapshot.native_linear_vector_clip_point_observations(
                identity(),
                target,
                &[[0.0; 2]; 257],
                [0.0; 2],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerVectorClipPointError::Point(
                NativeLayerClipPointError::PointBudget
            ))
        ));
    }
    #[test]
    fn vector_work_budget_counts_replayed_resolved_inputs() {
        let points = (0..64)
            .flat_map(|_| ["0 0", "100% 0", "100% 100%", "0 100%"])
            .collect::<Vec<_>>()
            .join(",");
        let mut html = String::from("<!doctype html><body style='margin:0'>");
        for i in 0..18 {
            write!(html, "<div id=p{i} style='position:relative;width:100px;height:100px;clip-path:polygon({points})'>").unwrap();
        }
        html.push_str("<div id=t style='position:absolute;width:10px;height:10px'></div>");
        for _ in 0..18 {
            html.push_str("</div>");
        }
        html.push_str("</body>");
        let (_, snapshot, target) = capture(&html, true);
        assert!(matches!(
            snapshot.native_linear_vector_clip_point_observations(
                identity(),
                target,
                &[],
                [0.0; 2],
                LayerNestedScrollEvidence::AllZero
            ),
            Err(NativeLayerVectorClipPointError::VectorBudget)
        ));
    }
    #[test]
    fn native_linear_vector_samples_match_fresh_pinned_chrome() {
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
                    "../../../../scripts/layer-linear-vector-clips-chrome-control.mjs"
                ))
            )
        );
        assert_eq!(control["viewport"], serde_json::json!([300, 300]));
        assert_eq!(control["deviceScaleFactor"], 1);
        assert_eq!(control["results"].as_array().unwrap().len(), 4);
        let mut count = 0;
        let mut positive = 0;
        let mut negative = 0;
        for case in control["results"].as_array().unwrap() {
            assert_eq!(case["result"]["compatMode"], "CSS1Compat");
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
                .native_linear_vector_clip_point_observations(
                    identity(),
                    target,
                    &points,
                    [0.0; 2],
                    LayerNestedScrollEvidence::AllZero,
                )
                .unwrap();
            assert_eq!(result.samples.len(), samples.len());
            for (native, chrome) in result.samples.iter().zip(samples) {
                assert_ne!(
                    native.clip_relation,
                    NativeLayerVectorPointRelation::OnVectorEdge,
                    "{native:?}"
                );
                let hit = chrome["hits"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|name| name.as_str() == Some("t"));
                assert_eq!(
                    native.target_contains_point
                        && native.clip_relation == NativeLayerVectorPointRelation::Inside,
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
        assert_eq!(count, 24);
        assert!(positive >= 20 && negative >= 4);
    }
}

#[cfg(test)]
#[path = "layer_clip_vector_scroll_tests.rs"]
mod scroll_tests;
