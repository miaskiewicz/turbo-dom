//! An immutable live-tree layout snapshot with caller-owned source identities.
//!
//! Unlike the PDF convenience entry points this API neither reparses HTML nor
//! strips nodes, rewrites attributes, drops nonpainting boxes, or fits images to
//! a page. A source ID is supplied by the caller's DOM, never inferred from a
//! CSS attribute or a layout ordinal. The galley remains the native engine's
//! actual output, including every anonymous, image, and text-line fragment.
//!
//! This is a provenance seam, not a complete CSSOM View implementation. In
//! particular a text-line fragment's rectangle is its line container, not a
//! Range rectangle. The optional text-enabled API preserves actual shaper
//! clusters and original UTF-16 offsets (in bidi-reordered visual order, with each
//! cluster's embedding level); complete caret boxes, whitespace mapping, scrollbars,
//! clipping and fragmented inline borders remain separate.

#[cfg(test)]
mod caret_inline_provenance_tests;
pub mod container_queries;
pub(crate) mod fixed_containing;
pub mod grid_auto_height;
pub mod grid_auto_repeat;
pub mod grid_template_areas;
pub mod transform_origin;
pub use transform_origin::{
    parse_transform_origin, transform_with_origin, Length as TransformOriginLength,
    Mat3x3 as TransformMat3x3, IDENTITY as TRANSFORM_IDENTITY,
};
pub mod individual_transforms;
pub mod perspective;
pub mod will_change_promotion;
pub mod preserve_3d;
pub use preserve_3d::{
    classify_preserve_3d, compose_preserve_3d, Mat3x3 as Preserve3dMat3x3,
    Mat4x4 as Preserve3dMat4x4, PreserveClassification, TransformStyle as Preserve3dTransformStyle,
    IDENTITY_4X4 as PRESERVE_3D_IDENTITY_4X4,
};
pub mod focus_ring;
pub use focus_ring::{BorderStyle, FocusRingGeometry};
mod frame_layers;
pub use frame_layers::{
    capture_host_frame_layers, coordinate_frame_layers, FrameAccess, FrameAncestor,
    FrameLayerContent, FrameLayerError, FrameLayerHost, FrameLayerRecord, FrameLayerScope,
    FrameLayerSnapshot, FrameProjectionError, FrameUnavailable, FrameViewportIntersectionError,
    HostFrameCaptureError, HostFrameDescriptor, HostFrameLayerSnapshot, HostFrameProjection,
    HostFrameTransform, HostFrameViewport, HostFrameViewportIntersection,
};
mod geometry;
mod hit_geometry;
pub mod aria;
pub use aria::AriaHidden;
pub mod aria_disabled;
pub use aria_disabled::AriaDisabled;
mod interactivity;
pub use interactivity::{DisabledReason, InertReason, Interactivity};
mod tab_order;
mod layer_clip_cubic;
pub use layer_clip_cubic::{
    NativeLayerCubicClipInput, NativeLayerCubicClipPoint, NativeLayerCubicClipPointBatch,
    NativeLayerCubicClipPointError, NativeLayerCubicPointRelation,
    NativeLayerScrolledCubicClipPoint, NativeLayerScrolledCubicClipPointBatch,
    NativeLayerScrolledCubicClipPointError,
};
mod layer_clip_vector;
pub use layer_clip_vector::{
    NativeLayerLinearClipInput, NativeLayerScrolledVectorClipPoint,
    NativeLayerScrolledVectorClipPointBatch, NativeLayerScrolledVectorClipPointError,
    NativeLayerVectorClipPoint, NativeLayerVectorClipPointBatch, NativeLayerVectorClipPointError,
    NativeLayerVectorPointRelation,
};
mod layer_clip_scroll;
pub use layer_clip_scroll::{
    NativeLayerScrollOffset, NativeLayerScrolledClipPoint, NativeLayerScrolledClipPointBatch,
    NativeLayerScrolledClipPointError,
};
mod layer_clip_points;
pub use layer_clip_points::{
    NativeLayerClipPoint, NativeLayerClipPointBatch, NativeLayerClipPointError,
};
mod layer_content;
pub use layer_content::{
    LayerFragmentContent, LayerNativeGlyph, LayerNativeText, LayerPaintContent,
    LayerPaintContentKind, LayerSourceText, LayerSourceTextContent,
};
mod layer_clip_region;
pub use layer_clip_region::{NativeLayerClipRegion, NativeLayerClipRegionError};
mod layer_clip_aabb;
pub use layer_clip_aabb::{
    NativeLayerClipAabbError, NativeLayerClipAabbObservation, NativeLayerClipAabbRelation,
};
mod layer_clip_chain;
pub use layer_clip_chain::{
    NativeLayerClipChain, NativeLayerClipChainError, NativeLayerClipEntry, NativeLayerClipKind,
    NativeLayerClipOrigin,
};
mod layer_descendants;
pub use layer_descendants::{
    NativeDescendantBounds, NativeDescendantBoundsBatch, NativeDescendantBoundsError,
};
mod layer_viewport;
pub use layer_viewport::{
    LayerNestedScrollEvidence, LayerViewportAabbBatch, LayerViewportAabbError,
    LayerViewportAabbItem, LayerViewportAabbRelation,
};
mod layer_hit;
pub use layer_hit::{LayerNativeHitError, LayerNativeHitObservation, LayerNativeHitScroll};
mod layer_overlap;
pub use layer_overlap::{LayerBoxOverlapCandidate, LayerBoxOverlapError, LayerBoxOverlaps};
mod structural;
pub use structural::{
    capture_layer_structural_sources, LayerStructuralContent, LayerStructuralError,
    LayerStructuralOmission, LayerStructuralSnapshot, LayerStructuralSource,
};
mod layer_stack;
pub use layer_stack::{
    LayerBackdropKind, LayerCapabilities, LayerCaptureIdentity, LayerClip, LayerContextReason,
    LayerFragmentKind, LayerItem, LayerNativeTopLayerBox, LayerNativeVisibility,
    LayerNativeZIndexApplicability, LayerNativeZIndexStyle, LayerStackSnapshot, LayerUnavailable,
};
mod modal_dialog_backdrop;
pub use modal_dialog_backdrop::{
    ModalDialogBackdropEvidence, ModalDialogBackdropPair, ModalDialogBackdropUnavailable,
};
mod fullscreen_backdrop;
pub use fullscreen_backdrop::{
    FullscreenBackdropEvidence, FullscreenBackdropPair, FullscreenBackdropUnavailable,
};
mod frame_census;
pub use frame_census::FramePlaceholder;
mod metrics;
mod paint_metadata;
mod occludes;
mod paint_order;
mod paint_stack;
pub use paint_metadata::{SnapshotPaintMetadata, UnsupportedPaintEffect};
pub use paint_order::{PaintOrderEntry, StackingLayer};
pub use paint_stack::{PaintStack, PaintStackItem};
mod range_projection;
#[cfg(test)]
mod scroll_provenance_tests;
pub mod scroll_restriction;
pub use scroll_restriction::{
    ContainFlags, OverscrollBehavior, ScrollContainment, ScrollEdges, ScrollSnapType, SnapAxis,
    SnapStrictness,
};
pub(crate) mod sources;
mod svg_viewports;
pub(crate) mod text;
mod text_caret_edges;
mod text_carets;
mod text_finite;
pub(crate) mod text_geometry;
mod text_ranges;
pub(crate) mod text_units;

use crate::layout::{block, boxgen};
use crate::{
    Cascade, ComputedStyle, Diagnostics, FontRegistry, Fragment, ImageCtx, NodeId, StyleInput,
    StyleOptions, StyledNode,
};
use std::collections::BTreeMap;

pub use geometry::{Point, Rect};
pub use metrics::UsedBoxMetrics;
pub use svg_viewports::SvgSnapshotError;
pub use text::{SnapshotTextGlyph, SnapshotTextRun, SnapshotTextSource};
pub use text_geometry::SourceClusterBox;
pub use text_ranges::{SourceRangeBox, TextGeometryError};

/// A stable identity from the caller's source tree, independent of its position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceId(pub u64);

/// A node identity at a path in this immutable forest (root index, child index,
/// ...). Include text nodes in child indices; do not count element siblings only.
/// The caller preserves `id` when the same node moves to a different path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceIdentity {
    pub id: SourceId,
    pub path: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Element,
    Text,
}

/// Original native DOM code units for one caller-owned text identity. The ordinary
/// `StyledNode` string is its scalar projection; these units retain lone values.
#[derive(Debug, Clone, Copy)]
pub struct SourceTextUnits<'a> {
    pub source_id: SourceId,
    pub units: &'a [u16],
}

/// Native HTML source inputs; SVG identities and physical scale keep their existing
/// meaning. This additive route does not change ordinary scalar/PDF entry points.
pub struct NativeTextOptions<'a> {
    pub original_text: &'a [SourceTextUnits<'a>],
    pub svg_viewports: &'a [SourceId],
    pub layout_scale: f32,
}

/// Layout inputs are scoped to a single snapshot. The caller resolves live CSS,
/// fonts and images before calling; this API performs no network or script work.
pub struct SnapshotInputs<'a> {
    pub width: f32,
    pub height: f32,
    pub fonts: &'a FontRegistry,
    pub images: &'a ImageCtx<'a>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SnapshotError {
    #[error("CSS variable computation exceeded its limits or could not be resolved")]
    VariableComputation,
    #[error("viewport dimensions must be finite and greater than zero")]
    InvalidViewport,
    #[error("native HTML viewport dimensions must be finite and non-negative")]
    InvalidNativeViewport,
    #[error("original UTF-16 text source {0:?} is invalid or duplicated")]
    InvalidOriginalText(SourceId),
    #[error("original UTF-16 text inputs exceed the source unit budget")]
    OriginalTextBudget,
    #[error("fixed descendants of transformed ancestors require an unsupported containing block")]
    UnsupportedFixedContainingBlock,
    #[error("native positioned/floating block-in-inline splitting is unsupported")]
    UnsupportedInlineBlockSplit,
    #[error("native ordinary inline top/bottom/middle alignment is unsupported")]
    UnsupportedInlineAlignment,
    /// A vertical `writing-mode` on an ordinary inline. (A direction change, a bidi
    /// embedding, lays out since miaskiewicz/turbo-dom#238.)
    #[error("native ordinary inline vertical writing is unsupported")]
    UnsupportedInlineWriting,
    /// No longer produced: media elements (miaskiewicz/turbo-dom#252) and form controls
    /// (#239) lay out in vertical writing modes. Kept for API stability.
    #[error("native vertical writing-mode layout of this box is unsupported")]
    UnsupportedVerticalWriting,
    /// No longer produced: absolute/fixed inlines blockify and inline sticky boxes
    /// are laid out (turbo-dom#218). Kept for API stability.
    #[error("native ordinary inline absolute/fixed/sticky positioning is unsupported")]
    UnsupportedInlinePosition,
    #[error("source ID {0:?} is assigned more than once")]
    DuplicateId(SourceId),
    #[error("source path {0:?} is assigned more than once")]
    DuplicatePath(Vec<usize>),
    #[error("source path {0:?} does not identify a node in this snapshot")]
    MissingPath(Vec<usize>),
}

/// The fragment category describes actual layout output, not guessed DOM boxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeometryKind {
    BorderBox,
    ImagePaint,
    TextLineContainer,
    /// A classified marker element's zero-size fragment.
    Marker,
}

/// One native fragment. Indices retain native fragment storage/ancestry order;
/// [`LayoutSnapshot::paint_order`] separately supplies context-owned paint order. Synthetic/anonymous fragments have no source ID.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotFragment {
    pub index: usize,
    pub parent: Option<usize>,
    pub layout_node_id: NodeId,
    pub source_id: Option<SourceId>,
    /// Mapped source ancestors, outermost first, including flattened inlines.
    pub source_ancestors: Vec<SourceId>,
    pub kind: GeometryKind,
    /// Present only for actual border boxes, captured during layout resolution.
    pub used_box: Option<UsedBoxMetrics>,
    /// Actual pre-transform native fragment rectangle in document CSS pixels.
    pub rect: Rect,
    /// Parent × own transform, about each box's actual absolute origin.
    pub world_transform: [f32; 6],
    pub quad: [Point; 4],
    pub transformed_bounds: Rect,
}

/// A mapped source node can legitimately have zero fragments (`display:none`,
/// or an inline whose text was flattened). Descendant indices expose provenance
/// without manufacturing a border box for that node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotSource {
    pub id: SourceId,
    pub path: Vec<usize>,
    pub kind: SourceKind,
    /// Actual display:none exclusion, including an unmapped ancestor. A visible
    /// flattened/empty inline also has no box fragments, so absence alone cannot
    /// justify manufacturing a zero CSSOM rectangle.
    pub excluded_from_layout: bool,
    /// Actual associated fragments. A split native inline also references the
    /// lifted block's existing border fragment; its `source_id` remains the block.
    pub fragment_indices: Vec<usize>,
    pub descendant_fragment_indices: Vec<usize>,
}

pub(crate) struct WillChangeCertificate {
    pub(crate) chain: Vec<(SourceId, ComputedStyle)>,
    pub(crate) siblings: Vec<(SourceId, SourceId, ComputedStyle)>,
}

/// Classify newly modeled 3D transform paint forms on one computed style.
/// Matrix3d, rotateX/Y/3d, translateZ, scaleZ and perspective functions are
/// unavailable; translate3d/scale3d retain the existing literal planar grammar.
/// `RotateZ` and pure 2D functions retain their existing contract. This does not
/// classify individual transforms, the perspective property, or every legacy
/// paint limitation. False is not a general CSS or browser-pixel certificate.
#[must_use]
pub fn has_unavailable_3d_transform_paint(style: &ComputedStyle) -> bool {
    fixed_containing::has_unavailable_3d_transform_paint(style)
}

pub struct LayoutSnapshot {
    will_change_owners: BTreeMap<SourceId, WillChangeCertificate>,
    grid_owner_evidence: BTreeMap<SourceId, WillChangeCertificate>,
    paint_metadata: Option<SnapshotPaintMetadata>,
    has_vector_clip: bool,
    native_hit_style_proofs: BTreeMap<SourceId, crate::ComputedStyle>,
    flat_3d_source_tags: BTreeMap<SourceId, String>,
    flat_3d_projection: bool,
    flat_3d_hit_precision_available: bool,
    unavailable_3d_paint: bool,
    native_context_reasons: BTreeMap<u32, NativeBoxContextInfo>,
    galley: Fragment,
    fragments: Vec<SnapshotFragment>,
    paint_order: Vec<usize>,
    native_transforms: Vec<[f64; 6]>,
    native_hit_transforms: Vec<[f64; 6]>,
    native_own_transforms: Vec<[f64; 6]>,
    range_projection: Vec<range_projection::Projection>,
    sources: Vec<SnapshotSource>,
    source_index: BTreeMap<SourceId, usize>,
    viewport: (f32, f32),
    text_runs: Vec<SnapshotTextRun>,
    text_sources: Vec<SnapshotTextSource>,
    original_text_units: BTreeMap<SourceId, std::sync::Arc<[u16]>>,
    collapsed_text_sources: std::collections::BTreeSet<SourceId>,
    html_layout_scale: Option<f32>,
    unsupported_svg_sources: std::collections::BTreeSet<SourceId>,
    svg_without_css_box: std::collections::BTreeSet<SourceId>,
    svg_text_simple: BTreeMap<SourceId, (crate::svg_text_sources::SvgTextSimpleGeometry, Vec<f64>)>,
    /// Chrome 158's `SVGGraphicsElement.getCTM()` composed from the styled
    /// forest for every SVG graphics source the admission could certify
    /// ([miaskiewicz/turbo-dom#667](https://github.com/miaskiewicz/turbo-dom/issues/667)).
    svg_ctm: BTreeMap<SourceId, [f64; 6]>,
    /// Chrome 158 `SVGAnimatedLength` reflections for the SVG geometry
    /// attributes in [`crate::live::svg_animated_length::SVG_LENGTH_ATTRS`]
    /// (turbo-dom#667 bounded slice). Keyed by `(source, static attr name)`.
    svg_animated_lengths:
        BTreeMap<(SourceId, &'static str), crate::live::svg_animated_length::SvgAnimatedLength>,
    /// Chrome 158's `SVGPathElement.getTotalLength()` for every live `<path>`
    /// whose `d` attribute parsed
    /// ([miaskiewicz/turbo-dom#667](https://github.com/miaskiewicz/turbo-dom/issues/667)).
    svg_path_length: BTreeMap<SourceId, f64>,
    /// Chrome 158's parsed `<pattern patternTransform=...>` matrix for every
    /// live `<pattern>` whose attribute parsed
    /// ([miaskiewicz/turbo-dom#667](https://github.com/miaskiewicz/turbo-dom/issues/667)).
    /// The entry is Chrome's
    /// `patternTransform.baseVal.consolidate().matrix` — the `patternUnits`
    /// bbox composition stays at the caller because it depends on the
    /// referencing element.
    svg_pattern_transform: BTreeMap<SourceId, [f64; 6]>,
    /// Chrome 158's chain-resolved `baseline-shift` / `dominant-baseline`
    /// per live `<tspan>` source
    /// ([miaskiewicz/turbo-dom#667](https://github.com/miaskiewicz/turbo-dom/issues/667)).
    svg_baseline_shift: BTreeMap<SourceId, crate::live::svg_baseline::SvgBaselineShift>,
    /// Chrome 158's `<foreignObject>` content box geometry per live source
    /// ([miaskiewicz/turbo-dom#667](https://github.com/miaskiewicz/turbo-dom/issues/667)).
    /// Each entry carries the element's `x` / `y` / `width` / `height` attribute
    /// values (user units) plus the parent-to-nearest-viewport CTM; an embedder
    /// multiplies the rect through the CTM to get the content box in viewport
    /// space. HTML inside lays out at the local SVG scale.
    svg_foreign_object: BTreeMap<SourceId, crate::live::svg_foreignobject::SvgForeignObjectLayout>,
    /// Chrome 158's resolved `<filter>` pass for every live `<filter>` whose
    /// primitive chain the engine admits
    /// ([miaskiewicz/turbo-dom#667](https://github.com/miaskiewicz/turbo-dom/issues/667)).
    svg_filter_pass: BTreeMap<SourceId, crate::live::svg_filter_pass::SvgFilterPass>,
    /// Why a live `<filter>`'s primitive chain declined (see
    /// [`crate::live::svg_filter_pass::FilterPassRejection`]). An admitted
    /// entry in `svg_filter_pass` never appears here.
    svg_filter_pass_rejection:
        BTreeMap<SourceId, crate::live::svg_filter_pass::FilterPassRejection>,
    /// Chrome 158's `<text>` bounding rectangle for admitted elements
    /// under [`crate::live::svg_text_anchor`] (text-anchor start / middle /
    /// end, per-character `x` / `y` lists, `textLength` with
    /// `lengthAdjust` spacing / spacingAndGlyphs). Keyed by the `<text>`
    /// element's [`SourceId`].
    svg_text_anchor: BTreeMap<SourceId, Rect>,
    /// Captured SMIL animation descriptors per target, sampled on demand by
    /// [`LayoutSnapshot::svg_smil_sample`] ([miaskiewicz/turbo-dom#667](https://github.com/miaskiewicz/turbo-dom/issues/667)).
    svg_smil: crate::live::svg_smil::Animations,
    svg_gradients: BTreeMap<SourceId, crate::live::svg_gradient::SvgGradient>,
    unsupported_inline_sources: BTreeMap<SourceId, SnapshotError>,
    /// The fragments of list markers (miaskiewicz/turbo-dom#128) -> their list item.
    list_markers: BTreeMap<usize, SourceId>,
    /// Every generated-content fragment the layout pass produced (`::before`,
    /// `::after`, `::marker`) keyed by its [`SnapshotFragment::index`], mapped
    /// to the source element it was generated for (miaskiewicz/turbo-dom#670).
    /// `::marker` entries mirror [`LayoutSnapshot::list_marker_owner`]; the
    /// engine does not yet emit `::before`/`::after` fragments, so for those
    /// pseudos this map contains no entries today. A hit-test that lands on a
    /// generated fragment can still blame its owner source from here without
    /// having to special-case the marker kind.
    generated_origin: BTreeMap<usize, SourceId>,
    /// Each `position: sticky` source's layout node and constraints (#295).
    sticky: BTreeMap<SourceId, (NodeId, crate::layout::sticky::StickyConstraint)>,
    /// The host-attested modal-dialog top layer with chronology at capture time,
    /// bottom first (miaskiewicz/turbo-dom#670). Each entry pairs a dialog's
    /// `SourceId` with the monotonic sequence it got on `showModal`, preserved
    /// across later tree mutations. Empty unless the capture path plumbs it from
    /// the live `Tree`.
    modal_dialog_stack: Vec<(SourceId, u64)>,
    /// The host-attested popover top layer with chronology at capture time,
    /// bottom first (miaskiewicz/turbo-dom#670 wave 4). Each entry pairs a
    /// popover element's `SourceId` with the monotonic sequence it got on
    /// `showPopover`, and the `PopoverKind` it was opened as (0 auto, 1 manual,
    /// 2 hint, mirroring [`turbo_dom::PopoverKind`] as `u8`). Preserved across
    /// later tree mutations.
    popover_stack: Vec<(SourceId, u64, u8)>,
    /// The host-attested frame census with its monotonic lifecycle epoch at
    /// capture time (miaskiewicz/turbo-dom#670 wave 5). Captured only on
    /// live-tree paths that plumb it from the native `Tree`; static/styled-tree
    /// snapshots see the fresh `FrameCensus::new()` default (root entry only).
    frame_census: std::sync::Arc<turbo_dom::FrameCensus>,
    /// Per-source `disabled`/`inert` effective evidence; absence means
    /// [`Interactivity::Interactive`].
    interactivity: BTreeMap<SourceId, Interactivity>,
    /// Chrome 158 Tab traversal order over the captured sources, computed
    /// once from the styled tree plus [`Self::interactivity`]. Positive
    /// `tabindex` first (asc, doc order), then zero/naturally focusable
    /// sources in document order; `tabindex=-1`, inert, disabled, and
    /// unfocusable elements are excluded (miaskiewicz/turbo-dom#670).
    tab_order: Vec<SourceId>,
    /// Per-source `aria-hidden` effective evidence; absence means
    /// [`AriaHidden::Visible`].
    aria_hidden: BTreeMap<SourceId, AriaHidden>,
    /// Per-source `aria-disabled` effective evidence; absence means
    /// [`AriaDisabled::Enabled`]. Unlike [`Self::aria_hidden`] this does not
    /// remove descendants from the accessibility tree; it reports the
    /// nearest-ancestor-or-self `aria-disabled` propagation only.
    aria_disabled: BTreeMap<SourceId, AriaDisabled>,
    /// Pure scroll / overscroll / snap / contain style per identity
    /// (miaskiewicz/turbo-dom#670).
    scroll_containment: BTreeMap<SourceId, ScrollContainment>,
    /// Outline longhands for each source whose `outline-style` is admitted as
    /// a focus-ring style (miaskiewicz/turbo-dom#670). The ring rectangle is
    /// resolved against the source's border-box at query time.
    focus_rings: BTreeMap<SourceId, focus_ring::OutlineInfo>,
}

impl LayoutSnapshot {
    /// Original 3D group paint is unavailable for this immutable capture.
    /// Geometry remains usable; a paint consumer must reject this capability.
    #[must_use]
    pub fn has_unavailable_3d_transform_paint(&self) -> bool {
        self.unavailable_3d_paint
    }

    pub(crate) fn will_change_owner_certificate(
        &self,
        id: SourceId,
    ) -> Option<&WillChangeCertificate> {
        self.will_change_owners.get(&id)
    }
    pub(crate) fn grid_owner_certificate(&self, id: SourceId) -> Option<&WillChangeCertificate> {
        self.grid_owner_evidence.get(&id)
    }
    pub(crate) fn will_change_owner_ids(&self) -> impl Iterator<Item = SourceId> + '_ {
        self.will_change_owners
            .keys()
            .chain(self.grid_owner_evidence.keys())
            .copied()
    }

    /// Certified simple SVG text geometry captured from the live styled tree.
    #[must_use]
    pub fn svg_text_simple(
        &self,
        source: SourceId,
    ) -> Option<&crate::svg_text_sources::SvgTextSimpleGeometry> {
        self.svg_text_simple
            .get(&source)
            .map(|(geometry, _)| geometry)
    }

    /// Unrounded glyph end positions for certified SVG text hit testing.
    #[must_use]
    pub fn svg_text_hit_ends(&self, source: SourceId) -> Option<&[f64]> {
        self.svg_text_simple
            .get(&source)
            .map(|(_, ends)| ends.as_slice())
    }

    pub(crate) fn set_svg_text_simple(
        &mut self,
        values: BTreeMap<SourceId, (crate::svg_text_sources::SvgTextSimpleGeometry, Vec<f64>)>,
    ) {
        self.svg_text_simple = values;
    }

    /// Chrome 158's `SVGGraphicsElement.getCTM()` for `source`. Returns the
    /// row-major 2D affine `[a, b, c, d, e, f]` when the admission could compose
    /// the entire ancestor chain, `None` for an unadmitted or unknown source
    /// ([miaskiewicz/turbo-dom#667](https://github.com/miaskiewicz/turbo-dom/issues/667)).
    #[must_use]
    pub fn svg_ctm(&self, source: SourceId) -> Option<[f64; 6]> {
        self.svg_ctm.get(&source).copied()
    }

    pub(crate) fn set_svg_ctm(&mut self, values: BTreeMap<SourceId, [f64; 6]>) {
        self.svg_ctm = values;
    }

    /// 2D affine inverse of the CTM Chrome 158's `DOMMatrix.inverse()` would
    /// produce for `source`. Returns `None` when the element has no composed
    /// CTM (same shape as [`LayoutSnapshot::svg_ctm`]) or when the CTM is
    /// singular (|det| < [`crate::live::svg_matrix_ops::SINGULAR_DETERMINANT_FLOOR`]).
    #[must_use]
    pub fn svg_matrix_inverse(&self, source: SourceId) -> Option<[f64; 6]> {
        self.svg_ctm(source)
            .and_then(|m| crate::live::svg_matrix_ops::inverse(&m))
    }

    /// CSS Transforms 1 §B.2 2D unmatrix decomposition of the CTM for
    /// `source` (translate / rotate / scale / skew), matching the shape
    /// Blink's `TransformationMatrix::Decompose2D` returns. `None` when the
    /// element has no composed CTM.
    #[must_use]
    pub fn svg_matrix_decompose(
        &self,
        source: SourceId,
    ) -> Option<crate::live::svg_matrix_ops::MatrixDecomposition> {
        self.svg_ctm(source)
            .map(|m| crate::live::svg_matrix_ops::decompose(&m))
    }

    /// Chrome 158 `SVGAnimatedLength` reflection for `source.attr`, if the
    /// capture path produced one (the attribute is one of
    /// [`crate::live::svg_animated_length::SVG_LENGTH_ATTRS`], the element is
    /// an admitted SVG element and the value parsed with resolvable units).
    #[must_use]
    pub fn svg_animated_length(
        &self,
        source: SourceId,
        attr: &str,
    ) -> Option<crate::live::svg_animated_length::SvgAnimatedLength> {
        let canonical = crate::live::svg_animated_length::SVG_LENGTH_ATTRS
            .iter()
            .copied()
            .find(|canonical| *canonical == attr)?;
        self.svg_animated_lengths.get(&(source, canonical)).copied()
    }

    pub(crate) fn set_svg_animated_lengths(
        &mut self,
        values: BTreeMap<
            (SourceId, &'static str),
            crate::live::svg_animated_length::SvgAnimatedLength,
        >,
    ) {
        self.svg_animated_lengths = values;
    }

    /// Chrome 158's `SVGPathElement.getTotalLength()` for `source`. Returns the
    /// total arc length in user units when the element is a live `<path>` with
    /// a parseable `d` attribute, `None` otherwise
    /// ([miaskiewicz/turbo-dom#667](https://github.com/miaskiewicz/turbo-dom/issues/667)).
    #[must_use]
    pub fn svg_path_length(&self, source: SourceId) -> Option<f64> {
        self.svg_path_length.get(&source).copied()
    }

    pub(crate) fn set_svg_path_length(&mut self, values: BTreeMap<SourceId, f64>) {
        self.svg_path_length = values;
    }

    /// Chrome 158's parsed `<pattern patternTransform=...>` matrix for
    /// `source`. Returns the row-major 2D affine `[a, b, c, d, e, f]` when the
    /// element is a live `<pattern>` with a parseable `patternTransform` (or
    /// an absent / empty attribute, which admits the identity). Callers that
    /// hold a referencing element's bounding box compose the final
    /// pattern-to-user-space matrix through
    /// [`crate::live::svg_pattern_transform::compute_pattern_matrix`]
    /// ([miaskiewicz/turbo-dom#667](https://github.com/miaskiewicz/turbo-dom/issues/667)).
    #[must_use]
    pub fn svg_pattern_transform(&self, source: SourceId) -> Option<[f64; 6]> {
        self.svg_pattern_transform.get(&source).copied()
    }

    pub(crate) fn set_svg_pattern_transform(&mut self, values: BTreeMap<SourceId, [f64; 6]>) {
        self.svg_pattern_transform = values;
    }

    /// Chrome 158's chain-resolved `baseline-shift` / `dominant-baseline` for
    /// a live `<tspan>` source. Returns [`None`] for an element that is not a
    /// live `<tspan>` (the `<text>` root is not emitted today — a caller that
    /// needs its baseline table looks the value up on the first descendant
    /// tspan). The chain sums every ancestor tspan's resolved px shift and
    /// walks the same ancestors for `dominant-baseline`, defaulting to
    /// `Alphabetic` at the text root
    /// ([miaskiewicz/turbo-dom#667](https://github.com/miaskiewicz/turbo-dom/issues/667)).
    #[must_use]
    pub fn svg_baseline_shift(
        &self,
        source: SourceId,
    ) -> Option<crate::live::svg_baseline::SvgBaselineShift> {
        self.svg_baseline_shift.get(&source).copied()
    }

    pub(crate) fn set_svg_baseline_shift(
        &mut self,
        values: BTreeMap<SourceId, crate::live::svg_baseline::SvgBaselineShift>,
    ) {
        self.svg_baseline_shift = values;
    }

    /// The Chrome 158 geometry of a live `<foreignObject>` source: its
    /// `x` / `y` / `width` / `height` attribute values (SVG user units) plus the
    /// parent-to-nearest-viewport CTM (Chrome's
    /// `foreignObject.parentNode.getCTM()`). An embedder multiplies
    /// `(x, y, width, height)` through the CTM to get the content box in
    /// viewport user units; HTML inside the foreignObject lays out with CSS
    /// pixels at the local SVG scale the CTM encodes
    /// ([miaskiewicz/turbo-dom#667](https://github.com/miaskiewicz/turbo-dom/issues/667)).
    /// `None` means the source is not a live `<foreignObject>` or its ancestor
    /// chain declined under
    /// [`crate::live::svg_foreignobject::collect`]'s admission rules.
    #[must_use]
    pub fn svg_foreign_object(
        &self,
        source: SourceId,
    ) -> Option<crate::live::svg_foreignobject::SvgForeignObjectLayout> {
        self.svg_foreign_object.get(&source).copied()
    }

    pub(crate) fn set_svg_foreign_object(
        &mut self,
        values: BTreeMap<SourceId, crate::live::svg_foreignobject::SvgForeignObjectLayout>,
    ) {
        self.svg_foreign_object = values;
    }

    /// Chrome 158's resolved `<filter>` pass for `source` — the filter
    /// region, its unit systems, and the ordered chain of narrow
    /// primitives (feGaussianBlur, feOffset, feColorMatrix,
    /// feComponentTransfer, feMerge, feFlood, feComposite, feBlend,
    /// feImage). Returns `None` when `source` is not an admitted
    /// `<filter>`, or when the chain declined on a rejected primitive
    /// (feConvolveMatrix, feDiffuseLighting, feSpecularLighting,
    /// feDisplacementMap, feMorphology, feTurbulence). The decline
    /// reason is available on [`Self::svg_filter_pass_rejection`]
    /// ([miaskiewicz/turbo-dom#667](https://github.com/miaskiewicz/turbo-dom/issues/667)).
    #[must_use]
    pub fn svg_filter_pass(
        &self,
        source: SourceId,
    ) -> Option<&crate::live::svg_filter_pass::SvgFilterPass> {
        self.svg_filter_pass.get(&source)
    }

    /// Why `source`'s `<filter>` chain declined, when
    /// [`Self::svg_filter_pass`] returned `None` because of a rejected
    /// primitive. `None` for an admitted chain or a non-filter source.
    #[must_use]
    pub fn svg_filter_pass_rejection(
        &self,
        source: SourceId,
    ) -> Option<crate::live::svg_filter_pass::FilterPassRejection> {
        self.svg_filter_pass_rejection.get(&source).copied()
    }

    pub(crate) fn set_svg_filter_pass(
        &mut self,
        admitted: BTreeMap<SourceId, crate::live::svg_filter_pass::SvgFilterPass>,
        rejected: BTreeMap<SourceId, crate::live::svg_filter_pass::FilterPassRejection>,
    ) {
        self.svg_filter_pass = admitted;
        self.svg_filter_pass_rejection = rejected;
    }

    /// Chrome 158's `<text>` bounding rectangle for `source`, accounting
    /// for `text-anchor` (start / middle / end), per-character `x` and `y`
    /// lists, and `textLength` paired with `lengthAdjust` (`spacing` or
    /// `spacingAndGlyphs`). Returns `None` for an element the admission
    /// could not certify (unknown source, complex tspan tree, non-ASCII
    /// text, non-certified font, uncertified style, or `textLength` on a
    /// multi-chunk run) ([miaskiewicz/turbo-dom#667](https://github.com/miaskiewicz/turbo-dom/issues/667)).
    #[must_use]
    pub fn svg_text_anchor_rect(&self, source: SourceId) -> Option<Rect> {
        self.svg_text_anchor.get(&source).copied()
    }

    pub(crate) fn set_svg_text_anchor(&mut self, values: BTreeMap<SourceId, Rect>) {
        self.svg_text_anchor = values;
    }

    /// Sample this document's static SMIL animations on `source` at `t_seconds`
    /// (document-local seconds). Returns the per-attribute sampled values when
    /// the target has at least one admitted animation that contributes at `t`,
    /// matching Chrome 158's paused-timeline `getComputedStyle()` output for
    /// the supported cases ([miaskiewicz/turbo-dom#667](https://github.com/miaskiewicz/turbo-dom/issues/667)).
    #[must_use]
    pub fn svg_smil_sample(
        &self,
        source: SourceId,
        t_seconds: f64,
    ) -> Option<crate::live::svg_smil::SvgSmilSample> {
        self.svg_smil.sample(source, t_seconds)
    }

    pub(crate) fn set_svg_smil(&mut self, animations: crate::live::svg_smil::Animations) {
        self.svg_smil = animations;
    }

    /// Resolved stops, units, transform, spread method and endpoints of an SVG
    /// `<linearGradient>` or `<radialGradient>` element captured from the live
    /// styled tree (miaskiewicz/turbo-dom#667). Non-gradient sources, and sources
    /// in any other document, return `None`.
    #[must_use]
    pub fn svg_gradient_stops(
        &self,
        source: SourceId,
    ) -> Option<&crate::live::svg_gradient::SvgGradient> {
        self.svg_gradients.get(&source)
    }

    pub(crate) fn set_svg_gradients(
        &mut self,
        values: BTreeMap<SourceId, crate::live::svg_gradient::SvgGradient>,
    ) {
        self.svg_gradients = values;
    }

    /// Paint evidence captured from the complete styled forest before layout.
    /// Incomplete source provenance cannot certify component isolation.
    #[must_use]
    pub fn paint_metadata(&self) -> Option<&SnapshotPaintMetadata> {
        self.paint_metadata.as_ref()
    }

    /// The list item whose `::marker` fragment `fragment_index` is (a sourceless marker
    /// box, its symbol shape or its text; miaskiewicz/turbo-dom#128), if it is one.
    #[must_use]
    pub fn list_marker_owner(&self, fragment_index: usize) -> Option<SourceId> {
        self.list_markers.get(&fragment_index).copied()
    }

    /// The source element a generated-content fragment belongs to, or `None`
    /// when `fragment_index` is not a generated fragment (miaskiewicz/turbo-dom#670).
    ///
    /// The engine today emits only `::marker` fragments in this family, so an
    /// entry matches [`LayoutSnapshot::list_marker_owner`]. As `::before` and
    /// `::after` fragments join the galley they land in the same map, which
    /// lets an embedder's hit test attribute them back to the owner element
    /// without having to special-case the pseudo kind.
    #[must_use]
    pub fn generated_fragment_origin(&self, fragment_index: usize) -> Option<SourceId> {
        self.generated_origin.get(&fragment_index).copied()
    }

    /// A `position: sticky` source's layout node and the constraints layout resolved
    /// for it (miaskiewicz/turbo-dom#295), if it is one.
    #[must_use]
    pub fn sticky_constraint(
        &self,
        source: SourceId,
    ) -> Option<&(NodeId, crate::layout::sticky::StickyConstraint)> {
        self.sticky.get(&source)
    }

    /// The host-attested modal-dialog top layer with chronology at capture time,
    /// bottom first (miaskiewicz/turbo-dom#670). Later entries sit above earlier
    /// ones; a `close()` of an earlier entry does not renumber the later ones,
    /// so "dialog B is in front of dialog A" is provable from this stack alone.
    /// Captured only on live-tree paths that plumb it from the native `Tree`;
    /// static/styled-tree snapshots see an empty stack.
    #[must_use]
    pub fn modal_dialog_stack(&self) -> &[(SourceId, u64)] {
        &self.modal_dialog_stack
    }

    /// The topmost modal dialog in the capture, if any.
    #[must_use]
    pub fn top_modal_dialog(&self) -> Option<SourceId> {
        self.modal_dialog_stack.last().map(|&(id, _)| id)
    }

    pub(crate) fn set_modal_dialog_stack(&mut self, stack: Vec<(SourceId, u64)>) {
        self.modal_dialog_stack = stack;
    }

    /// The host-attested popover top layer with chronology at capture time,
    /// bottom first (miaskiewicz/turbo-dom#670 wave 4). Later entries sit above
    /// earlier ones; a `hidePopover()` of an earlier entry does not renumber
    /// the later ones, so "popover B is in front of popover A" is provable from
    /// this stack alone. Each entry carries its popover kind as a `u8` (0 auto,
    /// 1 manual, 2 hint). Captured only on live-tree paths that plumb it from
    /// the native `Tree`; static/styled-tree snapshots see an empty stack.
    #[must_use]
    pub fn popover_stack(&self) -> &[(SourceId, u64, u8)] {
        &self.popover_stack
    }

    /// The topmost popover in the capture, if any.
    #[must_use]
    pub fn top_popover(&self) -> Option<SourceId> {
        self.popover_stack.last().map(|&(id, _, _)| id)
    }

    pub(crate) fn set_popover_stack(&mut self, stack: Vec<(SourceId, u64, u8)>) {
        self.popover_stack = stack;
    }

    /// The host-attested frame census captured at snapshot time, with the
    /// document's monotonic lifecycle epoch. A browserless/static capture
    /// returns the fresh `FrameCensus::new()` default (root frame only).
    #[must_use]
    pub fn frame_census(&self) -> &std::sync::Arc<turbo_dom::FrameCensus> {
        &self.frame_census
    }

    pub(crate) fn set_frame_census(&mut self, census: std::sync::Arc<turbo_dom::FrameCensus>) {
        self.frame_census = census;
    }

    /// The pure scroll-containment style this source authored
    /// (miaskiewicz/turbo-dom#670): axis-wise overscroll chaining, snap type,
    /// scroll padding / margin and `contain` axes. Absent when the identity
    /// walk exceeded its budget.
    #[must_use]
    pub fn scroll_containment(&self, source: SourceId) -> Option<&ScrollContainment> {
        self.scroll_containment.get(&source)
    }

    /// Global native affine coefficients retain double precision. Native box and
    /// text-selection quads additionally preserve each flat `FloatQuad` boundary;
    /// ordinary inline quads use this accumulated matrix. The legacy fragment
    /// matrix remains available with its original float type.
    #[must_use]
    pub fn native_world_transform(&self, fragment_index: usize) -> Option<[f64; 6]> {
        self.native_transforms.get(fragment_index).copied()
    }

    /// Actual HTML paint/hit scopes retain pixel-snapped origins separately from
    /// layout geometry. Generic snapshots use the layout transform unchanged.
    #[must_use]
    pub fn native_hit_transform(&self, fragment_index: usize) -> Option<[f64; 6]> {
        self.native_hit_transforms.get(fragment_index).copied()
    }

    /// Project only through the actual native descendant chain, excluding the container
    /// and all its ancestors. A singular world prefix loses no local provenance here.
    pub(crate) fn native_quad_relative_to(
        &self,
        fragment: usize,
        container: usize,
    ) -> Option<[Point; 4]> {
        let matrix = self.native_relative_transform(fragment, container)?;
        let quad = geometry::rect_quad(self.fragments.get(fragment)?.rect)
            .map(|point| geometry::transform(point, matrix));
        quad.iter()
            .all(|point| point.x.is_finite() && point.y.is_finite())
            .then_some(quad)
    }

    fn native_relative_transform(&self, mut fragment: usize, container: usize) -> Option<[f64; 6]> {
        self.fragments.get(container)?;
        let mut matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        while fragment != container {
            matrix = geometry::multiply(*self.native_own_transforms.get(fragment)?, matrix);
            fragment = self.fragments.get(fragment)?.parent?;
        }
        matrix
            .iter()
            .all(|value| value.is_finite())
            .then_some(matrix)
    }

    /// SVG shape/nested-viewport identities stay present, but this viewport-only
    /// producer cannot supply their geometry. Absence is never a zero rectangle.
    #[must_use]
    pub fn unsupported_svg_source_geometry(&self, source: SourceId) -> bool {
        self.unsupported_svg_sources.contains(&source)
    }

    pub(crate) fn svg_without_css_box(&self, source: SourceId) -> bool {
        self.svg_without_css_box.contains(&source)
    }

    pub(crate) fn certify_svg_without_css_box(
        &mut self,
        sources: std::collections::BTreeSet<SourceId>,
    ) {
        self.svg_without_css_box = sources;
    }

    /// Why the native HTML inline producer cannot supply this source's geometry: it is
    /// (inside) an ordinary inline construct it does not support (top/bottom/middle
    /// alignment, vertical writing, `sticky`, a displaced block-in-inline split).
    /// The failure is per element: every other source of the snapshot answers
    /// (miaskiewicz/turbo-surf#31). `None` for a supported source.
    #[must_use]
    pub fn unsupported_inline_geometry(&self, source: SourceId) -> Option<&SnapshotError> {
        self.unsupported_inline_sources.get(&source)
    }

    /// Resolve a candidate text source to a real placed cluster edge. The caller
    /// chooses a visible hit-test source; this does not perform DOM hit testing.
    /// Finite invertible affine transforms use actual native paint/hit scopes;
    /// degenerate transforms fail rather than guessing a caret.
    pub fn text_caret_offset_from_point(
        &self,
        source: SourceId,
        point: Point,
    ) -> Result<usize, TextGeometryError> {
        text_carets::offset(self, source, point)
    }

    /// Select one original text source using actual placed shaper cells. Partial
    /// clusters keep their full native cell; no interior caret is interpolated.
    /// Unplaced or unresolved sources fail explicitly instead of returning zeros.
    pub fn text_range_boxes(
        &self,
        source: SourceId,
        start: usize,
        end: usize,
    ) -> Result<Vec<SourceRangeBox>, TextGeometryError> {
        text_ranges::ranges(self, source, start, end)
    }

    pub fn text_original_units(&self, source: SourceId) -> Option<&[u16]> {
        self.original_text_units
            .get(&source)
            .map(std::sync::Arc::as_ref)
    }

    /// Actual glyph advance/font boxes, preserving source ranges and transforms.
    #[must_use]
    pub fn text_cluster_boxes(&self) -> Vec<SourceClusterBox> {
        text_geometry::cluster_boxes(self)
    }
    /// Capture only one source's real cluster boxes without materializing the
    /// rest of the document's glyph geometry. Unknown sources produce no cells.
    #[must_use]
    pub fn text_cluster_boxes_for_source(&self, source: SourceId) -> Vec<SourceClusterBox> {
        text_geometry::source_cluster_boxes(self, source)
    }
    /// Actual per-glyph source metadata; empty for the original box-only API.
    #[must_use]
    pub fn text_runs(&self) -> &[SnapshotTextRun] {
        &self.text_runs
    }
    /// Whether a path or polygon clip cannot be reconstructed by native paint.
    #[must_use]
    pub fn has_unavailable_vector_clips(&self) -> bool {
        self.has_vector_clip
            && self
                .paint_metadata
                .as_ref()
                .is_none_or(|metadata| !metadata.supports_vector_clip_paint())
    }

    pub(crate) fn matches_native_hit_style(
        &self,
        id: SourceId,
        style: &crate::ComputedStyle,
    ) -> bool {
        self.native_hit_style_proofs
            .get(&id)
            .is_some_and(|captured| captured.same_storage(style))
    }

    pub(crate) fn verify_flat_3d_hit_domain(&self) -> Result<(), String> {
        if self.flat_3d_hit_precision_available {
            Ok(())
        } else {
            Err("flat 3D hit precision unavailable".into())
        }
    }

    pub(crate) fn verify_flat_3d_styles(
        &self,
        styles: &crate::cssom_view::scroll::SourceStyles,
    ) -> Result<(), String> {
        if !self.flat_3d_projection {
            return Ok(());
        }
        if self.native_hit_style_proofs.is_empty()
            || !self.native_hit_style_proofs.keys().eq(styles.keys())
        {
            return Err("flat 3D source evidence missing".into());
        }
        // Both maps are built from the same validated SourceIdentity set.
        let paths: std::collections::BTreeMap<_, _> = self
            .native_hit_style_proofs
            .keys()
            .map(|id| {
                let source = &self.sources[self.source_index[id]];
                (source.path.as_slice(), *id)
            })
            .collect();
        for (id, proof) in &self.native_hit_style_proofs {
            let entry = &styles[id];
            let parent = self.flat_source_parent(*id, &paths);
            if !self.matches_flat_source(*id, proof, entry, parent) {
                return Err("flat 3D source context changed".into());
            }
        }
        Ok(())
    }

    fn matches_flat_source(
        &self,
        id: SourceId,
        proof: &ComputedStyle,
        entry: &crate::cssom_view::scroll::SourceStyle,
        parent: Option<SourceId>,
    ) -> bool {
        proof.same_storage(&entry.style)
            && entry.parent == parent
            && entry.tag == self.flat_3d_source_tags[&id]
            && entry.zoom == 1.0
    }

    fn flat_source_parent(
        &self,
        id: SourceId,
        paths: &BTreeMap<&[usize], SourceId>,
    ) -> Option<SourceId> {
        let mut path = self.sources[self.source_index[&id]].path.as_slice();
        loop {
            let (_, ancestor) = path.split_last()?;
            path = ancestor;
            if let Some(parent) = paths.get(path) {
                return Some(*parent);
            }
        }
    }

    /// Mapped native text before whitespace collapse; empty for box-only snapshots.
    #[must_use]
    pub fn text_sources(&self) -> &[SnapshotTextSource] {
        &self.text_sources
    }
    #[must_use]
    pub fn galley(&self) -> &Fragment {
        &self.galley
    }
    /// An owned view of the native paint tree for this single snapshot.
    /// It does not provide frame capture, visibility, or browser-parity evidence.
    #[must_use]
    pub fn paint_stack(&self) -> PaintStack {
        paint_stack::capture(&self.galley)
    }

    /// Context-owned back-to-front order, separate from fragment ancestry.
    #[must_use]
    pub fn paint_order(&self) -> &[usize] {
        &self.paint_order
    }

    #[must_use]
    pub fn fragments(&self) -> &[SnapshotFragment] {
        &self.fragments
    }
    #[must_use]
    pub fn sources(&self) -> &[SnapshotSource] {
        &self.sources
    }
    #[must_use]
    pub fn viewport(&self) -> (f32, f32) {
        self.viewport
    }
    #[must_use]
    pub fn source(&self, id: SourceId) -> Option<&SnapshotSource> {
        self.source_index.get(&id).map(|&i| &self.sources[i])
    }

    /// Effective `inert` / `disabled` state for the given captured source.
    ///
    /// Returns [`Interactivity::Interactive`] when the source is unknown or
    /// when it is neither inert nor disabled. The rules mirror HTML's
    /// attribute-level propagation: `inert` propagates to descendants, a modal
    /// `<dialog>` in the top layer inerts every non-top-layer source, and
    /// `disabled` on `<fieldset>` propagates to form-associated descendants
    /// except those in the fieldset's first `<legend>` child. The seam does
    /// no focus or hit-test work; use [`Self::source`] for the matching
    /// identity record.
    #[must_use]
    pub fn interactivity(&self, id: SourceId) -> Interactivity {
        self.interactivity
            .get(&id)
            .copied()
            .unwrap_or(Interactivity::Interactive)
    }

    /// Non-`Interactive` captured sources, in source-id order.
    pub fn non_interactive_sources(
        &self,
    ) -> impl Iterator<Item = (SourceId, Interactivity)> + '_ {
        self.interactivity
            .iter()
            .map(|(id, state)| (*id, *state))
    }

    /// Chrome 158 sequential focus navigation order over the captured
    /// sources, as a slice of [`SourceId`]s.
    ///
    /// The vec reports what a keyboard-driven Tab/Shift-Tab walk would land
    /// on under Chrome's `FocusController`: positive-tabindex sources first
    /// (sorted by ascending `tabindex` then by document order), then
    /// naturally-focusable or `tabindex="0"` sources in document order.
    /// `tabindex="-1"` elements are excluded (they remain reachable only
    /// via scripted `.focus()`), as are elements the engine reports as
    /// `Inert` or `Disabled` through [`Self::interactivity`], and
    /// `<input type="hidden">`. See [`tab_order`](self::tab_order) for the
    /// full rule set (miaskiewicz/turbo-dom#670).
    #[must_use]
    pub fn tab_order(&self) -> &[SourceId] {
        &self.tab_order
    }

    /// Focus stop the user would land on if they pressed `Tab` while
    /// `from` is the current focus. Wraps around to the first stop at the
    /// end of the list; returns `None` when `from` is not one of the
    /// captured focusable sources or the list is empty.
    #[must_use]
    pub fn next_focusable(&self, from: SourceId) -> Option<SourceId> {
        tab_order::next_after(&self.tab_order, from)
    }

    /// Focus stop the user would land on if they pressed `Shift+Tab` while
    /// `from` is the current focus. Wraps to the last stop at the start of
    /// the list; returns `None` under the same conditions as
    /// [`Self::next_focusable`].
    #[must_use]
    pub fn prev_focusable(&self, from: SourceId) -> Option<SourceId> {
        tab_order::prev_before(&self.tab_order, from)
    }

    /// Effective `aria-hidden` state for the given captured source.
    ///
    /// Returns [`AriaHidden::Visible`] when the source is unknown or when no
    /// element in the nearest-ancestor-or-self chain carries
    /// `aria-hidden="true"`. `aria-hidden="false"` on any element reinstates
    /// its subtree (acts as a reset for closer descendants, per the DOM-level
    /// ARIA rule); Chrome's accessibility tree is stricter (once an ancestor
    /// hides the subtree it stays hidden in `getFullAXTree`), so the matching
    /// Chrome 158 fixture records both the DOM-derived state (this seam) and
    /// the AX observation side by side.
    #[must_use]
    pub fn aria_hidden_from(&self, id: SourceId) -> AriaHidden {
        self.aria_hidden
            .get(&id)
            .copied()
            .unwrap_or(AriaHidden::Visible)
    }

    /// Non-`Visible` aria-hidden sources, in source-id order.
    pub fn aria_hidden_sources(
        &self,
    ) -> impl Iterator<Item = (SourceId, AriaHidden)> + '_ {
        self.aria_hidden.iter().map(|(id, state)| (*id, *state))
    }

    /// Effective `aria-disabled` state for the given captured source.
    ///
    /// Returns [`AriaDisabled::Enabled`] when the source is unknown or when
    /// no element in the nearest-ancestor-or-self chain carries
    /// `aria-disabled="true"`. `aria-disabled="false"` on any element
    /// reinstates its subtree (acts as a reset for closer descendants, per
    /// the DOM-level ARIA rule). Unlike [`Self::aria_hidden_from`] this does
    /// not remove descendants from the accessibility tree; it reports the
    /// DOM-derived disabled propagation only. The native HTML `disabled`
    /// attribute is a separate seam
    /// (see [`Self::interactivity`] / [`DisabledReason`]).
    #[must_use]
    pub fn aria_disabled_from(&self, id: SourceId) -> AriaDisabled {
        self.aria_disabled
            .get(&id)
            .copied()
            .unwrap_or(AriaDisabled::Enabled)
    }

    /// Non-`Enabled` aria-disabled sources, in source-id order.
    pub fn aria_disabled_sources(
        &self,
    ) -> impl Iterator<Item = (SourceId, AriaDisabled)> + '_ {
        self.aria_disabled.iter().map(|(id, state)| (*id, *state))
    }
}

/// Style the actual borrowed tree (a turbo-dom [`StyleInput`]), preserving its forest
/// and child paths (the [`SourceIdentity`] paths index the styled forest). The cascade
/// must already include the caller's live stylesheet and viewport state.
pub fn snapshot_live_tree(
    input: &StyleInput<'_>,
    identities: &[SourceIdentity],
    cascade: &Cascade,
    inputs: &SnapshotInputs,
    diags: &mut Diagnostics,
) -> Result<LayoutSnapshot, SnapshotError> {
    validate_viewport(inputs)?;
    crate::style::set_layout_viewport(inputs.width, inputs.height);
    let styled = crate::style_input(input, cascade, &StyleOptions::default());
    snapshot_styled_tree(&styled, identities, inputs, diags)
}

/// Capture an already styled live tree. All fragments are produced from one
/// box tree; there is no second allocation-order reconstruction for identity.
pub fn snapshot_styled_tree(
    styled: &[StyledNode],
    identities: &[SourceIdentity],
    inputs: &SnapshotInputs,
    diags: &mut Diagnostics,
) -> Result<LayoutSnapshot, SnapshotError> {
    capture_styled(styled, identities, inputs, diags, None).map(|(snapshot, _)| snapshot)
}

/// Failures specific to optional text provenance do not change the original API.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TextSnapshotError {
    #[error(transparent)]
    Snapshot(#[from] SnapshotError),
    #[error("native text provenance exceeds its source-byte, glyph or layout-ID budget")]
    Budget,
    #[error("native text provenance contains unrepresentable geometry")]
    NonFiniteGeometry,
}

fn checked_text_capture(
    snapshot: LayoutSnapshot,
    exceeded: bool,
) -> Result<LayoutSnapshot, TextSnapshotError> {
    if exceeded {
        Err(TextSnapshotError::Budget)
    } else if !text_finite::valid(&snapshot) {
        Err(TextSnapshotError::NonFiniteGeometry)
    } else {
        Ok(snapshot)
    }
}

/// Capture real shaping clusters/UTF-16 offsets alongside native source fragments.
/// This API keeps original Fragment/GlyphRun output types and the PDF path intact.
pub fn snapshot_styled_tree_with_text(
    styled: &[StyledNode],
    identities: &[SourceIdentity],
    inputs: &SnapshotInputs,
    diags: &mut Diagnostics,
) -> Result<LayoutSnapshot, TextSnapshotError> {
    validate_viewport(inputs)?;
    text::validate_source_budget(styled)?;
    let (snapshot, exceeded) = capture_styled(styled, identities, inputs, diags, Some(false))?;
    checked_text_capture(snapshot, exceeded)
}

/// Style a borrowed live forest and capture actual native glyph source metadata.
pub fn snapshot_live_tree_with_text(
    input: &StyleInput<'_>,
    identities: &[SourceIdentity],
    cascade: &Cascade,
    inputs: &SnapshotInputs,
    diags: &mut Diagnostics,
) -> Result<LayoutSnapshot, TextSnapshotError> {
    validate_viewport(inputs)?;
    crate::style::set_layout_viewport(inputs.width, inputs.height);
    let styled = crate::style_input(input, cascade, &StyleOptions::default());
    snapshot_styled_tree_with_text(&styled, identities, inputs, diags)
}

/// Continuous HTML text layout with rounded native font metrics and real source
/// clusters. The original box-only/PDF and generic source APIs keep their policy.
pub fn snapshot_html_styled_tree_with_text(
    styled: &[StyledNode],
    identities: &[SourceIdentity],
    inputs: &SnapshotInputs,
    diags: &mut Diagnostics,
) -> Result<LayoutSnapshot, TextSnapshotError> {
    validate_native_viewport(inputs)?;
    text::validate_source_budget(styled)?;
    let (snapshot, exceeded) = capture_styled(styled, identities, inputs, diags, Some(true))?;
    checked_text_capture(snapshot, exceeded)
}

/// Capture continuous HTML layout plus immutable paint-source/effect evidence.
/// This additive route scans the complete styled forest. Ordinary geometry-only
/// snapshots retain no paint proof and pay no metadata capture cost.
pub fn snapshot_html_styled_tree_with_paint(
    styled: &[StyledNode],
    identities: &[SourceIdentity],
    inputs: &SnapshotInputs,
    diags: &mut Diagnostics,
) -> Result<LayoutSnapshot, TextSnapshotError> {
    let mut snapshot = snapshot_html_styled_tree_with_text(styled, identities, inputs, diags)?;
    snapshot.capture_paint_metadata(styled, identities, inputs.width);
    Ok(snapshot)
}

impl LayoutSnapshot {
    pub(crate) fn capture_paint_metadata(
        &mut self,
        styled: &[StyledNode],
        identities: &[SourceIdentity],
        width: f32,
    ) {
        let mut metadata = paint_metadata::capture(styled, identities, width);
        let owners = self
            .fragments
            .iter()
            .map(|fragment| {
                (
                    fragment.layout_node_id,
                    fragment
                        .source_id
                        .or_else(|| fragment.source_ancestors.last().copied()),
                )
            })
            .collect();
        let direct_owners = self
            .fragments
            .iter()
            .filter(|fragment| fragment.kind == GeometryKind::BorderBox)
            .filter_map(|fragment| {
                fragment
                    .source_id
                    .map(|source| (fragment.layout_node_id, source))
            })
            .collect();
        metadata.remap(&self.galley, &owners, &direct_owners);
        self.paint_metadata = Some(metadata);
    }
}

/// Style a live forest using the continuous HTML text geometry policy.
pub fn snapshot_html_live_tree_with_text(
    input: &StyleInput<'_>,
    identities: &[SourceIdentity],
    cascade: &Cascade,
    inputs: &SnapshotInputs,
    diags: &mut Diagnostics,
) -> Result<LayoutSnapshot, TextSnapshotError> {
    validate_native_viewport(inputs)?;
    crate::style::set_layout_viewport(inputs.width, inputs.height);
    let styled = crate::style_input(input, cascade, &StyleOptions::default());
    snapshot_html_styled_tree_with_text(&styled, identities, inputs, diags)
}

/// Capture genuine outer-SVG viewport boxes and native HTML text. The caller
/// declares identities whose native namespace is SVG; all descendant identities
/// remain present but their SVG geometry is explicitly unsupported.
pub fn snapshot_html_styled_tree_with_svg_viewports(
    styled: &[StyledNode],
    identities: &[SourceIdentity],
    viewports: &[SourceId],
    layout_scale: f32,
    inputs: &SnapshotInputs,
    diags: &mut Diagnostics,
) -> Result<LayoutSnapshot, SvgSnapshotError> {
    validate_native_viewport(inputs)?;
    text::validate_source_budget(styled)?;
    let plan = svg_viewports::prepare(styled, identities, viewports, layout_scale)?;
    let (snapshot, exceeded) = capture_styled_with_plan(
        styled,
        identities,
        inputs,
        diags,
        Some(true),
        Some(plan),
        (&[], false, false, None),
    )?;
    checked_svg_capture(snapshot, exceeded)
}

/// Capture native original-unit text using the same live HTML/SVG placement seam.
pub fn snapshot_html_styled_tree_with_native_text(
    styled: &[StyledNode],
    identities: &[SourceIdentity],
    options: &NativeTextOptions<'_>,
    inputs: &SnapshotInputs,
    diags: &mut Diagnostics,
) -> Result<LayoutSnapshot, SvgSnapshotError> {
    snapshot_html_styled_tree_with_native_text_evidence(
        styled,
        identities,
        options,
        inputs,
        diags,
        (false, false, None),
    )
}

pub(crate) fn snapshot_html_styled_tree_with_native_text_evidence(
    styled: &[StyledNode],
    identities: &[SourceIdentity],
    options: &NativeTextOptions<'_>,
    inputs: &SnapshotInputs,
    diags: &mut Diagnostics,
    (no_generated_content, grid_live_evidence, flex_allocation_witness): (
        bool,
        bool,
        Option<std::sync::Arc<crate::live::flex_witness::Witness>>,
    ),
) -> Result<LayoutSnapshot, SvgSnapshotError> {
    validate_native_viewport(inputs)?;
    text::validate_source_budget(styled)?;
    let plan = svg_viewports::prepare(
        styled,
        identities,
        options.svg_viewports,
        options.layout_scale,
    )?;
    let (snapshot, exceeded) = capture_styled_with_plan(
        styled,
        identities,
        inputs,
        diags,
        Some(true),
        Some(plan),
        (
            options.original_text,
            no_generated_content,
            grid_live_evidence,
            flex_allocation_witness,
        ),
    )?;
    checked_svg_capture(snapshot, exceeded)
}

pub fn snapshot_html_live_tree_with_native_text(
    input: &StyleInput<'_>,
    identities: &[SourceIdentity],
    cascade: &Cascade,
    options: &NativeTextOptions<'_>,
    inputs: &SnapshotInputs,
    diags: &mut Diagnostics,
) -> Result<LayoutSnapshot, SvgSnapshotError> {
    validate_native_viewport(inputs)?;
    crate::style::set_layout_viewport(inputs.width, inputs.height);
    let styled = crate::style_input(input, cascade, &StyleOptions::default());
    snapshot_html_styled_tree_with_native_text(&styled, identities, options, inputs, diags)
}

fn checked_svg_capture(
    snapshot: LayoutSnapshot,
    exceeded: bool,
) -> Result<LayoutSnapshot, SvgSnapshotError> {
    checked_text_capture(snapshot, exceeded).map_err(Into::into)
}

/// Style the complete caller-owned forest without rewriting/removing SVG nodes.
pub fn snapshot_html_live_tree_with_svg_viewports(
    input: &StyleInput<'_>,
    identities: &[SourceIdentity],
    viewports: &[SourceId],
    layout_scale: f32,
    cascade: &Cascade,
    inputs: &SnapshotInputs,
    diags: &mut Diagnostics,
) -> Result<LayoutSnapshot, SvgSnapshotError> {
    validate_native_viewport(inputs)?;
    crate::style::set_layout_viewport(inputs.width, inputs.height);
    let styled = crate::style_input(input, cascade, &StyleOptions::default());
    snapshot_html_styled_tree_with_svg_viewports(
        &styled,
        identities,
        viewports,
        layout_scale,
        inputs,
        diags,
    )
}

fn capture_styled(
    styled: &[StyledNode],
    identities: &[SourceIdentity],
    inputs: &SnapshotInputs,
    diags: &mut Diagnostics,
    html_text_metrics: Option<bool>,
) -> Result<(LayoutSnapshot, bool), SnapshotError> {
    capture_styled_with_plan(
        styled,
        identities,
        inputs,
        diags,
        html_text_metrics,
        None,
        (&[], false, false, None),
    )
}

/// The sources inside each element the native HTML inline producer does not support
/// (with the element's reason), for its per-element geometry failure.
fn unsupported_inline_sources(
    styled: &[StyledNode],
    sources: &sources::BuildSources,
    html_text_metrics: Option<bool>,
) -> BTreeMap<SourceId, SnapshotError> {
    let mut out = BTreeMap::new();
    if html_text_metrics != Some(true) {
        return out;
    }
    for (element, error) in crate::layout::inline_boxes::unsupported(styled) {
        for id in sources.subtree_sources(element) {
            out.entry(id).or_insert_with(|| error.clone());
        }
    }
    out
}
fn validate_capture_viewport(
    inputs: &SnapshotInputs,
    html: Option<bool>,
) -> Result<(), SnapshotError> {
    if html == Some(true) {
        validate_native_viewport(inputs)
    } else {
        validate_viewport(inputs)
    }
}

// Hit boxes use signed 26.6 offsets, extents and ends. Geometry keeps its range.
fn flat_hit_bounds_available(fragments: &[SnapshotFragment], transforms: &[[f64; 6]]) -> bool {
    fragments.iter().all(|fragment| {
        if fragment.rect.width <= 0.0 || fragment.rect.height <= 0.0 {
            return true;
        }
        // geometry::collect supplies a matching world frame for every fragment.
        let [a, b, c, d, e, f] = transforms[fragment.index];
        let quad = geometry::rect_quad(fragment.rect).map(|p| {
            let (x, y) = (f64::from(p.x), f64::from(p.y));
            [a * x + c * y + e, b * x + d * y + f]
        });
        [0, 1].into_iter().all(|axis| {
            let units = quad.map(|p| p[axis] * 64.0);
            let starts = units.map(f64::floor);
            let ends = units.map(f64::ceil);
            let signed = f64::from(i32::MIN)..=f64::from(i32::MAX);
            // Ordered finite bounds reject NaN/Inf; never cast or saturate.
            if !(starts.iter().all(|n| signed.contains(n))
                && ends.iter().all(|n| signed.contains(n)))
            {
                return false;
            }
            let start = starts.into_iter().fold(f64::INFINITY, f64::min);
            let end = ends.into_iter().fold(f64::NEG_INFINITY, f64::max);
            (0.0..=f64::from(i32::MAX)).contains(&(end - start))
        })
    })
}

// Bounded identity evidence for the narrow native cubic-hit path.
#[derive(Default)]
struct NativeHitProofs {
    styles: BTreeMap<SourceId, ComputedStyle>,
    tags: BTreeMap<SourceId, String>,
}

fn native_hit_style_proofs(
    styled: &[StyledNode],
    identities: &[SourceIdentity],
    capture_tags: bool,
) -> NativeHitProofs {
    fn walk(
        nodes: &[StyledNode],
        path: &mut Vec<usize>,
        ids: &BTreeMap<&[usize], SourceId>,
        out: &mut NativeHitProofs,
        count: &mut usize,
        capture_tags: bool,
    ) -> bool {
        if path.len() > 64 {
            // tarpaulin::unreachable: identity paths are capped at 64 before recursion
            return false;
        }
        for (index, node) in nodes.iter().enumerate() {
            *count += 1;
            if *count > 4096 {
                return false;
            }
            path.push(index);
            if let StyledNode::Element(element) = node {
                let Some(&id) = ids.get(path.as_slice()) else {
                    return false;
                };
                out.styles.insert(id, element.style.clone());
                if capture_tags {
                    let tag = match &element.tag {
                        crate::Tag::Html(tag) => tag.clone(),
                        crate::Tag::Marker(_) => String::new(),
                    };
                    out.tags.insert(id, tag);
                }
                if !walk(&element.children, path, ids, out, count, capture_tags) {
                    return false;
                }
            }
            path.pop();
        }
        true
    }
    if identities.len() > 4096
        || identities
            .iter()
            .try_fold(0usize, |n, identity| {
                (identity.path.len() <= 64)
                    .then(|| n.checked_add(identity.path.len()))
                    .flatten()
            })
            .is_none_or(|n| n > 65_536)
    {
        return NativeHitProofs::default();
    }
    let ids = identities
        .iter()
        .map(|identity| (identity.path.as_slice(), identity.id))
        .collect();
    let mut out = NativeHitProofs::default();
    if !walk(
        styled,
        &mut Vec::new(),
        &ids,
        &mut out,
        &mut 0,
        capture_tags,
    ) {
        out.styles.clear();
        out.tags.clear();
    }
    out
}

struct NativeBoxContextInfo {
    flags: u16,
    z_index_style: LayerNativeZIndexStyle,
    z_index_applies: bool,
    visibility: LayerNativeVisibility,
    top_layer: Option<crate::layout::boxgen::NativeTopLayerBox>,
}

fn native_visibility(style: &ComputedStyle) -> LayerNativeVisibility {
    match style
        .get("visibility")
        .map(|value| value.trim_matches([' ', '\t', '\n', '\r', '\u{c}']))
    {
        None => LayerNativeVisibility::DefaultVisible,
        Some(value) if value.eq_ignore_ascii_case("visible") => LayerNativeVisibility::Visible,
        Some(value) if value.eq_ignore_ascii_case("hidden") => LayerNativeVisibility::Hidden,
        Some(value) if value.eq_ignore_ascii_case("collapse") => LayerNativeVisibility::Collapse,
        Some(_) => LayerNativeVisibility::Other,
    }
}

// Preserve the exact post-boxgen styles that feed the native context predicate.
// A missing/ambiguous/over-budget tree leaves detailed reasons unavailable.
fn native_context_reasons(
    root: &crate::layout::boxgen::LayoutBox,
) -> BTreeMap<u32, NativeBoxContextInfo> {
    use crate::layout::boxgen::BoxKind;
    let mut out = BTreeMap::new();
    let mut pending = vec![(root, false)];
    let mut visited = 0usize;
    while let Some((node, parent_is_flex_or_grid)) = pending.pop() {
        visited += 1;
        if visited > 10_000 {
            return BTreeMap::new();
        }
        let position = crate::layout::value::position_of(&node.style);
        let flags = crate::layout::paint::style_context_reasons(&node.style, position)
            | if position == crate::layout::value::Position::Static {
                0
            } else {
                1 << 12
            };
        let z_index_style = match node.style.get("z-index") {
            None => LayerNativeZIndexStyle::Absent,
            Some(value) if value.len() <= 128 => LayerNativeZIndexStyle::Value(value.to_owned()),
            Some(_) => LayerNativeZIndexStyle::OmittedTooLong,
        };
        let visibility = native_visibility(&node.style);
        let z_index_applies =
            position != crate::layout::value::Position::Static || parent_is_flex_or_grid;
        if out
            .insert(
                node.node_id.0,
                NativeBoxContextInfo {
                    flags,
                    z_index_style,
                    z_index_applies,
                    visibility,
                    top_layer: node.native_top_layer,
                },
            )
            .is_some()
        {
            return BTreeMap::new();
        }
        if let BoxKind::Block(children)
        | BoxKind::Flex(children)
        | BoxKind::Grid(children)
        | BoxKind::Table(children) = &node.kind
        {
            if children.len() > 10_000usize.saturating_sub(visited + pending.len()) {
                return BTreeMap::new();
            }
            let flex_or_grid = matches!(&node.kind, BoxKind::Flex(_) | BoxKind::Grid(_));
            pending.extend(children.iter().map(|child| (child, flex_or_grid)));
        }
    }
    out
}

fn prepare_auto_keys(
    styled: &[StyledNode],
    build_sources: &mut sources::BuildSources,
    grid_owner_evidence: &BTreeMap<SourceId, WillChangeCertificate>,
    no_generated_content: bool,
    grid_live_evidence: bool,
) {
    if no_generated_content {
        fixed_containing::auto_refinement_keys(styled, &mut build_sources.auto_refinement_keys);
    }
    if no_generated_content && grid_live_evidence {
        let accepted: std::collections::HashSet<_> = grid_owner_evidence
            .values()
            .filter(|certificate| {
                certificate.chain.last().is_some_and(|(_, style)| {
                    style
                        .get("position")
                        .is_some_and(|value| value.trim() == "fixed")
                })
            })
            .flat_map(|certificate| {
                certificate
                    .siblings
                    .iter()
                    .map(|(id, parent, _)| (*id, *parent))
            })
            .collect();
        let mut keys = std::collections::HashMap::new();
        fixed_containing::auto_min_keys(styled, build_sources, &accepted, &mut keys);
        build_sources.auto_min_keys = keys;
    }
}

fn layout_capture_tree(
    tree: &crate::layout::boxgen::LayoutBox,
    inputs: &SnapshotInputs,
    diags: &mut Diagnostics,
    policy: block::TextLayoutPolicy,
    refinements: &std::collections::HashSet<NodeId>,
) -> Result<block::LiveLayout, SnapshotError> {
    let flat = policy.flat_3d_enabled;
    let output = if refinements.is_empty() {
        block::layout_tree_live(
            tree,
            (inputs.width, inputs.height),
            inputs.fonts,
            inputs.images,
            diags,
            policy,
        )
    } else {
        block::layout_tree_live_refined(
            tree,
            (inputs.width, inputs.height),
            inputs.fonts,
            inputs.images,
            diags,
            policy,
            refinements,
        )
        .ok_or(SnapshotError::UnsupportedFixedContainingBlock)?
    };
    if flat && !block::flat_projection_available(tree, &output.3) {
        return Err(SnapshotError::UnsupportedFixedContainingBlock);
    }
    Ok(output)
}

fn capture_styled_with_plan(
    styled: &[StyledNode],
    identities: &[SourceIdentity],
    inputs: &SnapshotInputs,
    diags: &mut Diagnostics,
    html_text_metrics: Option<bool>,
    plan: Option<svg_viewports::Plan>,
    (original_text, no_generated_content, grid_live_evidence, flex_allocation_witness): (
        &[SourceTextUnits<'_>],
        bool,
        bool,
        Option<std::sync::Arc<crate::live::flex_witness::Witness>>,
    ),
) -> Result<(LayoutSnapshot, bool), SnapshotError> {
    validate_capture_viewport(inputs, html_text_metrics)?;
    if crate::style::has_variable_failure(styled) {
        return Err(SnapshotError::VariableComputation);
    }
    crate::style::set_layout_viewport(inputs.width, inputs.height);
    let fixed_containing::ValidationEvidence {
        planar_live_enabled,
        will_change_owners,
        grid_owner_evidence,
        flat_3d_projection,
        unavailable_3d_paint,
    } = fixed_containing::validate(
        styled,
        identities,
        false,
        no_generated_content,
        grid_live_evidence,
    )?;
    let grid_owner_evidence = grid_owner_evidence.unwrap_or_default();
    let will_change_owner_enabled = will_change_owners.is_some();
    let will_change_owners = will_change_owners.unwrap_or_default();
    let (mut build_sources, mut sources) = sources::prepare(
        styled,
        identities,
        html_text_metrics.is_some(),
        html_text_metrics == Some(true),
    )?;
    build_sources.inline_borders = html_text_metrics == Some(true);
    prepare_auto_keys(
        styled,
        &mut build_sources,
        &grid_owner_evidence,
        no_generated_content,
        grid_live_evidence,
    );
    let unsupported_inline_sources =
        unsupported_inline_sources(styled, &build_sources, html_text_metrics);
    let focus_rings = focus_ring::capture(styled, &build_sources);
    let (font_layout_scale, unsupported_svg_sources) = apply_native_plan(&mut build_sources, plan);
    let text_sources = std::mem::take(&mut build_sources.text_sources);
    let original_text_units = text_units::prepare(&text_sources, original_text)?;
    let (tree, mut records, next_id, auto_refinement_nodes, auto_min_nodes) =
        boxgen::build_sourced_tree(styled, build_sources);
    let native_context_reasons = native_context_reasons(&tree);
    let native_units =
        text_units::native_nodes(&records, &original_text_units, !original_text.is_empty());
    let policy = block::TextLayoutPolicy {
        flex_allocation_witness,
        no_generated_content,
        planar_live_enabled,
        flat_3d_enabled: flat_3d_projection,
        will_change_owner_enabled,
        auto_min_nodes,
        start: html_text_metrics.map(|html| (next_id, html, font_layout_scale)),
        original_units: native_units,
    };
    let (galley, metrics, text, transforms, sticky) =
        layout_capture_tree(&tree, inputs, diags, policy, &auto_refinement_nodes)?;
    text::alias_sources(text.as_ref(), &mut records);
    let collapsed_text_sources = text
        .as_ref()
        .into_iter()
        .flat_map(|capture| capture.collapsed_sources.iter())
        .filter_map(|node| records.get(node).and_then(|record| record.id))
        .collect();
    let (fragments, native_transforms, native_hit_transforms, native_own_transforms) =
        geometry::collect(&galley, &records, &metrics, &transforms, font_layout_scale);
    let range_projection =
        range_projection::collect(&fragments, &transforms, font_layout_scale.is_some());
    let source_index = sources.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
    let list_markers = sources::list_markers(&fragments, &records);
    // Today only `::marker` fragments are emitted, so the generated-content
    // origin map is a superset-safe copy of the marker owners (miaskiewicz/
    // turbo-dom#670). `::before` and `::after` will insert here when they land.
    let generated_origin: BTreeMap<usize, SourceId> = list_markers.clone();
    let sticky = sticky
        .into_iter()
        .filter_map(|(node, constraint)| Some((records.get(&node)?.id?, (node, constraint))))
        .collect();
    sources::index_fragments(&mut sources, &source_index, &fragments, &records);
    let exceeded = text.as_ref().is_some_and(|text| text.exceeded);
    let text_runs = text.map_or_else(Vec::new, |text| text.collect(&galley, &fragments));
    let paint_order = geometry::paint_order(&galley);
    let has_vector_clip = has_native_vector_clip(styled);
    let hit_proofs = native_hit_style_proofs(styled, identities, flat_3d_projection);
    let flat_3d_hit_precision_available =
        !flat_3d_projection || flat_hit_bounds_available(&fragments, &native_hit_transforms);
    let mut snapshot = LayoutSnapshot {
        will_change_owners,
        grid_owner_evidence,
        paint_metadata: None,
        has_vector_clip,
        native_hit_style_proofs: hit_proofs.styles,
        flat_3d_source_tags: hit_proofs.tags,
        flat_3d_projection,
        flat_3d_hit_precision_available,
        unavailable_3d_paint,
        native_context_reasons,
        galley,
        fragments,
        paint_order,
        native_transforms,
        native_hit_transforms,
        native_own_transforms,
        range_projection,
        sources,
        source_index,
        viewport: (inputs.width, inputs.height),
        text_runs,
        text_sources,
        original_text_units,
        collapsed_text_sources,
        html_layout_scale: font_layout_scale,
        unsupported_svg_sources,
        svg_without_css_box: std::collections::BTreeSet::new(),
        svg_text_simple: BTreeMap::new(),
        svg_ctm: BTreeMap::new(),
        svg_animated_lengths: BTreeMap::new(),
        svg_path_length: BTreeMap::new(),
        svg_pattern_transform: BTreeMap::new(),
        svg_baseline_shift: BTreeMap::new(),
        svg_foreign_object: BTreeMap::new(),
        svg_filter_pass: BTreeMap::new(),
        svg_filter_pass_rejection: BTreeMap::new(),
        svg_text_anchor: BTreeMap::new(),
        svg_smil: crate::live::svg_smil::Animations::default(),
        svg_gradients: BTreeMap::new(),
        unsupported_inline_sources,
        list_markers,
        generated_origin,
        sticky,
        modal_dialog_stack: Vec::new(),
        popover_stack: Vec::new(),
        frame_census: std::sync::Arc::new(turbo_dom::FrameCensus::new()),
        interactivity: interactivity::capture(styled, identities),
        tab_order: Vec::new(),
        aria_hidden: aria::capture(styled, identities),
        aria_disabled: aria_disabled::capture(styled, identities),
        scroll_containment: scroll_restriction::collect(styled, identities),
        focus_rings,
    };
    // tab_order depends on the finalized interactivity map, so it is filled
    // after the snapshot is constructed.
    snapshot.tab_order = tab_order::capture(styled, identities, &snapshot.interactivity);
    range_projection::place_boxes(&mut snapshot);
    validate_fixed_snapshot(styled, &snapshot)?;
    Ok((snapshot, exceeded))
}

fn validate_fixed_snapshot(
    styled: &[StyledNode],
    snapshot: &LayoutSnapshot,
) -> Result<(), SnapshotError> {
    if fixed_containing::contains_transformed_fixed(styled, false) && !text_finite::valid(snapshot)
    {
        return Err(SnapshotError::UnsupportedFixedContainingBlock);
    }
    Ok(())
}

fn has_native_vector_clip(styled: &[StyledNode]) -> bool {
    let mut pending: Vec<&StyledNode> = styled.iter().collect();
    let mut has_vector_clip = false;
    while let Some(node) = pending.pop() {
        if let StyledNode::Element(element) = node {
            has_vector_clip |= crate::layout::value::has_vector_clip(&element.style);
            pending.extend(&element.children);
        }
    }
    has_vector_clip
}

fn apply_native_plan(
    sources: &mut sources::BuildSources,
    plan: Option<svg_viewports::Plan>,
) -> (Option<f32>, std::collections::BTreeSet<SourceId>) {
    match plan {
        Some(plan) => {
            sources.svg_viewports = plan.keys;
            sources.svg_layout_scale = plan.layout_scale;
            (Some(plan.layout_scale), plan.unsupported)
        }
        None => (None, std::collections::BTreeSet::default()),
    }
}

fn validate_native_viewport(inputs: &SnapshotInputs) -> Result<(), SnapshotError> {
    for value in [inputs.width, inputs.height] {
        if !value.is_finite() || value < 0.0 {
            return Err(SnapshotError::InvalidNativeViewport);
        }
    }
    Ok(())
}

fn validate_viewport(inputs: &SnapshotInputs) -> Result<(), SnapshotError> {
    for value in [inputs.width, inputs.height] {
        if !value.is_finite() || value <= 0.0 {
            return Err(SnapshotError::InvalidViewport);
        }
    }
    Ok(())
}

#[cfg(test)]
mod text_budget_contracts {
    #[test]
    fn native_layout_identity_exhaustion_cannot_publish_partial_text_capture() {
        use super::*;

        use crate::test_support::literal::{tree, Node};
        use crate::{build_cascade, Diagnostics, FontRegistry, ImageCtx, NoImages};
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        let nodes = [Node::Text("ab".into())];
        let snapshot = snapshot_html_live_tree_with_text(
            &tree(&nodes).input(),
            &[],
            &build_cascade("", "", crate::style::TokenSet::default()),
            &SnapshotInputs {
                width: 80.0,
                height: 40.0,
                fonts: &fonts,
                images: &images,
            },
            &mut Diagnostics::default(),
        )
        .unwrap();
        let run = &snapshot.text_runs()[0];
        let mut capture = text::TextCapture::new(u32::MAX);
        capture.record(
            snapshot.fragments()[run.fragment_index].layout_node_id,
            &[run.glyphs[0].source],
            run.font_box,
        );
        assert!(capture.exceeded);
        assert!(matches!(
            checked_text_capture(snapshot, capture.exceeded),
            Err(TextSnapshotError::Budget)
        ));
    }
}

#[cfg(test)]
mod focused_context_budget_tests {
    use super::*;

    #[test]
    fn focused_context_inventory_discards_over_budget_real_boxes() {
        let leaf = StyledNode::Element(crate::style::StyledElement {
            tag: crate::Tag::Html("div".into()),
            attrs: vec![],
            style: crate::ComputedStyle::from_pairs([("display", "block")]),
            children: vec![],
            source: None,
        });
        for (children, allowed) in [(9_999, true), (10_000, false)] {
            let root = crate::layout::boxgen::build_box_tree(&vec![leaf.clone(); children]);
            let context = native_context_reasons(&root);
            assert_eq!(context.is_empty(), !allowed, "{children}");
            if allowed {
                assert_eq!(context.len(), 10_000);
            }
        }
    }
}

#[cfg(test)]
#[path = "native_hit_public_input_gap_tests.rs"]
mod native_hit_public_input_gap_tests;

#[cfg(test)]
mod final_flat_3d_real_source_gap_tests {
    use super::*;

    fn identities(nodes: &[StyledNode], path: &mut Vec<usize>, out: &mut Vec<SourceIdentity>) {
        for (index, node) in nodes.iter().enumerate() {
            path.push(index);
            let source = match node {
                StyledNode::Element(element) => element.source,
                StyledNode::Text(text) => text.source,
            };
            if let Some(source) = source {
                out.push(SourceIdentity {
                    id: SourceId(u64::from(source.raw())),
                    path: path.clone(),
                });
            }
            if let StyledNode::Element(element) = node {
                identities(&element.children, path, out);
            }
            path.pop();
        }
    }

    #[test]
    fn affine_flat_3d_optional_hidden_identity_retains_explicit_missing_proof_error() {
        let tree = turbo_dom::Tree::parse("<body><div id=owner></div><div id=hidden></div></body>");
        let input = crate::style::StyleInput {
            view: crate::style::TreeView::new(&tree),
            roots: crate::style::Roots::Document,
        };
        let cascade = crate::build_cascade("", "html,body{display:block;margin:0}head{display:none}#owner{display:block;width:20px;height:12px;transform:rotateX(0deg)}#hidden{display:none}", crate::style::TokenSet::default());
        let styled = crate::style_input(&input, &cascade, &crate::style::StyleOptions::default());
        let mut ids = Vec::new();
        identities(&styled, &mut Vec::new(), &mut ids);
        let hidden = tree.get_element_by_id("hidden").unwrap();
        ids.retain(|entry| entry.id != SourceId(u64::from(hidden.raw())));
        let fonts = crate::test_support::fixture_fonts();
        let images = crate::ImageCtx {
            resolver: &crate::NoImages,
            body_height: None,
        };
        let inputs = SnapshotInputs {
            width: 320.,
            height: 240.,
            fonts: &fonts,
            images: &images,
        };
        let snapshot = snapshot_html_styled_tree_with_native_text(
            &styled,
            &ids,
            &NativeTextOptions {
                original_text: &[],
                svg_viewports: &[],
                layout_scale: 1.,
            },
            &inputs,
            &mut crate::Diagnostics::default(),
        )
        .unwrap();
        assert!(snapshot.has_unavailable_3d_transform_paint());
        assert_eq!(
            snapshot.verify_flat_3d_styles(&std::collections::BTreeMap::new()),
            Err("flat 3D source evidence missing".into())
        );
    }

    #[test]
    fn affine_flat_3d_real_marker_tags_are_captured_without_forging_proofs() {
        let tree = turbo_dom::Tree::parse(
            "<body><div id=owner></div><t-marker style='display:block'></t-marker></body>",
        );
        let classify = |name: &str| {
            (name == "t-marker").then_some(crate::MarkerKind {
                id: 7,
                inline: false,
            })
        };
        let input = crate::style::StyleInput {
            view: crate::style::TreeView::new(&tree).markers(&classify),
            roots: crate::style::Roots::Document,
        };
        let cascade = crate::build_cascade("", "html,body{display:block;margin:0}head{display:none}#owner{display:block;width:20px;height:12px;transform:rotateX(0deg)}", crate::style::TokenSet::default());
        let styled = crate::style_input(&input, &cascade, &crate::style::StyleOptions::default());
        let mut ids = Vec::new();
        identities(&styled, &mut Vec::new(), &mut ids);
        let fonts = crate::test_support::fixture_fonts();
        let images = crate::ImageCtx {
            resolver: &crate::NoImages,
            body_height: None,
        };
        let inputs = SnapshotInputs {
            width: 320.,
            height: 240.,
            fonts: &fonts,
            images: &images,
        };
        let snapshot = snapshot_html_styled_tree_with_native_text(
            &styled,
            &ids,
            &NativeTextOptions {
                original_text: &[],
                svg_viewports: &[],
                layout_scale: 1.,
            },
            &inputs,
            &mut crate::Diagnostics::default(),
        )
        .unwrap();
        assert!(snapshot.has_unavailable_3d_transform_paint());
        assert!(snapshot
            .fragments()
            .iter()
            .any(|fragment| fragment.kind == GeometryKind::Marker));
    }
}

#[cfg(test)]
mod generated_origin_tests {
    use super::*;

    use crate::{build_cascade, parse_html_tree, Diagnostics, ImageCtx, NoImages, Roots, TreeView};

    fn snapshot_with(html: &str, identities: &[SourceIdentity]) -> LayoutSnapshot {
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        let tree = parse_html_tree(html);
        snapshot_live_tree(
            &StyleInput {
                view: TreeView::new(&tree).markers(&|_: &str| None),
                roots: Roots::Document,
            },
            identities,
            &build_cascade("", "", crate::style::TokenSet::default()),
            &SnapshotInputs {
                width: 800.0,
                height: 600.0,
                fonts: &fonts,
                images: &images,
            },
            &mut Diagnostics::default(),
        )
        .expect("snapshot_live_tree")
    }

    #[test]
    fn generated_origin_empty_without_any_generated_fragment() {
        // A plain paragraph produces no `::before`/`::after`/`::marker` fragments.
        let snapshot = snapshot_with(
            "<!doctype html><html><body><p>plain</p></body></html>",
            &[],
        );
        for fragment in snapshot.fragments() {
            assert!(
                snapshot.generated_fragment_origin(fragment.index).is_none(),
                "fragment {} should have no generated origin",
                fragment.index
            );
        }
    }

    #[test]
    fn generated_origin_matches_list_marker_owner_on_marker_fragments() {
        // Two `<li>` siblings, each with a `data-sid` -> `SourceId`. The engine
        // emits one `::marker` text run per item. Both maps must agree.
        let html = "<!doctype html><html><body>\
            <ol data-sid=\"1\">\
                <li data-sid=\"2\">a</li>\
                <li data-sid=\"3\">b</li>\
            </ol>\
        </body></html>";
        // The styled body sits at [0, 1, 0] (html/body/ol); items are children 0, 1.
        let identities = vec![
            SourceIdentity {
                id: SourceId(2),
                path: vec![0, 1, 0, 0],
            },
            SourceIdentity {
                id: SourceId(3),
                path: vec![0, 1, 0, 1],
            },
        ];
        let snapshot = snapshot_with(html, &identities);
        let mut marker_fragments = 0;
        for fragment in snapshot.fragments() {
            let generated = snapshot.generated_fragment_origin(fragment.index);
            let marker = snapshot.list_marker_owner(fragment.index);
            assert_eq!(
                generated, marker,
                "fragment {} generated_origin disagrees with list_marker_owner",
                fragment.index
            );
            if generated.is_some() {
                marker_fragments += 1;
            }
        }
        assert!(
            marker_fragments >= 2,
            "expected at least one marker fragment per item, got {marker_fragments}",
        );
    }

    #[test]
    fn generated_origin_unknown_fragment_index_returns_none() {
        let snapshot = snapshot_with(
            "<!doctype html><html><body><p>plain</p></body></html>",
            &[],
        );
        assert!(snapshot.generated_fragment_origin(usize::MAX).is_none());
    }

    #[test]
    fn generated_origin_empty_for_unimplemented_before_after_pseudos() {
        // `::before`/`::after` are not yet emitted by the engine. A document
        // declaring `content` on these pseudos must therefore have an empty
        // generated-origin map: the accessor refuses to invent origins we did
        // not actually lay out, so an embedder cannot be misled.
        let html = "<!doctype html><html><head>\
            <style>\
                p[data-sid=\"1\"]::before { content: 'B '; }\
                p[data-sid=\"1\"]::after  { content: ' A'; }\
            </style></head><body>\
                <p data-sid=\"1\">text</p>\
            </body></html>";
        let identities = vec![SourceIdentity {
            id: SourceId(1),
            path: vec![0, 1, 0],
        }];
        let snapshot = snapshot_with(html, &identities);
        for fragment in snapshot.fragments() {
            assert!(
                snapshot.generated_fragment_origin(fragment.index).is_none(),
                "no generated origin expected while ::before/::after are unimplemented",
            );
        }
    }
}
