//! The layout engine (§5, Stage 3): turns the styled tree into a galley — a
//! single continuous coordinate space of positioned [`Fragment`]s that the
//! fragmenter (Stage 4) paginates. Block and table flow and inline/text layout
//! are owned here; flex delegates to `taffy` (§5.3 decision).

pub(crate) mod background;
pub mod block;
pub mod boxgen;
pub(crate) mod canvas_content;
pub(crate) mod contents;
pub mod flex;
pub(crate) mod form_controls;
mod form_paint;
mod geometry_policy;
pub use geometry_policy::with_fractional_css_geometry;
pub mod fragment;
pub mod imgsize;
pub mod inline;
pub(crate) mod inline_boxes;
mod invisible;
pub(crate) mod list_marker;
mod media_paint;
pub mod multicol;
pub mod paint;
pub mod sticky;
mod svg_numbers;
pub(crate) mod svg_viewport;
pub mod table;
pub mod value;
mod vertical_orientation;
pub(crate) mod writing;

use crate::error::Diagnostics;
use crate::image::{ImageResolver, NoImages};
use crate::style::StyledNode;
use crate::text::FontRegistry;

pub use form_controls::INDETERMINATE_ATTR;
pub use fragment::Fragment;

use std::collections::{HashMap, HashSet};

use fragment::NodeId;

/// Layout-time options (behaviour switches that used to be compile-time features
/// of the PDF engine). The default is the plain layout every other entry uses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LayoutOptions {
    /// Lay every inline `<a>` with an internal `#name` or absolute-URL href out as
    /// an atomic inline box, so the link carries its own fragment (html2pdf's link
    /// annotations). Block-level links already have one and keep their block box.
    pub atomic_internal_links: bool,
    /// Accept `cmyk(...)` colours (html2pdf's print colour).
    pub accept_cmyk: bool,
    /// The [`NodeId`] the layout's box counter starts at (the root box gets it).
    /// A consumer laying several flows out into one document gives each a disjoint
    /// range (see [`NodeSources::next`]) so ids are unique per render.
    pub first_node_id: u32,
    /// Flatten inline elements into their text runs instead of laying them out as
    /// inline boxes. Off by default: inline elements are inline boxes, as in Chrome 156
    /// (their border / padding / margin edges, inline-box fragments, their fonts'
    /// metrics in the line box and the quirks-mode line height quirk;
    /// miaskiewicz/turbo-dom#245). On, the lines keep Chrome's line box model
    /// (baseline alignment and the block strut) but an inline element without
    /// decoration (background, box shadow, padding, border, horizontal margin;
    /// miaskiewicz/turbo-dom#244) contributes no edges, no fragment and no font
    /// metrics of its own; it is the pre-0.7 PDF
    /// inline model, for a consumer whose output contracts assume no inline-box
    /// fragments (html2pdf's link annotations and PDF/UA tags, #210), and does not
    /// match Chrome for inline boxes.
    pub flatten_inline_elements: bool,
    /// Size `<img>` boxes by CSS alone, as Chrome 156 does (the raster screenshots;
    /// 0.7.0 round-2 review, finding 2). Off by default: html2pdf's paged-media
    /// overflow caps apply (an image shrinks to 100% of its containing block's width
    /// and, with a page body height, 60% of it).
    pub uncapped_images: bool,
}

/// Where each box of a [`layout_recorded`] galley came from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NodeSources {
    /// The root box's id (the layout's first id).
    pub root: NodeId,
    /// One past the last id this layout allocated: the next flow's `first_node_id`.
    pub next: NodeId,
    /// Element boxes and inline markers -> their source element.
    pub elements: HashMap<NodeId, turbo_dom::Handle>,
    /// Text runs -> their source text node.
    pub texts: HashMap<NodeId, turbo_dom::Handle>,
    /// The boxes laid out as table rows (their single fragment is the synthetic
    /// row box, not an ordinary box fragment).
    pub table_rows: HashSet<NodeId>,
    /// The anonymous table grid boxes of captioned tables: the table's own fragment is
    /// the table wrapper box (the captions and this grid), the grid's fragment carries
    /// the table's frame, background and rows (miaskiewicz/turbo-dom#51). A grid has no
    /// source element and is no structure of its own (PDF/UA: its rows belong to the
    /// table).
    pub table_grids: HashSet<NodeId>,
    /// A list item's `::marker` boxes and text (miaskiewicz/turbo-dom#128) -> the list
    /// item's box. A marker has no source element, so without this it reads like an
    /// anonymous block (PDF/UA: it is the item's `Lbl`).
    pub list_markers: HashMap<NodeId, NodeId>,
}

/// A galley plus the [`NodeSources`] of its boxes.
#[derive(Debug, Clone)]
pub struct LaidOut {
    pub galley: Fragment,
    pub sources: NodeSources,
}

/// Per-layout image inputs (§7.4): the caller's resolver (for intrinsic sizing)
/// and the page body height that bounds image height (the 60% cap, user spec).
/// `body_height` is `None` when the caller lays out without page geometry (e.g.
/// measuring a region), in which case only the width cap applies.
pub struct ImageCtx<'a> {
    pub resolver: &'a dyn ImageResolver,
    pub body_height: Option<f32>,
}

impl ImageCtx<'_> {
    /// The default: no resolver, no height basis — lays out no images.
    pub(crate) fn none() -> ImageCtx<'static> {
        ImageCtx {
            resolver: &NoImages,
            body_height: None,
        }
    }
}

fn report_variable_failure(styled: &[StyledNode], diags: &mut Diagnostics) {
    if crate::style::has_variable_failure(styled) {
        diags.push(crate::error::LintCode::UnsupportedCss,
            "CSS variable computation exceeded its limits or could not be resolved; affected values are invalid",
            crate::error::Span::default());
    }
}

/// Lay out a styled tree into the galley (Stage 3): box generation followed by
/// block/inline/flex/table layout into one continuous top-down fragment tree of
/// content width `cb_width` px. Missing-glyph and similar issues are collected
/// into `diags`.
///
/// This convenience entry embeds no images; use [`layout_with_images`] to size
/// `<img>`/`background-image` boxes against a caller-supplied resolver.
pub fn layout(
    styled: &[StyledNode],
    cb_width: f32,
    fonts: &FontRegistry,
    diags: &mut Diagnostics,
) -> Fragment {
    report_variable_failure(styled, diags);
    let tree = boxgen::build_box_tree(styled);
    block::layout_tree(&tree, cb_width, fonts, diags)
}

/// Lay out a styled tree, sizing raster images against `images` (§7.4). Each
/// `<img>`/`background-image` is probed for its intrinsic pixel size, scaled to
/// preserve aspect ratio, and capped to `max-width = 100%` of its containing
/// block and `max-height ≈ 60%` of `images.body_height` so an image never
/// overflows a page (images are never split across pages).
pub fn layout_with_images(
    styled: &[StyledNode],
    cb_width: f32,
    fonts: &FontRegistry,
    images: &ImageCtx,
    diags: &mut Diagnostics,
) -> Fragment {
    report_variable_failure(styled, diags);
    let tree = boxgen::build_box_tree(styled);
    block::layout_tree_with_images(&tree, cb_width, fonts, images, diags)
}

/// [`layout_with_images`] with explicit [`LayoutOptions`]. The initial containing
/// block's height is unknown (see [`layout_in_viewport`]).
pub fn layout_with_options(
    styled: &[StyledNode],
    cb_width: f32,
    fonts: &FontRegistry,
    images: &ImageCtx,
    options: &LayoutOptions,
    diags: &mut Diagnostics,
) -> Fragment {
    layout_in_viewport(styled, (cb_width, 0.0), fonts, images, options, diags)
}

/// [`layout_with_options`] in a viewport `(width, height)` px: the initial containing
/// block is the viewport, so an absolutely positioned box whose containing block it is
/// and a `position: fixed` box resolve their `top` / `bottom` insets and `%` height
/// against `height` (CSS 2.2 §10.1; miaskiewicz/turbo-dom#81) — `bottom: 0` sits at the
/// viewport's bottom edge, however tall the document. A `height` of 0 leaves the
/// initial containing block's height unknown, as [`layout_with_options`] does (such
/// insets keep the box at its static position).
pub fn layout_in_viewport(
    styled: &[StyledNode],
    (cb_width, viewport_height): (f32, f32),
    fonts: &FontRegistry,
    images: &ImageCtx,
    options: &LayoutOptions,
    diags: &mut Diagnostics,
) -> Fragment {
    report_variable_failure(styled, diags);
    let _cmyk = value::cmyk_scope(options.accept_cmyk);
    let _caps = imgsize::uncapped_scope(options.uncapped_images);
    let (tree, _, _) = boxgen::build_box_tree_with(styled, build_options(options, false));
    let mut galley =
        block::layout_tree_in_viewport(&tree, (cb_width, viewport_height), fonts, images, diags);
    shift_node_ids(&mut galley, options.first_node_id);
    galley
}

/// [`layout_in_viewport`] for the geometry seam ([`crate::layout_boxes`]): boxes that
/// paint nothing at any size (a zero-area `clip: rect()`) are laid out too, so their
/// border boxes are reported (miaskiewicz/turbo-dom#75). Consumers painting this
/// galley must honor its retained clips.
#[allow(clippy::trivially_copy_pass_by_ref)] // mirrors `layout_with_options`
pub(crate) fn layout_geometry(
    styled: &[StyledNode],
    viewport: (f32, f32),
    fonts: &FontRegistry,
    images: &ImageCtx,
    options: &LayoutOptions,
    diags: &mut Diagnostics,
) -> Fragment {
    report_variable_failure(styled, diags);
    let _cmyk = value::cmyk_scope(options.accept_cmyk);
    let _caps = imgsize::uncapped_scope(options.uncapped_images);
    let build = geometry_build_options(options);
    let (tree, _, _) = boxgen::build_box_tree_with(styled, build);
    let mut galley = block::layout_tree_in_viewport(&tree, viewport, fonts, images, diags);
    shift_node_ids(&mut galley, options.first_node_id);
    galley
}

/// Screenshot layout with a definite root viewport and optional retained clips.
#[allow(clippy::trivially_copy_pass_by_ref)] // Mirrors the other layout option readers.
pub(crate) fn layout_capture(
    styled: &[StyledNode],
    viewport: (f32, f32),
    fonts: &FontRegistry,
    images: &ImageCtx,
    options: &LayoutOptions,
    keep_zero_area_clips: bool,
    diags: &mut Diagnostics,
) -> Fragment {
    report_variable_failure(styled, diags);
    let _cmyk = value::cmyk_scope(options.accept_cmyk);
    let _caps = imgsize::uncapped_scope(options.uncapped_images);
    let build = boxgen::BuildOptions {
        keep_zero_area_clips,
        ..build_options(options, false)
    };
    let (tree, _, _) = boxgen::build_box_tree_with(styled, build);
    let mut galley = block::layout_tree_capture(&tree, viewport, fonts, images, diags);
    shift_node_ids(&mut galley, options.first_node_id);
    galley
}

/// The box-generation options of [`layout_geometry`] (also used to map its box ids).
#[allow(clippy::trivially_copy_pass_by_ref)] // mirrors the other `&LayoutOptions` readers
pub(crate) fn geometry_build_options(options: &LayoutOptions) -> boxgen::BuildOptions {
    boxgen::BuildOptions {
        keep_zero_area_clips: true,
        ..build_options(options, false)
    }
}

/// [`layout_with_options`] that also records each box's source (the
/// [`StyledElement::source`](crate::StyledElement::source) /
/// [`StyledText::source`](crate::style::StyledText::source) it was built from).
/// The galley is identical to [`layout_with_options`]'s; recording is independent
/// of the live-snapshot mode.
pub fn layout_recorded(
    styled: &[StyledNode],
    cb_width: f32,
    fonts: &FontRegistry,
    images: &ImageCtx,
    options: &LayoutOptions,
    diags: &mut Diagnostics,
) -> LaidOut {
    layout_recorded_in_viewport(styled, (cb_width, 0.0), fonts, images, options, diags)
}

/// [`layout_recorded`] with an initial containing block of `(width, height)` px (see
/// [`layout_in_viewport`]; height 0 = unknown): a paged layout passes its page area, the
/// print initial containing block, so `position: fixed` boxes and absolutely positioned
/// boxes it contains resolve `%` / `bottom` insets and `%` heights against it
/// (miaskiewicz/turbo-html2pdf#39).
pub fn layout_recorded_in_viewport(
    styled: &[StyledNode],
    (cb_width, viewport_height): (f32, f32),
    fonts: &FontRegistry,
    images: &ImageCtx,
    options: &LayoutOptions,
    diags: &mut Diagnostics,
) -> LaidOut {
    layout_recorded_with_clips(
        styled,
        (cb_width, viewport_height),
        fonts,
        images,
        *options,
        false,
        false,
        diags,
    )
}

#[allow(clippy::too_many_arguments)] // Keeps the recorded layout inputs explicit.
pub(crate) fn layout_recorded_with_clips(
    styled: &[StyledNode],
    (cb_width, viewport_height): (f32, f32),
    fonts: &FontRegistry,
    images: &ImageCtx,
    options: LayoutOptions,
    keep_zero_area_clips: bool,
    viewport_flow: bool,
    diags: &mut Diagnostics,
) -> LaidOut {
    report_variable_failure(styled, diags);
    let _cmyk = value::cmyk_scope(options.accept_cmyk);
    let _caps = imgsize::uncapped_scope(options.uncapped_images);
    let build = boxgen::BuildOptions {
        keep_zero_area_clips,
        ..build_options(&options, true)
    };
    let (tree, recorded, count) = boxgen::build_box_tree_with(styled, build);
    let (mut galley, rows) = block::layout_tree_recorded(
        viewport_flow,
        &tree,
        (cb_width, viewport_height),
        fonts,
        images,
        diags,
    );
    let first = options.first_node_id;
    shift_node_ids(&mut galley, first);
    let shift = |id: NodeId| NodeId(id.0 + first);
    let shift_map = |map: HashMap<NodeId, turbo_dom::Handle>| {
        map.into_iter().map(|(id, h)| (shift(id), h)).collect()
    };
    LaidOut {
        galley,
        sources: NodeSources {
            root: NodeId(first),
            next: NodeId(first + count),
            elements: shift_map(recorded.elements),
            texts: shift_map(recorded.texts),
            table_rows: rows.into_iter().map(shift).collect(),
            table_grids: recorded.table_grids.into_iter().map(shift).collect(),
            list_markers: recorded
                .list_markers
                .into_iter()
                .map(|(marker, owner)| (shift(marker), shift(owner)))
                .collect(),
        },
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)] // mirrors the other `&LayoutOptions` readers
fn build_options(options: &LayoutOptions, record_sources: bool) -> boxgen::BuildOptions {
    boxgen::BuildOptions {
        atomic_internal_links: options.atomic_internal_links,
        flatten_inline_elements: options.flatten_inline_elements,
        record_sources,
        keep_zero_area_clips: false,
    }
}

/// Offset every fragment's id by `first` (layout always numbers from 0 internally:
/// the root box is recognized by id 0).
fn shift_node_ids(frag: &mut Fragment, first: u32) {
    if first == 0 {
        return;
    }
    let mut pending = vec![frag];
    while let Some(frag) = pending.pop() {
        frag.node_id = NodeId(frag.node_id.0 + first);
        pending.extend(frag.children.iter_mut());
    }
}
