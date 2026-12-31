//! Conservative live SVG text evidence. Unsupported cases are omitted.
//!
//! The admission covers plain-text `<text>` runs, the bounded single-font
//! `<text>AB<tspan>CD</tspan></text>` shape (turbo-dom#667), a single level
//! of `<tspan>`-inside-`<tspan>` nesting, and `<tspan>` children whose
//! `font-family` resolves to a different certified face than the enclosing
//! `<text>` (turbo-dom#667 multi-font batch): each text child at any depth
//! becomes one shaped segment in its own enclosing element's face, the cursor
//! resyncs at the exact 1/64 end of each segment with no cross-font kerning
//! gap, and every admitted `<tspan>` (outer or inner) reports its own
//! character range and `getBBox` union, matching Chrome 158. Three or more
//! levels of `<tspan>` nesting stay rejected; a `<tspan>` that overrides
//! `font-size` or whose `font-family` does not resolve to a certified face
//! still rejects the whole run.
use super::{source_id, LiveCapture, LiveStyle};
use crate::layout_snapshot::SourceId;
use crate::style::ComputedStyle;
use crate::svg_text_sources::{
    SvgTextSimpleCharacter, SvgTextSimpleGeometry, SvgTextSimpleTspan, SvgTextSource,
    SvgTextSourceMap,
};
use crate::{FontRegistry, StyledElement, StyledNode};
use std::collections::BTreeMap;

// Exact font bytes used by the pinned Chrome 158 web-font controls. Other faces
// need their own parity evidence before they can certify geometry. Multi-font
// `<text>`/`<tspan>` admission (turbo-dom#667) accepts a run whose text and
// tspan children each resolve to one of these faces.
const CERTIFIED_FONT: &[u8] =
    include_bytes!("../../assets/fonts/liberation-serif/LiberationSerif-Regular.ttf");
const CERTIFIED_FONTS: &[&[u8]] = &[
    CERTIFIED_FONT,
    include_bytes!("../../assets/fonts/inter/Inter-Regular.otf"),
    include_bytes!("../../assets/fonts/fira-code/FiraCode-Regular.ttf"),
];

fn registry_has_certified_face(fonts: &FontRegistry) -> bool {
    CERTIFIED_FONTS
        .iter()
        .any(|bytes| fonts.has_web_font_bytes(bytes))
}
const MAX_RUNS: usize = 128;
const MAX_RUN_UNITS: usize = 512;
const MAX_TOTAL_UNITS: usize = 8192;
const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

pub(super) fn collect(
    style: &LiveStyle,
    capture: &LiveCapture,
    styled: &[StyledNode],
    fonts: &FontRegistry,
    layout_scale: f32,
) -> BTreeMap<SourceId, (SvgTextSimpleGeometry, Vec<f64>)> {
    let mut out = BTreeMap::new();
    if !matches!(layout_scale, 1.0 | 2.0) || !registry_has_certified_face(fonts) {
        return out;
    }
    let mut total_units = 0usize;
    let mut pending: Vec<_> = styled
        .iter()
        .rev()
        .map(|node| (node, true, false))
        .collect();
    while let Some((node, ancestors_visible, in_svg)) = pending.pop() {
        let StyledNode::Element(element) = node else {
            continue;
        };
        let Some(handle) = element.source else {
            continue;
        };
        let namespace = style.tree.tree.namespace_uri(handle);
        let local = style.tree.tree.local_name(handle).unwrap_or("");
        let is_svg = namespace == Some(SVG_NAMESPACE);
        let visible = element_visible(element, ancestors_visible, is_svg, local, in_svg);
        let svg = svg_scope(is_svg, local, in_svg);
        if eligible_text(visible, svg, is_svg, local, out.len())
            && !collect_run(
                style,
                element,
                source_id(capture.document, handle),
                capture,
                fonts,
                &mut out,
                &mut total_units,
            )
        {
            break;
        }
        pending.extend(
            element
                .children
                .iter()
                .rev()
                .map(|child| (child, visible, svg)),
        );
    }
    out
}

fn element_visible(
    element: &StyledElement,
    ancestors_visible: bool,
    is_svg: bool,
    local: &str,
    nested: bool,
) -> bool {
    ancestors_visible
        && visible_style(&element.style)
        && supported_attributes(element, is_svg, local)
        && supported_container(is_svg, local, nested)
}
fn svg_scope(is_svg: bool, local: &str, nested: bool) -> bool {
    is_svg && (local == "svg" || nested && matches!(local, "g" | "text"))
}

fn supported_attributes(element: &StyledElement, is_svg: bool, local: &str) -> bool {
    // `transform` on the root `<text>` is admitted when it parses to a 2D
    // affine whose 2x2 part is a pure rotation (turbo-dom#667 batch 5): Chrome
    // keeps `getStartPositionOfChar` / `getBBox` / `getComputedTextLength` in
    // local, pre-transform coordinates there, so the shaped geometry stays
    // byte-identical to the untransformed baseline. `scale(…)` and non-rotation
    // `matrix(…)` re-shape at Blink's effective device-zoom size and are
    // deferred. On every other element (including `<tspan>` and `<svg>`), any
    // `transform` attribute still rejects the run.
    !element.attrs.iter().any(|a| {
        (a.name == "transform"
            && !(is_svg && local == "text" && parse_text_transform(&a.value).is_some()))
            || (is_svg && local == "svg" && a.name == "viewBox")
    })
}
fn supported_container(is_svg: bool, local: &str, nested: bool) -> bool {
    !(is_svg && local == "foreignObject" || is_svg && local == "svg" && nested)
}
fn eligible_text(visible: bool, svg: bool, is_svg: bool, local: &str, count: usize) -> bool {
    visible && svg && is_svg && local == "text" && count < MAX_RUNS
}
fn collect_run(
    style: &LiveStyle,
    element: &StyledElement,
    id: SourceId,
    capture: &LiveCapture,
    fonts: &FontRegistry,
    out: &mut BTreeMap<SourceId, (SvgTextSimpleGeometry, Vec<f64>)>,
    total_units: &mut usize,
) -> bool {
    if let Some(run) = simple_run(style, element, capture, fonts) {
        *total_units = total_units.saturating_add(run.0.characters.len());
        if *total_units > MAX_TOTAL_UNITS {
            return false;
        }
        out.insert(id, run);
    }
    true
}

fn visible_style(style: &ComputedStyle) -> bool {
    !matches!(style.get("display"), Some("none" | "contents"))
        && !matches!(style.get("content-visibility"), Some("hidden" | "auto"))
        && normal(style, "transform", &["none"])
        && normal(style, "translate", &["none"])
        && normal(style, "rotate", &["none"])
        && normal(style, "scale", &["none"])
        && normal(style, "zoom", &["normal", "1", "1.0", "100%"])
}
fn normal(style: &ComputedStyle, name: &str, values: &[&str]) -> bool {
    style
        .get(name)
        .is_none_or(|value| values.contains(&value.trim()))
}
fn supported_run_style(style: &ComputedStyle) -> bool {
    let normal_properties: &[(&str, &[&str])] = &[
        ("text-transform", &["none"]),
        ("direction", &["ltr"]),
        ("writing-mode", &["horizontal-tb"]),
        ("font-style", &["normal"]),
        ("font-weight", &["normal", "400"]),
        ("font-stretch", &["normal", "100%"]),
        ("font-variant", &["normal"]),
        ("font-variant-caps", &["normal"]),
        ("font-variant-ligatures", &["normal"]),
        ("font-variant-numeric", &["normal"]),
        ("font-variant-east-asian", &["normal"]),
        ("font-language-override", &["normal"]),
        ("font-optical-sizing", &["auto"]),
        ("font-synthesis", &["weight style small-caps", "auto"]),
        ("font-size-adjust", &["none"]),
        ("dominant-baseline", &["auto"]),
        ("alignment-baseline", &["auto", "baseline"]),
        ("baseline-shift", &["baseline", "0", "0px"]),
        ("text-orientation", &["mixed"]),
        ("unicode-bidi", &["normal"]),
        ("text-rendering", &["auto"]),
        ("text-decoration-line", &["none"]),
        ("font-feature-settings", &["normal"]),
        ("font-variation-settings", &["normal"]),
        ("font-kerning", &["auto", "normal"]),
        ("letter-spacing", &["normal", "0", "0px"]),
        ("word-spacing", &["normal", "0", "0px"]),
        ("text-anchor", &["start"]),
        ("transform", &["none"]),
        ("filter", &["none"]),
    ];
    normal_properties
        .iter()
        .all(|(name, values)| normal(style, name, values))
        && ["x", "y", "dx", "dy", "rotate"]
            .iter()
            .all(|name| style.get(name).is_none())
}

fn run_font_size(style: &ComputedStyle) -> Option<f32> {
    match style.get("font-size") {
        Some(v) => v.strip_suffix("px")?.parse::<f32>().ok(),
        None => Some(16.0),
    }
}
fn certified_run_face<'a>(
    style: &ComputedStyle,
    fonts: &'a FontRegistry,
) -> Option<&'a crate::FontFace> {
    let family = style.get("font-family")?.trim().trim_matches(['\'', '"']);
    if family.contains(',') {
        return None;
    }
    if !fonts.has_single_family_face(family) {
        return None;
    }
    let face = fonts.select(&[family], 400, false)?;
    if !certified_face_matches(face, family) {
        return None;
    }
    Some(face)
}

fn certified_face_matches(face: &crate::FontFace, family: &str) -> bool {
    face.is_web_font()
        && face.svg_text_metrics_certified()
        && face.index() == 0
        && face.weight() == 400
        && !face.is_italic()
        && face.family().eq_ignore_ascii_case(family)
        && CERTIFIED_FONTS.iter().any(|&bytes| face.data() == bytes)
}

fn text_source<'a>(
    text: &crate::style::StyledText,
    capture: &'a LiveCapture,
) -> Option<SvgTextSource<'a>> {
    let handle = text.source?;
    let id = source_id(capture.document, handle);
    let units = capture.original_text.get(&id)?;
    Some(SvgTextSource { id, units })
}

/// One shaped piece of the parent `<text>`, or an explicit tspan open marker
/// for a childless tspan whose own range would otherwise be invisible.
///
/// A `Text` piece carries the chain of admitted ancestor tspans (depth 0..=2)
/// and the certified face resolved for its enclosing element (text or tspan);
/// a `TspanOpen` marker records the character position where a tspan begins
/// without contributing any shape call.
enum Piece<'a> {
    Text {
        source: SvgTextSource<'a>,
        outer: Option<SourceId>,
        inner: Option<SourceId>,
        face: &'a crate::FontFace,
    },
    TspanOpen(SourceId),
}

/// Maximum admitted `<tspan>` nesting depth measured from the parent `<text>`.
const MAX_TSPAN_DEPTH: usize = 2;

/// Attributes that are allowed to appear on `<text>` or `<tspan>` without
/// knocking the element out of the simple-run admission (turbo-dom#667).
fn permitted_structural_attr(name: &str) -> bool {
    matches!(name, "id" | "class" | "style" | "fill" | "stroke")
}

/// Parse a `transform` attribute on the root `<text>` into a 2D affine
/// `[a b c d e f]` matrix (turbo-dom#667 batch 5). Returns `Some` only for a
/// single `translate(…)`, `rotate(…)` or `matrix(…)` function whose 2x2 part
/// is a pure rotation (orthonormal with determinant 1). Deferred:
/// `scale(…)` with any factor and `matrix(…)` with a non-rotation 2x2 both
/// re-shape at Blink's effective device-zoom size; `skewX` / `skewY` /
/// `translate3d` / multiple composed functions are not SVG 1.1 2D transform
/// shapes this slice admits. On any parse failure the admission falls back
/// to rejecting the whole run.
fn parse_text_transform(raw: &str) -> Option<[f64; 6]> {
    let (name, args) = parse_transform_shape(raw)?;
    match name {
        "translate" => parse_translate(&args),
        "scale" => parse_scale(&args),
        "rotate" => parse_rotate(&args),
        "matrix" => parse_rigid_matrix(&args),
        _ => None,
    }
}

fn parse_transform_shape(raw: &str) -> Option<(&str, Vec<f64>)> {
    let trimmed = raw.trim();
    let open = trimmed.find('(')?;
    let close = trimmed.rfind(')')?;
    if close != trimmed.len() - 1 {
        return None;
    }
    let args: Vec<f64> = trimmed[open + 1..close]
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|part| !part.is_empty())
        .map(str::parse::<f64>)
        .collect::<Result<_, _>>()
        .ok()?;
    if args.iter().any(|v| !v.is_finite()) {
        return None;
    }
    Some((trimmed[..open].trim(), args))
}

fn parse_translate(args: &[f64]) -> Option<[f64; 6]> {
    match args {
        [tx] => Some([1.0, 0.0, 0.0, 1.0, *tx, 0.0]),
        [tx, ty] => Some([1.0, 0.0, 0.0, 1.0, *tx, *ty]),
        _ => None,
    }
}

fn parse_scale(args: &[f64]) -> Option<[f64; 6]> {
    let (sx, sy) = match args {
        [s] => (*s, *s),
        [sx, sy] => (*sx, *sy),
        _ => return None,
    };
    (sx == 1.0 && sy == 1.0).then_some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0])
}

fn parse_rotate(args: &[f64]) -> Option<[f64; 6]> {
    let (angle, cx, cy) = match args {
        [angle] => (*angle, 0.0, 0.0),
        [angle, cx, cy] => (*angle, *cx, *cy),
        _ => return None,
    };
    let (sin, cos) = angle.to_radians().sin_cos();
    let e = cx - cos * cx + sin * cy;
    let f = cy - sin * cx - cos * cy;
    Some([cos, sin, -sin, cos, e, f])
}

fn parse_rigid_matrix(args: &[f64]) -> Option<[f64; 6]> {
    let [a, b, c, d, e, f] = <[f64; 6]>::try_from(args).ok()?;
    is_rotation_matrix(a, b, c, d).then_some([a, b, c, d, e, f])
}

fn is_rotation_matrix(a: f64, b: f64, c: f64, d: f64) -> bool {
    const EPS: f64 = 1e-6;
    let det = a * d - b * c;
    let col1 = a * a + b * b;
    let col2 = c * c + d * d;
    let orth = a * c + b * d;
    (det - 1.0).abs() < EPS
        && (col1 - 1.0).abs() < EPS
        && (col2 - 1.0).abs() < EPS
        && orth.abs() < EPS
}

fn run_coordinates(element: &StyledElement) -> Option<(f32, f32, Option<[f64; 6]>)> {
    let mut transform: Option<[f64; 6]> = None;
    for attr in &element.attrs {
        if permitted_structural_attr(&attr.name) || attr.name == "x" || attr.name == "y" {
            continue;
        }
        if attr.name == "transform" {
            transform = Some(parse_text_transform(&attr.value)?);
            continue;
        }
        return None;
    }
    let coordinate = |name| -> Option<f32> {
        element
            .attrs
            .iter()
            .find(|a| a.name == name)
            .map_or(Some(0.0), |a| a.value.parse::<f32>().ok())
    };
    let x = coordinate("x")?;
    let y = coordinate("y")?;
    Some((x, y, transform))
}

/// A certified `<tspan>` inherits the parent text's size and never carries a
/// positional, structural or visual override of its own, but may resolve its
/// own `font-family` to a different certified face (turbo-dom#667 multi-font
/// batch). On success returns the resolved certified face for its own text
/// children.
///
/// Child validation is left to the recursive piece walker, which enforces the
/// `<tspan>`-inside-`<tspan>` depth bound and admits each descendant tspan
/// against the parent `<text>`'s size; a nested tspan's own `font-family`
/// again picks any certified face.
fn tspan_admits<'a>(
    style: &LiveStyle,
    tspan: &StyledElement,
    parent_size: f32,
    fonts: &'a FontRegistry,
) -> Option<&'a crate::FontFace> {
    let handle = tspan.source?;
    if style.tree.tree.namespace_uri(handle) != Some(SVG_NAMESPACE) {
        return None;
    }
    if style.tree.tree.local_name(handle) != Some("tspan") {
        return None;
    }
    if tspan
        .attrs
        .iter()
        .any(|a| !permitted_structural_attr(&a.name))
    {
        return None;
    }
    if !supported_run_style(&tspan.style) {
        return None;
    }
    if run_font_size(&tspan.style) != Some(parent_size) {
        return None;
    }
    certified_run_face(&tspan.style, fonts)
}

fn run_pieces<'a>(
    style: &LiveStyle,
    element: &'a StyledElement,
    parent_face: &'a crate::FontFace,
    parent_size: f32,
    capture: &'a LiveCapture,
    fonts: &'a FontRegistry,
) -> Option<Vec<Piece<'a>>> {
    let mut pieces: Vec<Piece<'a>> = Vec::with_capacity(element.children.len());
    let mut total_units = 0usize;
    collect_pieces(
        style,
        element,
        None,
        None,
        parent_face,
        parent_size,
        capture,
        fonts,
        &mut pieces,
        &mut total_units,
        0,
    )?;
    (total_units <= MAX_RUN_UNITS).then_some(pieces)
}

/// Recursive piece collector. `depth` counts admitted `<tspan>` ancestors
/// between `element` and the enclosing `<text>` (0 at the `<text>` itself).
/// `outer` / `inner` carry the open tspan chain so each emitted text piece
/// records its ancestor tspans explicitly. `current_face` is the certified
/// face of the enclosing element; text children shape in that face, and a
/// nested tspan swaps in its own certified face for its own descendants
/// (turbo-dom#667 multi-font batch).
#[allow(clippy::too_many_arguments)]
fn collect_pieces<'a>(
    style: &LiveStyle,
    element: &'a StyledElement,
    outer: Option<SourceId>,
    inner: Option<SourceId>,
    current_face: &'a crate::FontFace,
    parent_size: f32,
    capture: &'a LiveCapture,
    fonts: &'a FontRegistry,
    pieces: &mut Vec<Piece<'a>>,
    total_units: &mut usize,
    depth: usize,
) -> Option<()> {
    for child in &element.children {
        match child {
            StyledNode::Text(text) => collect_text_piece(
                text,
                capture,
                current_face,
                outer,
                inner,
                pieces,
                total_units,
            )?,
            StyledNode::Element(tspan) => collect_tspan(
                style,
                tspan,
                outer,
                inner,
                parent_size,
                capture,
                fonts,
                pieces,
                total_units,
                depth,
            )?,
        }
    }
    Some(())
}

fn collect_text_piece<'a>(
    text: &crate::style::StyledText,
    capture: &'a LiveCapture,
    face: &'a crate::FontFace,
    outer: Option<SourceId>,
    inner: Option<SourceId>,
    pieces: &mut Vec<Piece<'a>>,
    total_units: &mut usize,
) -> Option<()> {
    let source = text_source(text, capture)?;
    *total_units = total_units.saturating_add(source.units.len());
    pieces.push(Piece::Text {
        source,
        outer,
        inner,
        face,
    });
    Some(())
}

#[allow(clippy::too_many_arguments)]
fn collect_tspan<'a>(
    style: &LiveStyle,
    tspan: &'a StyledElement,
    outer: Option<SourceId>,
    inner: Option<SourceId>,
    parent_size: f32,
    capture: &'a LiveCapture,
    fonts: &'a FontRegistry,
    pieces: &mut Vec<Piece<'a>>,
    total_units: &mut usize,
    depth: usize,
) -> Option<()> {
    if depth >= MAX_TSPAN_DEPTH {
        return None;
    }
    let tspan_face = tspan_admits(style, tspan, parent_size, fonts)?;
    let tspan_id = source_id(capture.document, tspan.source?);
    let (new_outer, new_inner) = if depth == 0 {
        (Some(tspan_id), inner)
    } else {
        (outer, Some(tspan_id))
    };
    pieces.push(Piece::TspanOpen(tspan_id));
    collect_pieces(
        style,
        tspan,
        new_outer,
        new_inner,
        tspan_face,
        parent_size,
        capture,
        fonts,
        pieces,
        total_units,
        depth + 1,
    )
}

fn simple_run(
    style: &LiveStyle,
    element: &StyledElement,
    capture: &LiveCapture,
    fonts: &FontRegistry,
) -> Option<(SvgTextSimpleGeometry, Vec<f64>)> {
    let text_style = &element.style;
    if !supported_run_style(text_style) {
        return None;
    }
    let size = run_font_size(text_style)?;
    let face = certified_run_face(text_style, fonts)?;
    if let Some(textpath) =
        super::svg_textpath::text_has_only_textpath_child(element, style.tree.tree)
    {
        return super::svg_textpath::textpath_run(
            style.tree.tree,
            element,
            textpath,
            face,
            size,
            capture.document,
            &capture.original_text,
        );
    }
    let (x, y, transform) = run_coordinates(element)?;
    let pieces = run_pieces(style, element, face, size, capture, fonts)?;
    build_pieced_geometry(size, x, y, transform, &pieces)
}

/// Running state for one admitted `<tspan>` as the geometry builder walks the
/// piece list in document order.
struct TspanAcc {
    start: usize,
    end: usize,
    bbox: [f64; 4],
    has_chars: bool,
}

struct GeometryAcc {
    characters: Vec<SvgTextSimpleCharacter>,
    hit_ends: Vec<f64>,
    tspan_order: Vec<SourceId>,
    tspan_state: BTreeMap<SourceId, TspanAcc>,
    union: Option<[f64; 4]>,
    cursor_x: f32,
}

fn register_tspan_open(acc: &mut GeometryAcc, id: SourceId) {
    let pos = acc.characters.len();
    if let std::collections::btree_map::Entry::Vacant(entry) = acc.tspan_state.entry(id) {
        acc.tspan_order.push(id);
        entry.insert(TspanAcc {
            start: pos,
            end: pos,
            bbox: [0.0; 4],
            has_chars: false,
        });
    }
}

fn record_text_segment(
    acc: &mut GeometryAcc,
    face: &crate::FontFace,
    size: f32,
    y: f32,
    source: &SvgTextSource<'_>,
    outer: Option<SourceId>,
    inner: Option<SourceId>,
) -> Option<()> {
    let map = SvgTextSourceMap::new(std::slice::from_ref(source)).ok()?;
    let (geometry, segment_ends) = map
        .simple_geometry_and_hit_ends(face, size, acc.cursor_x, y)
        .ok()??;
    let start_index = acc.characters.len();
    acc.characters.extend(geometry.characters.iter().cloned());
    acc.hit_ends.extend(segment_ends);
    let end_index = acc.characters.len();
    for id in [outer, inner].into_iter().flatten() {
        let entry = acc.tspan_state.get_mut(&id)?;
        if entry.has_chars {
            entry.bbox = union_bbox(Some(entry.bbox), geometry.bbox);
        } else {
            entry.start = start_index;
            entry.bbox = geometry.bbox;
            entry.has_chars = true;
        }
        entry.end = end_index;
    }
    if end_index > start_index {
        acc.union = Some(union_bbox(acc.union, geometry.bbox));
        acc.cursor_x = acc.characters[end_index - 1].end_x as f32;
        if !acc.cursor_x.is_finite() {
            return None;
        }
    }
    Some(())
}

fn finalize_tspans(acc: &GeometryAcc) -> Vec<SvgTextSimpleTspan> {
    acc.tspan_order
        .iter()
        .map(|id| {
            let state = &acc.tspan_state[id];
            SvgTextSimpleTspan {
                source: *id,
                start_character: state.start,
                end_character: state.end,
                bbox: state.bbox,
            }
        })
        .collect()
}

fn build_pieced_geometry(
    size: f32,
    x: f32,
    y: f32,
    transform: Option<[f64; 6]>,
    pieces: &[Piece<'_>],
) -> Option<(SvgTextSimpleGeometry, Vec<f64>)> {
    let mut acc = GeometryAcc {
        characters: Vec::new(),
        hit_ends: Vec::new(),
        tspan_order: Vec::new(),
        tspan_state: BTreeMap::new(),
        union: None,
        cursor_x: x,
    };
    for piece in pieces {
        match piece {
            Piece::TspanOpen(id) => register_tspan_open(&mut acc, *id),
            Piece::Text {
                source,
                outer,
                inner,
                face,
            } => record_text_segment(&mut acc, face, size, y, source, *outer, *inner)?,
        }
    }
    let tspans = finalize_tspans(&acc);
    let length = f64::from(acc.cursor_x) - f64::from(x);
    let bbox = acc.union.unwrap_or([0.0; 4]);
    Some((
        SvgTextSimpleGeometry {
            length,
            bbox,
            characters: acc.characters,
            tspans,
            transform,
        },
        acc.hit_ends,
    ))
}

fn union_bbox(current: Option<[f64; 4]>, added: [f64; 4]) -> [f64; 4] {
    let Some(existing) = current else {
        return added;
    };
    let left = existing[0].min(added[0]);
    let top = existing[1].min(added[1]);
    let right = (existing[0] + existing[2]).max(added[0] + added[2]);
    let bottom = (existing[1] + existing[3]).max(added[1] + added[3]);
    [left, top, right - left, bottom - top]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::testing::{capture_light, light_children, DOCUMENT};
    use crate::live::{LiveStyle, LiveTree};
    use turbo_dom::Tree;

    fn captured(html: &str) -> (Tree, BTreeMap<SourceId, (SvgTextSimpleGeometry, Vec<f64>)>) {
        captured_with(html, |_, _| {})
    }

    fn captured_with(
        html: &str,
        edit: impl FnOnce(&mut Vec<StyledNode>, &mut FontRegistry),
    ) -> (Tree, BTreeMap<SourceId, (SvgTextSimpleGeometry, Vec<f64>)>) {
        let tree = Tree::parse(html);
        let children = light_children(&tree);
        let capture = capture_light(&tree, &children);
        let provider = |node| children.get(&node).map_or(&[][..], Vec::as_slice);
        let live = LiveTree {
            tree: &tree,
            document: DOCUMENT,
            children: &provider,
        };
        let style = LiveStyle {
            tree: live,
            origins: &[],
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(crate::style::parse_declarations(text)),
        };
        let mut styled = super::super::style::style(&style, &capture).unwrap();
        let mut fonts = FontRegistry::new();
        fonts.add(
            crate::FontFace::from_web_font_bytes(CERTIFIED_FONT.to_vec(), "Probe", 400, false)
                .unwrap()
                .with_certified_svg_text_metrics(),
        );
        edit(&mut styled, &mut fonts);
        let output = collect(&style, &capture, &styled, &fonts, 1.0);
        (tree, output)
    }

    fn text_element(nodes: &mut [StyledNode]) -> &mut StyledElement {
        for node in nodes {
            if let StyledNode::Element(element) = node {
                if element
                    .attrs
                    .iter()
                    .any(|attr| attr.name == "id" && attr.value == "t")
                {
                    return element;
                }
                if contains_text_element(&element.children) {
                    return text_element(&mut element.children);
                }
            }
        }
        panic!("fixture has text element t");
    }

    fn contains_text_element(nodes: &[StyledNode]) -> bool {
        nodes.iter().any(|node| match node {
            StyledNode::Element(element) => {
                element
                    .attrs
                    .iter()
                    .any(|attr| attr.name == "id" && attr.value == "t")
                    || contains_text_element(&element.children)
            }
            StyledNode::Text(_) => false,
        })
    }

    #[test]
    fn extracted_run_style_guard_keeps_each_certification_exclusion() {
        assert!(supported_run_style(&ComputedStyle::default()));
        for property in [
            "text-transform",
            "direction",
            "writing-mode",
            "font-style",
            "font-weight",
            "font-stretch",
            "font-variant",
            "font-variant-caps",
            "font-variant-ligatures",
            "font-variant-numeric",
            "font-variant-east-asian",
            "font-language-override",
            "font-optical-sizing",
            "font-synthesis",
            "font-size-adjust",
            "dominant-baseline",
            "alignment-baseline",
            "baseline-shift",
            "text-orientation",
            "unicode-bidi",
            "text-rendering",
            "text-decoration-line",
            "font-feature-settings",
            "font-variation-settings",
            "font-kerning",
            "letter-spacing",
            "word-spacing",
            "text-anchor",
            "transform",
            "filter",
            "x",
            "y",
            "dx",
            "dy",
            "rotate",
        ] {
            let style = ComputedStyle::from_pairs([(property, "unsupported")]);
            assert!(!supported_run_style(&style), "{property}");
        }
        assert!(supported_run_style(&ComputedStyle::from_pairs([
            ("font-synthesis", "auto"),
            ("font-kerning", "normal"),
            ("letter-spacing", "0px"),
            ("font-weight", "400"),
            ("font-stretch", "100%"),
            ("baseline-shift", "0px"),
            ("filter", "none"),
        ])));
    }

    #[test]
    fn extracted_svg_scope_keeps_namespace_and_container_boundaries() {
        assert!(svg_scope(true, "svg", false));
        assert!(svg_scope(true, "g", true));
        assert!(svg_scope(true, "text", true));
        assert!(!svg_scope(false, "svg", false));
        assert!(!svg_scope(true, "text", false));
        assert!(!svg_scope(true, "foreignObject", true));
        assert!(!supported_container(true, "foreignObject", false));
        assert!(!supported_container(true, "svg", true));
        assert!(supported_container(false, "foreignObject", true));
        assert!(supported_container(true, "g", true));
    }

    #[test]
    fn synthetic_nodes_cannot_claim_live_svg_text_sources() {
        let (_, runs) = captured_with(
            "<svg><text id=t style='font-family:Probe'>ABC</text></svg>",
            |nodes, _| {
                *nodes = nodes.iter().map(StyledNode::without_sources).collect();
            },
        );
        assert!(runs.is_empty());
    }

    #[test]
    fn absent_font_size_uses_the_certified_initial_size() {
        let markup = "<svg><text id=t style='font-family:Probe;font-size:16px'>ABC</text></svg>";
        let (_, expected) = captured(markup);
        let (_, actual) = captured_with(markup, |nodes, _| {
            text_element(nodes).style.remove("font-size");
        });
        assert_eq!(actual, expected);
        assert_eq!(actual.len(), 1);
    }

    #[test]
    fn uncertain_attributes_family_lists_and_faces_omit_geometry() {
        for markup in [
            "<svg><text id=t dx=1 style='font-family:Probe'>ABC</text></svg>",
            "<svg><text id=t style='font-family:Probe,serif'>ABC</text></svg>",
        ] {
            assert!(captured(markup).1.is_empty(), "{markup}");
        }
        let (_, runs) = captured_with(
            "<svg><text id=t style='font-family:Probe'>ABC</text></svg>",
            |_, fonts| {
                *fonts = FontRegistry::new();
                fonts.add(
                    crate::FontFace::from_web_font_bytes(
                        CERTIFIED_FONT.to_vec(),
                        "Probe",
                        400,
                        false,
                    )
                    .unwrap(),
                );
            },
        );
        assert!(runs.is_empty());
    }

    #[test]
    fn run_and_capture_unit_budgets_keep_only_certified_prefixes() {
        use std::fmt::Write as _;
        for (units, expected) in [(512, 1), (513, 0)] {
            let markup = format!(
                "<svg><text id=t style='font-family:Probe'>{}</text></svg>",
                "A".repeat(units),
            );
            assert_eq!(captured(&markup).1.len(), expected, "{units}");
        }
        let mut markup = String::from("<svg>");
        for index in 0..17 {
            write!(
                markup,
                "<text id=t{index} style='font-family:Probe'>{}</text>",
                "A".repeat(512),
            )
            .unwrap();
        }
        markup.push_str("</svg>");
        let (tree, runs) = captured(&markup);
        assert_eq!(runs.len(), 16);
        for index in 0..17 {
            let handle = tree.get_element_by_id(&format!("t{index}")).unwrap();
            assert_eq!(runs.contains_key(&source_id(DOCUMENT, handle)), index < 16);
        }
    }

    #[test]
    fn captures_direct_text_source_and_glyph_geometry() {
        let (tree, runs) = captured(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABC</text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        let run = &runs[&source_id(DOCUMENT, text)].0;
        assert_eq!(run.length, 41.125);
        assert_eq!(
            (run.characters[0].start_x, run.characters[0].end_x),
            (10.0, 24.453_125)
        );
        assert_eq!(
            run.characters[0].source.id,
            source_id(DOCUMENT, tree.children(text)[0])
        );
        assert!(run.tspans.is_empty());
    }

    #[test]
    fn live_snapshot_exposes_source_mapped_text_geometry() {
        let mut fonts = FontRegistry::new();
        fonts.add(
            crate::FontFace::from_web_font_bytes(CERTIFIED_FONT.to_vec(), "Probe", 400, false)
                .unwrap()
                .with_certified_svg_text_metrics(),
        );
        let (tree, snapshot, _) = super::super::testing::layout_with_fonts(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABC</text></svg>",
            "",
            (800.0, 600.0),
            Some(1.0),
            |_| {},
            &fonts,
        );
        let text = tree.get_element_by_id("t").unwrap();
        let run = snapshot
            .svg_text_simple(source_id(DOCUMENT, text))
            .expect("certified run");
        assert_eq!(run.length, 41.125);
        let ends = snapshot
            .svg_text_hit_ends(source_id(DOCUMENT, text))
            .unwrap();
        assert_eq!(ends.len(), run.characters.len());
        assert!(ends[0] >= run.characters[0].start_x && ends[0] <= run.characters[0].end_x);
        assert_eq!(
            run.characters[0].source.id,
            source_id(DOCUMENT, tree.children(text)[0])
        );
    }

    #[test]
    fn omits_uncertified_and_ambiguous_faces() {
        let markup =
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABC</text></svg>";
        let make = || {
            crate::FontFace::from_web_font_bytes(CERTIFIED_FONT.to_vec(), "Probe", 400, false)
                .unwrap()
        };
        let mut fonts = FontRegistry::new();
        fonts.add(make());
        let (tree, snapshot, _) = super::super::testing::layout_with_fonts(
            markup,
            "",
            (800.0, 600.0),
            Some(1.0),
            |_| {},
            &fonts,
        );
        assert!(snapshot
            .svg_text_simple(source_id(DOCUMENT, tree.get_element_by_id("t").unwrap()))
            .is_none());
        let mut fonts = FontRegistry::new();
        fonts.add(make().with_certified_svg_text_metrics());
        fonts.add(make());
        let (tree, snapshot, _) = super::super::testing::layout_with_fonts(
            markup,
            "",
            (800.0, 600.0),
            Some(1.0),
            |_| {},
            &fonts,
        );
        assert!(snapshot
            .svg_text_simple(source_id(DOCUMENT, tree.get_element_by_id("t").unwrap()))
            .is_none());
    }

    #[test]
    fn certified_family_does_not_certify_another_loaded_web_face() {
        let mut fonts = FontRegistry::new();
        let face = |family| {
            crate::FontFace::from_web_font_bytes(CERTIFIED_FONT.to_vec(), family, 400, false)
                .unwrap()
        };
        fonts.add(face("Certified").with_certified_svg_text_metrics());
        fonts.add(face("Uncertified"));
        let (tree, snapshot, _) = super::super::testing::layout_with_fonts(
            "<svg><text id=good x=10 y=30 style='font-family:Certified;font-size:20px'>ABC</text>\
             <text id=bad x=10 y=60 style='font-family:Uncertified;font-size:20px'>ABC</text></svg>",
            "",
            (800.0, 600.0),
            Some(1.0),
            |_| {},
            &fonts,
        );
        let geometry =
            |id| snapshot.svg_text_simple(source_id(DOCUMENT, tree.get_element_by_id(id).unwrap()));
        assert!(geometry("good").is_some());
        assert!(geometry("bad").is_none());
    }

    #[test]
    fn omits_uncertified_device_scale() {
        let mut fonts = FontRegistry::new();
        fonts.add(
            crate::FontFace::from_web_font_bytes(CERTIFIED_FONT.to_vec(), "Probe", 400, false)
                .unwrap()
                .with_certified_svg_text_metrics(),
        );
        let (tree, snapshot, _) = super::super::testing::layout_with_fonts(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABC</text></svg>",
            "",
            (800.0, 600.0),
            Some(3.0),
            |_| {},
            &fonts,
        );
        assert!(snapshot
            .svg_text_simple(source_id(DOCUMENT, tree.get_element_by_id("t").unwrap()))
            .is_none());
    }

    #[test]
    fn omits_unverified_fonts_styles_and_nested_text() {
        for markup in [
            "<svg><text id=t x=10 y=30 style='font-family:serif;font-size:20px'>ABC</text></svg>",
            "<svg><text id=t x=10 y=30 style='font-family:Missing;font-size:20px'>ABC</text></svg>",
            "<svg viewBox='0 0 100 100'><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABC</text></svg>",
            "<div style='transform:scale(2)'><svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABC</text></svg></div>",
            "<svg><svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABC</text></svg></svg>",
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px;letter-spacing:1px'>ABC</text></svg>",
            "<div style='display:none'><svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABC</text></svg></div>",
        ] {
            let (tree, runs) = captured(markup);
            let text = tree.get_element_by_id("t").unwrap();
            assert!(!runs.contains_key(&source_id(DOCUMENT, text)), "{markup}");
        }
    }

    #[test]
    fn live_attribute_guards_reject_transforms_and_preserve_html_namespace() {
        assert!(captured(
            "<svg transform='translate(1)'><text id=t style='font-family:Probe'>A</text></svg>"
        )
        .1
        .is_empty());
        assert_eq!(captured("<div data-host=ordinary><svg><text id=t style='font-family:Probe'>A</text></svg></div>").1.len(), 1);
        assert!(!eligible_text(true, true, false, "text", 0));
    }

    #[test]
    fn certified_face_guard_rejects_real_descriptor_and_byte_mismatches() {
        let make = |weight, italic| {
            crate::FontFace::from_web_font_bytes(CERTIFIED_FONT.to_vec(), "Probe", weight, italic)
                .unwrap()
                .with_certified_svg_text_metrics()
        };
        let valid = make(400, false);
        assert!(certified_face_matches(&valid, "pRoBe"));
        assert!(!certified_face_matches(&valid, "Other"));
        assert!(!certified_face_matches(&make(700, false), "Probe"));
        assert!(!certified_face_matches(&make(400, true), "Probe"));
        let installed = crate::FontFace::from_bytes(CERTIFIED_FONT.to_vec(), "Probe", 400, false)
            .unwrap()
            .with_certified_svg_text_metrics();
        assert!(!certified_face_matches(&installed, "Probe"));
        // A face whose bytes are not among the certified byte sets is
        // rejected regardless of family / weight / style. Liberation Serif
        // Bold is NOT in `CERTIFIED_FONTS` even though its sibling Regular
        // file is.
        let uncertified_bytes = crate::FontFace::from_web_font_bytes(
            include_bytes!("../../assets/fonts/liberation-serif/LiberationSerif-Bold.ttf").to_vec(),
            "Probe",
            400,
            false,
        )
        .unwrap()
        .with_certified_svg_text_metrics();
        assert!(!certified_face_matches(&uncertified_bytes, "Probe"));
        // The multi-font admission accepts Inter-Regular as a certified face
        // when it is loaded under its own family name (turbo-dom#667).
        let inter = crate::FontFace::from_web_font_bytes(
            include_bytes!("../../assets/fonts/inter/Inter-Regular.otf").to_vec(),
            "probe-sans",
            400,
            false,
        )
        .unwrap()
        .with_certified_svg_text_metrics();
        assert!(certified_face_matches(&inter, "probe-sans"));
        assert!(!certified_face_matches(&inter, "Probe"));
    }

    #[test]
    fn public_web_faces_have_zero_index_and_collections_stay_installed() {
        let web =
            crate::FontFace::from_web_font_bytes(CERTIFIED_FONT.to_vec(), "Probe", 400, false)
                .unwrap()
                .with_certified_svg_text_metrics();
        assert!(web.is_web_font());
        assert_eq!(web.index(), 0);
        let faces = crate::FontFace::collection_fixture_faces();
        assert_eq!(faces[1].index(), 1);
        assert!(!faces[1].is_web_font());
        assert!(!certified_face_matches(
            &faces[1].clone().with_certified_svg_text_metrics(),
            faces[1].family()
        ));
    }

    /// Chrome 158 same-font `<text>AB<tspan>CD</tspan></text>` cases
    /// (turbo-dom#667, see `svg_tspan_source_mapping_chrome158.json`).
    const FIXTURE: &str =
        include_str!("../../tests/fixtures/svg_tspan_source_mapping_chrome158.json");

    /// Chrome 158 same-font `<text>A<tspan>B<tspan>C</tspan>D</tspan>E</text>`
    /// bounded nesting cases (turbo-dom#667 batch 4, see
    /// `svg_nested_tspan_chrome158.json`).
    const NESTED_FIXTURE: &str =
        include_str!("../../tests/fixtures/svg_nested_tspan_chrome158.json");

    fn fixture_case(name: &str) -> serde_json::Value {
        case_from(FIXTURE, name)
    }

    fn nested_case(name: &str) -> serde_json::Value {
        case_from(NESTED_FIXTURE, name)
    }

    fn case_from(fixture: &str, name: &str) -> serde_json::Value {
        let root: serde_json::Value = serde_json::from_str(fixture).unwrap();
        for case in root["cases"].as_array().unwrap() {
            if case["name"].as_str() == Some(name) {
                return case.clone();
            }
        }
        panic!("case not found: {name}");
    }

    fn admit_markup(markup: &str) -> (Tree, SvgTextSimpleGeometry) {
        let (tree, runs) = captured(markup);
        let text = tree.get_element_by_id("t").unwrap();
        let geometry = runs
            .get(&source_id(DOCUMENT, text))
            .map(|(geometry, _)| geometry.clone())
            .expect("certified run");
        (tree, geometry)
    }

    fn assert_matches_fixture(markup: &str, case_name: &str, tspan_ids: &[&str]) {
        assert_matches_case(markup, &fixture_case(case_name), case_name, tspan_ids);
    }

    fn assert_matches_nested(markup: &str, case_name: &str, tspan_ids: &[&str]) {
        assert_matches_case(markup, &nested_case(case_name), case_name, tspan_ids);
    }

    fn assert_matches_case(
        markup: &str,
        case: &serde_json::Value,
        case_name: &str,
        tspan_ids: &[&str],
    ) {
        let (tree, geometry) = admit_markup(markup);
        let chars = case["chars"].as_array().unwrap();
        assert_eq!(geometry.characters.len(), chars.len(), "{case_name} count");
        for (i, (actual, expected)) in geometry.characters.iter().zip(chars).enumerate() {
            assert_eq!(
                actual.start_x,
                expected["startX"].as_f64().unwrap(),
                "{case_name} char {i} startX"
            );
            assert_eq!(
                actual.end_x,
                expected["endX"].as_f64().unwrap(),
                "{case_name} char {i} endX"
            );
            assert_eq!(
                actual.baseline_y,
                expected["startY"].as_f64().unwrap(),
                "{case_name} char {i} baselineY"
            );
            assert_eq!(
                actual.extent_y,
                expected["extentY"].as_f64().unwrap(),
                "{case_name} char {i} extentY"
            );
            assert_eq!(
                actual.extent_height,
                expected["extentHeight"].as_f64().unwrap(),
                "{case_name} char {i} extentHeight"
            );
        }
        assert_eq!(
            geometry.length,
            case["computedTextLength"].as_f64().unwrap(),
            "{case_name} computedTextLength",
        );
        let expected_bbox = case["bbox"].as_array().unwrap();
        for (axis, (actual, expected)) in geometry.bbox.iter().zip(expected_bbox.iter()).enumerate()
        {
            assert_eq!(
                *actual,
                expected.as_f64().unwrap(),
                "{case_name} bbox[{axis}]"
            );
        }
        let fixture_tspans = case["tspans"].as_array().unwrap();
        assert_eq!(
            geometry.tspans.len(),
            fixture_tspans.len(),
            "{case_name} tspan count"
        );
        for ((expected, actual), id) in fixture_tspans.iter().zip(&geometry.tspans).zip(tspan_ids) {
            let handle = tree.get_element_by_id(id).unwrap();
            assert_eq!(
                actual.source,
                source_id(DOCUMENT, handle),
                "{case_name} tspan {id} source"
            );
            let expected_bbox = expected["bbox"].as_array().unwrap();
            for (axis, (got, want)) in actual.bbox.iter().zip(expected_bbox.iter()).enumerate() {
                assert_eq!(
                    *got,
                    want.as_f64().unwrap(),
                    "{case_name} tspan {id} bbox[{axis}]"
                );
            }
            assert_eq!(
                actual.end_character - actual.start_character,
                expected["numChars"].as_u64().unwrap() as usize,
                "{case_name} tspan {id} char span"
            );
        }
    }

    #[test]
    fn admits_single_tspan_under_text_with_chrome158_positions() {
        assert_matches_fixture(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>AB<tspan id=s1>CD</tspan></text></svg>",
            "baseline-ab-tspan-cd",
            &["s1"],
        );
    }

    #[test]
    fn admits_shifted_origin_tspan_with_matching_character_positions() {
        assert_matches_fixture(
            "<svg><text id=t x=50 y=100 style='font-family:Probe;font-size:20px'>AB<tspan id=s1>CD</tspan></text></svg>",
            "text-origin-shift",
            &["s1"],
        );
    }

    #[test]
    fn admits_tspan_at_a_smaller_font_size_from_chrome_control() {
        assert_matches_fixture(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:16px'>AB<tspan id=s1>CD</tspan></text></svg>",
            "font-size-16",
            &["s1"],
        );
    }

    #[test]
    fn admits_interleaved_tspans_and_direct_text_with_cursor_resync() {
        assert_matches_fixture(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<tspan id=s1>B</tspan>C<tspan id=s2>D</tspan></text></svg>",
            "multi-tspan",
            &["s1", "s2"],
        );
    }

    #[test]
    fn admits_single_tspan_wrapping_the_whole_content() {
        assert_matches_fixture(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'><tspan id=s1>ABCD</tspan></text></svg>",
            "tspan-only-single-child",
            &["s1"],
        );
    }

    #[test]
    fn admits_direct_tspan_direct_order_with_two_cursor_resyncs() {
        assert_matches_fixture(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<tspan id=s1>B</tspan>CD</text></svg>",
            "trailing-text-after-tspan",
            &["s1"],
        );
    }

    #[test]
    fn admits_tspan_direct_order_with_single_cursor_resync() {
        assert_matches_fixture(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'><tspan id=s1>AB</tspan>CD</text></svg>",
            "leading-tspan-trailing-text",
            &["s1"],
        );
    }

    #[test]
    fn admits_plain_text_and_populates_no_tspan_entries() {
        assert_matches_fixture(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABCD</text></svg>",
            "text-only-no-tspan",
            &[],
        );
    }

    #[test]
    fn rejects_tspan_overriding_font_family() {
        let (tree, runs) = captured(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<tspan id=s1 style='font-family:Courier'>B</tspan></text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        assert!(!runs.contains_key(&source_id(DOCUMENT, text)));
    }

    #[test]
    fn rejects_tspan_overriding_font_size() {
        let (tree, runs) = captured(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<tspan id=s1 style='font-size:14px'>B</tspan></text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        assert!(!runs.contains_key(&source_id(DOCUMENT, text)));
    }

    #[test]
    fn rejects_tspan_with_positional_attributes() {
        for attr in [
            "x",
            "y",
            "dx",
            "dy",
            "rotate",
            "textLength",
            "lengthAdjust",
            "pathLength",
        ] {
            let markup = format!(
                "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<tspan id=s1 {attr}='5'>B</tspan></text></svg>",
            );
            let (tree, runs) = captured(&markup);
            let text = tree.get_element_by_id("t").unwrap();
            assert!(
                !runs.contains_key(&source_id(DOCUMENT, text)),
                "tspan with `{attr}` must be rejected",
            );
        }
    }

    #[test]
    fn rejects_three_level_nested_tspan_inside_tspan() {
        // Two levels of nesting are admitted (turbo-dom#667 batch 4); a third
        // level under the inner tspan must still be rejected by the walker.
        let (tree, runs) = captured(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<tspan id=s1>B<tspan id=s2>C<tspan>D</tspan></tspan></tspan></text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        assert!(!runs.contains_key(&source_id(DOCUMENT, text)));
    }

    #[test]
    fn rejects_text_with_non_tspan_element_child() {
        let (tree, runs) = captured(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<title>Caption</title>B</text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        assert!(!runs.contains_key(&source_id(DOCUMENT, text)));
    }

    #[test]
    fn union_bbox_takes_the_outer_envelope_across_segments() {
        let combined = union_bbox(Some([0.0, 0.0, 10.0, 5.0]), [8.0, 2.0, 20.0, 10.0]);
        assert_eq!(combined, [0.0, 0.0, 28.0, 12.0]);
        assert_eq!(union_bbox(None, [1.0, 2.0, 3.0, 4.0]), [1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn admits_two_level_nested_tspan_with_chrome158_positions() {
        assert_matches_nested(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<tspan id=s1>B<tspan id=s2>C</tspan>D</tspan>E</text></svg>",
            "nested-a-b-c-d-e",
            &["s1", "s2"],
        );
    }

    #[test]
    fn admits_nested_with_leading_inner_tspan() {
        assert_matches_nested(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'><tspan id=s1><tspan id=s2>AB</tspan>CD</tspan></text></svg>",
            "nested-leading-inner",
            &["s1", "s2"],
        );
    }

    #[test]
    fn admits_nested_with_trailing_inner_tspan() {
        assert_matches_nested(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'><tspan id=s1>AB<tspan id=s2>CD</tspan></tspan></text></svg>",
            "nested-trailing-inner",
            &["s1", "s2"],
        );
    }

    #[test]
    fn admits_nested_with_two_inner_tspan_siblings() {
        assert_matches_nested(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'><tspan id=s1><tspan id=s2>A</tspan><tspan id=s3>B</tspan></tspan></text></svg>",
            "nested-two-inner-siblings",
            &["s1", "s2", "s3"],
        );
    }

    #[test]
    fn admits_nested_tspan_at_a_smaller_font_size_from_chrome_control() {
        assert_matches_nested(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:16px'>A<tspan id=s1>B<tspan id=s2>C</tspan>D</tspan>E</text></svg>",
            "nested-font-size-16",
            &["s1", "s2"],
        );
    }

    #[test]
    fn admits_outer_tspan_whose_only_child_is_an_inner_tspan() {
        assert_matches_nested(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'><tspan id=s1><tspan id=s2>AB</tspan></tspan></text></svg>",
            "nested-only-inner",
            &["s1", "s2"],
        );
    }

    #[test]
    fn rejects_nested_inner_tspan_overriding_font_size() {
        let (tree, runs) = captured(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<tspan id=s1>B<tspan id=s2 style='font-size:14px'>C</tspan>D</tspan>E</text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        assert!(!runs.contains_key(&source_id(DOCUMENT, text)));
    }

    #[test]
    fn rejects_nested_inner_tspan_overriding_font_family() {
        let (tree, runs) = captured(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<tspan id=s1>B<tspan id=s2 style='font-family:Courier'>C</tspan>D</tspan>E</text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        assert!(!runs.contains_key(&source_id(DOCUMENT, text)));
    }

    #[test]
    fn rejects_nested_inner_tspan_with_positional_attributes() {
        for attr in ["x", "y", "dx", "dy", "rotate"] {
            let markup = format!(
                "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<tspan id=s1>B<tspan id=s2 {attr}='3'>C</tspan>D</tspan>E</text></svg>",
            );
            let (tree, runs) = captured(&markup);
            let text = tree.get_element_by_id("t").unwrap();
            assert!(
                !runs.contains_key(&source_id(DOCUMENT, text)),
                "nested tspan with `{attr}` must be rejected",
            );
        }
    }

    /// Chrome 158 `<text transform=…>AB<tspan>CD</tspan></text>` admission
    /// cases (turbo-dom#667 batch 5, see `svg_text_transform_chrome158.json`).
    const TRANSFORM_FIXTURE: &str =
        include_str!("../../tests/fixtures/svg_text_transform_chrome158.json");

    fn transform_case(name: &str) -> serde_json::Value {
        case_from(TRANSFORM_FIXTURE, name)
    }

    /// Admitted transforms whose 2x2 part is a pure rotation keep Chrome's
    /// pre-transform local geometry; the parsed matrix rides along.
    fn assert_matches_transform(
        markup: &str,
        case_name: &str,
        tspan_ids: &[&str],
        expected_ctm: [f64; 6],
    ) {
        let case = transform_case(case_name);
        let (tree, geometry) = admit_markup(markup);
        let chars = case["chars"].as_array().unwrap();
        assert_eq!(geometry.characters.len(), chars.len(), "{case_name} count");
        for (i, (actual, expected)) in geometry.characters.iter().zip(chars).enumerate() {
            assert_eq!(
                actual.start_x,
                expected["startX"].as_f64().unwrap(),
                "{case_name} char {i} startX"
            );
            assert_eq!(
                actual.end_x,
                expected["endX"].as_f64().unwrap(),
                "{case_name} char {i} endX"
            );
            assert_eq!(
                actual.baseline_y,
                expected["startY"].as_f64().unwrap(),
                "{case_name} char {i} baselineY"
            );
        }
        assert_eq!(
            geometry.length,
            case["computedTextLength"].as_f64().unwrap(),
            "{case_name} computedTextLength",
        );
        let expected_bbox = case["bbox"].as_array().unwrap();
        for (axis, (actual, expected)) in geometry.bbox.iter().zip(expected_bbox.iter()).enumerate()
        {
            assert_eq!(
                *actual,
                expected.as_f64().unwrap(),
                "{case_name} bbox[{axis}]"
            );
        }
        let fixture_tspans = case["tspans"].as_array().unwrap();
        assert_eq!(
            geometry.tspans.len(),
            fixture_tspans.len(),
            "{case_name} tspan count"
        );
        for ((expected, actual), id) in fixture_tspans.iter().zip(&geometry.tspans).zip(tspan_ids) {
            let handle = tree.get_element_by_id(id).unwrap();
            assert_eq!(
                actual.source,
                source_id(DOCUMENT, handle),
                "{case_name} tspan {id} source"
            );
            let expected_bbox = expected["bbox"].as_array().unwrap();
            for (axis, (got, want)) in actual.bbox.iter().zip(expected_bbox.iter()).enumerate() {
                assert_eq!(
                    *got,
                    want.as_f64().unwrap(),
                    "{case_name} tspan {id} bbox[{axis}]"
                );
            }
        }
        let got_ctm = geometry.transform.expect("admitted transform");
        for (axis, (got, want)) in got_ctm.iter().zip(expected_ctm.iter()).enumerate() {
            assert!(
                (got - want).abs() < 1e-12,
                "{case_name} ctm[{axis}] = {got}, want {want}"
            );
        }
    }

    #[test]
    fn admits_translate_x_only_transform_on_text() {
        assert_matches_transform(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px' transform='translate(7)'>AB<tspan id=s1>CD</tspan></text></svg>",
            "translate-x-only",
            &["s1"],
            [1.0, 0.0, 0.0, 1.0, 7.0, 0.0],
        );
    }

    #[test]
    fn admits_translate_x_y_transform_on_text() {
        assert_matches_transform(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px' transform='translate(7, 5)'>AB<tspan id=s1>CD</tspan></text></svg>",
            "translate-x-y",
            &["s1"],
            [1.0, 0.0, 0.0, 1.0, 7.0, 5.0],
        );
    }

    #[test]
    fn admits_matrix_identity_translate_on_text() {
        assert_matches_transform(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px' transform='matrix(1 0 0 1 10 20)'>AB<tspan id=s1>CD</tspan></text></svg>",
            "matrix-identity-translate",
            &["s1"],
            [1.0, 0.0, 0.0, 1.0, 10.0, 20.0],
        );
    }

    #[test]
    fn admits_scale_identity_transform_on_text() {
        assert_matches_transform(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px' transform='scale(1)'>AB<tspan id=s1>CD</tspan></text></svg>",
            "scale-identity",
            &["s1"],
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        );
    }

    #[test]
    fn admits_rotate_90_transform_on_text() {
        // Chrome 158 getCTM: [0, 1, -1, 0, 0, 0] with cos(90°) == 0.
        let (_, geometry) = admit_markup(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px' transform='rotate(90)'>AB<tspan id=s1>CD</tspan></text></svg>",
        );
        let ctm = geometry.transform.expect("rotate(90) admitted");
        // Expected CTM components.
        let expected = [0.0, 1.0, -1.0, 0.0, 0.0, 0.0];
        for (axis, (got, want)) in ctm.iter().zip(expected.iter()).enumerate() {
            assert!((got - want).abs() < 1e-12, "rotate-90 ctm[{axis}]");
        }
        assert_eq!(geometry.length, 55.59375);
    }

    #[test]
    fn admits_rotate_45_transform_on_text() {
        let (_, geometry) = admit_markup(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px' transform='rotate(45)'>AB<tspan id=s1>CD</tspan></text></svg>",
        );
        let ctm = geometry.transform.expect("rotate(45) admitted");
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let expected = [s, s, -s, s, 0.0, 0.0];
        for (axis, (got, want)) in ctm.iter().zip(expected.iter()).enumerate() {
            assert!((got - want).abs() < 1e-12, "rotate-45 ctm[{axis}]");
        }
        // Local pre-transform positions match the untransformed baseline.
        assert_eq!(geometry.length, 55.59375);
    }

    #[test]
    fn admits_rotate_around_origin_transform_on_text() {
        let (_, geometry) = admit_markup(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px' transform='rotate(45 50 50)'>AB<tspan id=s1>CD</tspan></text></svg>",
        );
        let ctm = geometry.transform.expect("rotate around origin admitted");
        assert!((ctm[0] - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
        assert!((ctm[4] - 50.0).abs() < 1e-12);
        assert!((ctm[5] - (-20.710_678_118_654_755)).abs() < 1e-9);
        assert_eq!(geometry.length, 55.59375);
    }

    #[test]
    fn admits_matrix_pure_rotation_transform_on_text() {
        let (_, geometry) = admit_markup(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px' transform='matrix(0 1 -1 0 25 40)'>AB<tspan id=s1>CD</tspan></text></svg>",
        );
        let ctm = geometry.transform.expect("pure-rotation matrix admitted");
        let expected = [0.0, 1.0, -1.0, 0.0, 25.0, 40.0];
        for (axis, (got, want)) in ctm.iter().zip(expected.iter()).enumerate() {
            assert!(
                (got - want).abs() < 1e-12,
                "matrix-pure-rotation ctm[{axis}]"
            );
        }
        assert_eq!(geometry.length, 55.59375);
    }

    #[test]
    fn admits_plain_text_transform_without_tspan() {
        let (_, geometry) = admit_markup(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px' transform='translate(12 3)'>ABCD</text></svg>",
        );
        let ctm = geometry.transform.expect("translate admitted");
        assert_eq!(ctm, [1.0, 0.0, 0.0, 1.0, 12.0, 3.0]);
        assert!(geometry.tspans.is_empty());
    }

    #[test]
    fn admits_text_without_transform_leaves_matrix_empty() {
        let (_, geometry) = admit_markup(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABCD</text></svg>",
        );
        assert!(geometry.transform.is_none());
    }

    #[test]
    fn rejects_non_identity_scale_on_text() {
        for value in ["scale(2)", "scale(2 3)", "scale(0.5)", "scale(1 2)"] {
            let markup = format!(
                "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px' transform='{value}'>ABCD</text></svg>",
            );
            let (tree, runs) = captured(&markup);
            let text = tree.get_element_by_id("t").unwrap();
            assert!(
                !runs.contains_key(&source_id(DOCUMENT, text)),
                "non-identity {value} must be rejected",
            );
        }
    }

    #[test]
    fn rejects_skew_and_translate3d_transforms_on_text() {
        for value in [
            "skewX(30)",
            "skewY(15)",
            "translate3d(5, 6, 0)",
            "translate(5) scale(2)",
            "translate(5px)",
            "translate(bogus)",
            "matrix(2 0 0 2 3 4)",
            "matrix(1 0 1 1 0 0)",
        ] {
            let markup = format!(
                "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px' transform='{value}'>ABCD</text></svg>",
            );
            let (tree, runs) = captured(&markup);
            let text = tree.get_element_by_id("t").unwrap();
            assert!(
                !runs.contains_key(&source_id(DOCUMENT, text)),
                "{value} must be rejected",
            );
        }
    }

    #[test]
    fn rejects_tspan_level_transform_attribute() {
        let (tree, runs) = captured(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<tspan id=s1 transform='translate(5)'>B</tspan></text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        assert!(!runs.contains_key(&source_id(DOCUMENT, text)));
    }

    #[test]
    fn parse_text_transform_recognizes_rigid_shapes() {
        assert_eq!(
            parse_text_transform("translate(5)"),
            Some([1.0, 0.0, 0.0, 1.0, 5.0, 0.0])
        );
        assert_eq!(
            parse_text_transform("translate(5, 6)"),
            Some([1.0, 0.0, 0.0, 1.0, 5.0, 6.0])
        );
        assert_eq!(
            parse_text_transform("scale(1)"),
            Some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0])
        );
        assert_eq!(
            parse_text_transform("matrix(1 0 0 1 2 3)"),
            Some([1.0, 0.0, 0.0, 1.0, 2.0, 3.0])
        );
        assert!(parse_text_transform("scale(2)").is_none());
        assert!(parse_text_transform("skewX(30)").is_none());
        assert!(parse_text_transform("translate3d(1, 2, 3)").is_none());
        assert!(parse_text_transform("rotate").is_none());
        assert!(parse_text_transform("rotate(90").is_none());
        assert!(parse_text_transform("rotate(90)!").is_none());
        assert!(parse_text_transform("matrix(1 0 1 1 0 0)").is_none());
        assert!(parse_text_transform("matrix(1 0 0 1 inf 0)").is_none());
        assert!(parse_text_transform("rotate(90, 50)").is_none());
    }

    /// Chrome 158 `<text><textPath href="#p">AB</textPath></text>` admission
    /// cases (turbo-dom#667 batch 6, see `svg_textpath_chrome158.json`).
    const TEXTPATH_FIXTURE: &str = include_str!("../../tests/fixtures/svg_textpath_chrome158.json");

    fn textpath_case(name: &str) -> serde_json::Value {
        case_from(TEXTPATH_FIXTURE, name)
    }

    /// Apply a 2x2+translation affine to a local point, matching the
    /// `[a b c d e f]` convention used by [`SvgTextSimpleGeometry::transform`].
    fn apply_transform(m: [f64; 6], x: f64, y: f64) -> (f64, f64) {
        (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
    }

    /// Verify that an admitted straight-line textPath run matches Chrome's
    /// `getStartPositionOfChar` / `getEndPositionOfChar` for the named
    /// fixture case. Chrome reports per-character positions as unrounded
    /// cumulative advances along the path (the "hit end" the simple source
    /// map also exposes), so we feed those through the geometry's transform
    /// to reach the fixture's SVG-space positions.
    fn assert_matches_textpath(markup: &str, case_name: &str) {
        let case = textpath_case(case_name);
        let (tree, runs) = captured(markup);
        let text = tree.get_element_by_id("t").unwrap();
        let (geometry, hit_ends) = runs.get(&source_id(DOCUMENT, text)).expect("admitted run");
        let ctm = geometry.transform.expect("admitted textPath transform");
        let fixture_chars = case["chars"].as_array().unwrap();
        assert_eq!(
            geometry.characters.len(),
            fixture_chars.len(),
            "{case_name} char count",
        );
        assert_eq!(hit_ends.len(), fixture_chars.len());
        // Chrome's per-character textPath positions are the cumulative sum
        // of each glyph's advance ceil-quantized to the 1/64 px grid, not
        // the ceil of the unrounded cumulative cursor the stored
        // `end_x`/`start_x` fields carry. Reconstruct the chain from the
        // unrounded hit ends so the comparison matches `getStartPositionOfChar`.
        let mut chain = Vec::with_capacity(hit_ends.len() + 1);
        chain.push(0.0_f64);
        let mut cumulative = 0.0_f64;
        let mut previous = 0.0_f64;
        for end in hit_ends {
            let advance = end - previous;
            let advance_quantized = (advance * 64.0).ceil() / 64.0;
            cumulative += advance_quantized;
            chain.push(cumulative);
            previous = *end;
        }
        for (i, expected) in fixture_chars.iter().enumerate() {
            let start_cursor = chain[i];
            let end_cursor = chain[i + 1];
            let (start_x, start_y) = apply_transform(ctm, start_cursor, 0.0);
            let (end_x, end_y) = apply_transform(ctm, end_cursor, 0.0);
            let fixture_start_x = expected["startX"].as_f64().unwrap();
            let fixture_start_y = expected["startY"].as_f64().unwrap();
            let fixture_end_x = expected["endX"].as_f64().unwrap();
            let fixture_end_y = expected["endY"].as_f64().unwrap();
            assert!(
                (start_x - fixture_start_x).abs() < 1e-3,
                "{case_name} char {i} startX = {start_x}, want {fixture_start_x}",
            );
            assert!(
                (start_y - fixture_start_y).abs() < 1e-3,
                "{case_name} char {i} startY = {start_y}, want {fixture_start_y}",
            );
            assert!(
                (end_x - fixture_end_x).abs() < 1e-3,
                "{case_name} char {i} endX = {end_x}, want {fixture_end_x}",
            );
            assert!(
                (end_y - fixture_end_y).abs() < 1e-3,
                "{case_name} char {i} endY = {end_y}, want {fixture_end_y}",
            );
        }
    }

    #[test]
    fn admits_straight_horizontal_textpath_run() {
        assert_matches_textpath(
            "<svg xmlns='http://www.w3.org/2000/svg'><defs><path id=p d='M 10 50 L 400 50'/></defs>\
             <text id=t style='font-family:Probe;font-size:20px'>\
             <textPath href='#p'>ABC</textPath></text></svg>",
            "straight-horizontal",
        );
    }

    #[test]
    fn admits_straight_angled_textpath_run() {
        assert_matches_textpath(
            "<svg xmlns='http://www.w3.org/2000/svg'><defs><path id=p d='M 10 100 L 310 40'/></defs>\
             <text id=t style='font-family:Probe;font-size:20px'>\
             <textPath href='#p'>ABC</textPath></text></svg>",
            "straight-angled",
        );
    }

    #[test]
    fn admits_straight_vertical_textpath_run() {
        assert_matches_textpath(
            "<svg xmlns='http://www.w3.org/2000/svg'><defs><path id=p d='M 100 10 L 100 300'/></defs>\
             <text id=t style='font-family:Probe;font-size:20px'>\
             <textPath href='#p'>ABC</textPath></text></svg>",
            "straight-vertical-down",
        );
    }

    #[test]
    fn admits_textpath_with_numeric_start_offset() {
        assert_matches_textpath(
            "<svg xmlns='http://www.w3.org/2000/svg'><defs><path id=p d='M 10 50 L 400 50'/></defs>\
             <text id=t style='font-family:Probe;font-size:20px'>\
             <textPath href='#p' startOffset='30'>ABC</textPath></text></svg>",
            "straight-with-start-offset-number",
        );
    }

    #[test]
    fn admits_textpath_with_percent_start_offset() {
        assert_matches_textpath(
            "<svg xmlns='http://www.w3.org/2000/svg'><defs><path id=p d='M 10 50 L 410 50'/></defs>\
             <text id=t style='font-family:Probe;font-size:20px'>\
             <textPath href='#p' startOffset='25%'>ABC</textPath></text></svg>",
            "straight-with-start-offset-percent",
        );
    }

    #[test]
    fn admits_textpath_with_z_close() {
        assert_matches_textpath(
            "<svg xmlns='http://www.w3.org/2000/svg'><defs><path id=p d='M 10 50 L 400 50 Z'/></defs>\
             <text id=t style='font-family:Probe;font-size:20px'>\
             <textPath href='#p'>ABC</textPath></text></svg>",
            "straight-with-z-close",
        );
    }

    #[test]
    fn rejects_textpath_with_method_stretch() {
        let (tree, runs) = captured(
            "<svg xmlns='http://www.w3.org/2000/svg'><defs><path id=p d='M 10 50 L 400 50'/></defs>\
             <text id=t style='font-family:Probe;font-size:20px'>\
             <textPath href='#p' method='stretch'>ABC</textPath></text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        assert!(!runs.contains_key(&source_id(DOCUMENT, text)));
    }

    #[test]
    fn rejects_textpath_with_broken_href() {
        let (tree, runs) = captured(
            "<svg xmlns='http://www.w3.org/2000/svg'><defs><path id=p d='M 10 50 L 400 50'/></defs>\
             <text id=t style='font-family:Probe;font-size:20px'>\
             <textPath href='#missing'>ABC</textPath></text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        assert!(!runs.contains_key(&source_id(DOCUMENT, text)));
    }

    #[test]
    fn rejects_textpath_with_nested_tspan_child() {
        let (tree, runs) = captured(
            "<svg xmlns='http://www.w3.org/2000/svg'><defs><path id=p d='M 10 50 L 400 50'/></defs>\
             <text id=t style='font-family:Probe;font-size:20px'>\
             <textPath href='#p'>A<tspan>B</tspan>C</textPath></text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        assert!(!runs.contains_key(&source_id(DOCUMENT, text)));
    }

    #[test]
    fn rejects_textpath_whose_path_is_cubic_or_arc() {
        for d in [
            "M 10 50 C 100 10 300 10 400 50",
            "M 10 100 A 100 100 0 0 1 210 100",
            "M 10 50 L 100 50 M 200 100 L 400 100",
        ] {
            let markup = format!(
                "<svg xmlns='http://www.w3.org/2000/svg'><defs><path id=p d='{d}'/></defs>\
                 <text id=t style='font-family:Probe;font-size:20px'>\
                 <textPath href='#p'>ABC</textPath></text></svg>",
            );
            let (tree, runs) = captured(&markup);
            let text = tree.get_element_by_id("t").unwrap();
            assert!(
                !runs.contains_key(&source_id(DOCUMENT, text)),
                "d={d} must be rejected",
            );
        }
    }

    #[test]
    fn rejects_textpath_with_text_length_or_length_adjust() {
        for attrs in ["textLength='100'", "lengthAdjust='spacing'"] {
            let markup = format!(
                "<svg xmlns='http://www.w3.org/2000/svg'><defs><path id=p d='M 10 50 L 400 50'/></defs>\
                 <text id=t style='font-family:Probe;font-size:20px'>\
                 <textPath href='#p' {attrs}>ABC</textPath></text></svg>",
            );
            let (tree, runs) = captured(&markup);
            let text = tree.get_element_by_id("t").unwrap();
            assert!(
                !runs.contains_key(&source_id(DOCUMENT, text)),
                "{attrs} must be rejected",
            );
        }
    }

    /// Chrome 158 multi-font `<text font-family=A>AB<tspan font-family=B>CD
    /// </tspan>EF</text>` admission cases (turbo-dom#667 multi-font batch; see
    /// `svg_multi_font_tspan_chrome158.json`).
    const MULTI_FONT_FIXTURE: &str =
        include_str!("../../tests/fixtures/svg_multi_font_tspan_chrome158.json");

    fn multi_font_case(name: &str) -> serde_json::Value {
        case_from(MULTI_FONT_FIXTURE, name)
    }

    fn captured_multi_font(
        html: &str,
    ) -> (Tree, BTreeMap<SourceId, (SvgTextSimpleGeometry, Vec<f64>)>) {
        captured_with(html, |_, fonts| {
            for (family, bytes) in [
                ("probe-serif", CERTIFIED_FONTS[0]),
                ("probe-sans", CERTIFIED_FONTS[1]),
                ("probe-mono", CERTIFIED_FONTS[2]),
            ] {
                fonts.add(
                    crate::FontFace::from_web_font_bytes(bytes.to_vec(), family, 400, false)
                        .unwrap()
                        .with_certified_svg_text_metrics(),
                );
            }
        })
    }

    fn admit_multi_font(markup: &str) -> (Tree, SvgTextSimpleGeometry) {
        let (tree, runs) = captured_multi_font(markup);
        let text = tree.get_element_by_id("t").unwrap();
        let geometry = runs
            .get(&source_id(DOCUMENT, text))
            .map(|(geometry, _)| geometry.clone())
            .expect("certified multi-font run");
        (tree, geometry)
    }

    fn assert_multi_font_matches(markup: &str, case_name: &str, tspan_ids: &[&str]) {
        let case = multi_font_case(case_name);
        let (tree, geometry) = admit_multi_font(markup);
        let chars = case["chars"].as_array().unwrap();
        assert_eq!(geometry.characters.len(), chars.len(), "{case_name} count");
        for (i, (actual, expected)) in geometry.characters.iter().zip(chars).enumerate() {
            assert_eq!(
                actual.start_x,
                expected["startX"].as_f64().unwrap(),
                "{case_name} char {i} startX",
            );
            assert_eq!(
                actual.end_x,
                expected["endX"].as_f64().unwrap(),
                "{case_name} char {i} endX",
            );
            assert_eq!(
                actual.baseline_y,
                expected["startY"].as_f64().unwrap(),
                "{case_name} char {i} baselineY",
            );
            assert_eq!(
                actual.extent_y,
                expected["extentY"].as_f64().unwrap(),
                "{case_name} char {i} extentY",
            );
            assert_eq!(
                actual.extent_height,
                expected["extentHeight"].as_f64().unwrap(),
                "{case_name} char {i} extentHeight",
            );
        }
        assert_eq!(
            geometry.length,
            case["computedTextLength"].as_f64().unwrap(),
            "{case_name} computedTextLength",
        );
        let expected_bbox = case["bbox"].as_array().unwrap();
        for (axis, (actual, expected)) in geometry.bbox.iter().zip(expected_bbox.iter()).enumerate()
        {
            assert_eq!(
                *actual,
                expected.as_f64().unwrap(),
                "{case_name} bbox[{axis}]",
            );
        }
        let fixture_tspans = case["tspans"].as_array().unwrap();
        assert_eq!(
            geometry.tspans.len(),
            fixture_tspans.len(),
            "{case_name} tspan count",
        );
        for ((expected, actual), id) in fixture_tspans.iter().zip(&geometry.tspans).zip(tspan_ids) {
            let handle = tree.get_element_by_id(id).unwrap();
            assert_eq!(
                actual.source,
                source_id(DOCUMENT, handle),
                "{case_name} tspan {id} source",
            );
            let expected_bbox = expected["bbox"].as_array().unwrap();
            for (axis, (got, want)) in actual.bbox.iter().zip(expected_bbox.iter()).enumerate() {
                assert_eq!(
                    *got,
                    want.as_f64().unwrap(),
                    "{case_name} tspan {id} bbox[{axis}]",
                );
            }
            assert_eq!(
                actual.end_character - actual.start_character,
                expected["numChars"].as_u64().unwrap() as usize,
                "{case_name} tspan {id} char span",
            );
        }
    }

    #[test]
    fn admits_serif_text_with_sans_tspan() {
        assert_multi_font_matches(
            "<svg><text id=t x=10 y=30 style='font-family:probe-serif;font-size:20px'>AB<tspan id=s1 style='font-family:probe-sans'>CD</tspan>EF</text></svg>",
            "serif-text-sans-tspan",
            &["s1"],
        );
    }

    #[test]
    fn admits_sans_text_with_mono_tspan() {
        assert_multi_font_matches(
            "<svg><text id=t x=10 y=30 style='font-family:probe-sans;font-size:20px'>AB<tspan id=s1 style='font-family:probe-mono'>CD</tspan>EF</text></svg>",
            "sans-text-mono-tspan",
            &["s1"],
        );
    }

    #[test]
    fn admits_leading_mono_tspan_under_serif_text() {
        assert_multi_font_matches(
            "<svg><text id=t x=10 y=30 style='font-family:probe-serif;font-size:20px'><tspan id=s1 style='font-family:probe-mono'>AB</tspan>CD</text></svg>",
            "serif-text-mono-tspan-leading",
            &["s1"],
        );
    }

    #[test]
    fn admits_trailing_sans_tspan_under_serif_text() {
        assert_multi_font_matches(
            "<svg><text id=t x=10 y=30 style='font-family:probe-serif;font-size:20px'>ABCD<tspan id=s1 style='font-family:probe-sans'>EF</tspan></text></svg>",
            "serif-text-sans-tspan-trailing",
            &["s1"],
        );
    }

    #[test]
    fn admits_two_font_switches_sans_serif_sans() {
        assert_multi_font_matches(
            "<svg><text id=t x=10 y=30 style='font-family:probe-sans;font-size:20px'>A<tspan id=s1 style='font-family:probe-serif'>B</tspan>C<tspan id=s2 style='font-family:probe-serif'>D</tspan>E</text></svg>",
            "two-switches-sans-serif-sans",
            &["s1", "s2"],
        );
    }

    #[test]
    fn admits_two_font_switches_serif_sans_mono() {
        assert_multi_font_matches(
            "<svg><text id=t x=10 y=30 style='font-family:probe-serif;font-size:20px'>A<tspan id=s1 style='font-family:probe-sans'>B</tspan>C<tspan id=s2 style='font-family:probe-mono'>D</tspan>E</text></svg>",
            "two-switches-serif-sans-mono",
            &["s1", "s2"],
        );
    }

    #[test]
    fn multi_font_same_font_tspan_still_admits() {
        assert_multi_font_matches(
            "<svg><text id=t x=10 y=30 style='font-family:probe-serif;font-size:20px'>AB<tspan id=s1 style='font-family:probe-serif'>CD</tspan></text></svg>",
            "same-font-still-admits",
            &["s1"],
        );
    }

    #[test]
    fn admits_shifted_origin_multi_font_run() {
        assert_multi_font_matches(
            "<svg><text id=t x=50 y=100 style='font-family:probe-serif;font-size:20px'>AB<tspan id=s1 style='font-family:probe-sans'>CD</tspan></text></svg>",
            "shifted-origin-multi-font",
            &["s1"],
        );
    }

    #[test]
    fn rejects_multi_font_tspan_naming_unknown_family() {
        let (tree, runs) = captured_multi_font(
            "<svg><text id=t x=10 y=30 style='font-family:probe-serif;font-size:20px'>A<tspan id=s1 style='font-family:does-not-exist-family'>B</tspan></text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        assert!(!runs.contains_key(&source_id(DOCUMENT, text)));
    }

    #[test]
    fn rejects_multi_font_tspan_overriding_font_size() {
        let (tree, runs) = captured_multi_font(
            "<svg><text id=t x=10 y=30 style='font-family:probe-serif;font-size:20px'>A<tspan id=s1 style='font-family:probe-sans;font-size:14px'>B</tspan></text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        assert!(!runs.contains_key(&source_id(DOCUMENT, text)));
    }
}
