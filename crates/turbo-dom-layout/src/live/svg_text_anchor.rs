//! Chrome 158's `SVGTextElement.getBBox()` accounting for `text-anchor`
//! (start / middle / end), per-character `x` and `y` lists, and
//! `textLength` paired with `lengthAdjust` (`spacing` and
//! `spacingAndGlyphs`) ([miaskiewicz/turbo-dom#667]).
//!
//! The admission layers on top of [`crate::live::svg_text`]'s simple-run
//! guard (certified Liberation Serif / Inter / Fira Code face, integral
//! `font-size`, ASCII alphanumeric single-text-child body, no `<tspan>`
//! children, no `dx`/`dy`/`rotate`). On top of it this module accepts an
//! `x`-attribute list with one or more entries, a `y`-attribute list with
//! one or more entries, a positive finite `textLength` value, and a
//! `lengthAdjust` of `spacing` (default) or `spacingAndGlyphs`, plus any
//! `text-anchor` from the computed style. Chars with an explicit `x` or
//! `y` start a new text chunk (SVG 2 §11.5): shaping restarts per chunk
//! (kerning does not cross a chunk boundary) so advances match Chrome's.
//! The returned rectangle unions each character's `[pen_x, pen_x +
//! advance, y - ascent, y + descent]` box after anchor and `textLength`
//! adjustments; the probe `scripts/svg-text-anchor-extremes-chrome-control.mjs`
//! captures Chrome 158's `getBBox()` for 16 reviewed cases, and the
//! fixture `crates/turbo-dom-layout/tests/fixtures/svg_text_anchor_extremes_chrome158.json`
//! asserts the admission inside 1/64 px.
//!
//! `textLength` with a multi-chunk run (more than one explicit `x`-list
//! entry, or more than one `y`-list entry) stays out of this slice: Blink
//! distributes the adjustment per chunk with rules this module has no
//! Chrome evidence for yet. Any other attribute, style, namespace, or
//! family declines the element so the embedder's JS stub keeps its own
//! fallback.
//!
//! [miaskiewicz/turbo-dom#667]: https://github.com/miaskiewicz/turbo-dom/issues/667

use std::collections::BTreeMap;

use turbo_dom::Handle;

use super::{source_id, LiveCapture, LiveStyle};
use crate::layout_snapshot::{Rect, SourceId};
use crate::style::ComputedStyle;
use crate::svg_text_sources::{SvgTextSource, SvgTextSourceMap};
use crate::{Attr, FontFace, FontRegistry, StyledElement, StyledNode};

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// Maximum admitted characters per `<text>` element (defensive bound against
/// pathological `x`/`y` lists; Chrome's own soft limit is much higher).
const MAX_CHARACTERS: usize = 512;

/// Collect Chrome 158's `<text>` bounding rectangles for every admitted
/// element in the styled forest. Missing entries decline (unadmitted or
/// unknown source).
pub(super) fn collect(
    style: &LiveStyle,
    capture: &LiveCapture,
    styled: &[StyledNode],
    fonts: &FontRegistry,
) -> BTreeMap<SourceId, Rect> {
    let mut out = BTreeMap::new();
    walk(style, capture, styled, fonts, true, false, &mut out);
    out
}

fn walk(
    style: &LiveStyle,
    capture: &LiveCapture,
    nodes: &[StyledNode],
    fonts: &FontRegistry,
    ancestors_visible: bool,
    inside_svg: bool,
    out: &mut BTreeMap<SourceId, Rect>,
) {
    for node in nodes {
        walk_node(
            style,
            capture,
            node,
            fonts,
            ancestors_visible,
            inside_svg,
            out,
        );
    }
}

fn walk_node(
    style: &LiveStyle,
    capture: &LiveCapture,
    node: &StyledNode,
    fonts: &FontRegistry,
    ancestors_visible: bool,
    inside_svg: bool,
    out: &mut BTreeMap<SourceId, Rect>,
) {
    let StyledNode::Element(element) = node else {
        return;
    };
    let Some(handle) = element.source else {
        return;
    };
    let descriptor = element_descriptor(style, element, handle);
    let visible = ancestors_visible && !is_hidden(&element.style);
    let nested_svg = inside_svg || descriptor.is_svg_root();
    collect_text_element(
        style,
        capture,
        element,
        handle,
        fonts,
        &descriptor,
        visible,
        nested_svg,
        out,
    );
    walk(
        style,
        capture,
        &element.children,
        fonts,
        visible,
        nested_svg && !descriptor.is_foreign_object(),
        out,
    );
}

#[allow(clippy::too_many_arguments)]
fn collect_text_element(
    style: &LiveStyle,
    capture: &LiveCapture,
    element: &StyledElement,
    handle: Handle,
    fonts: &FontRegistry,
    descriptor: &ElementDescriptor,
    visible: bool,
    nested_svg: bool,
    out: &mut BTreeMap<SourceId, Rect>,
) {
    if !(visible && nested_svg && descriptor.is_text()) {
        return;
    }
    if let Some(rect) = admit(style, capture, element, fonts) {
        out.insert(source_id(capture.document, handle), rect);
    }
}

struct ElementDescriptor {
    text: bool,
    svg_root: bool,
    foreign_object: bool,
}

impl ElementDescriptor {
    fn is_text(&self) -> bool {
        self.text
    }
    fn is_svg_root(&self) -> bool {
        self.svg_root
    }
    fn is_foreign_object(&self) -> bool {
        self.foreign_object
    }
}

fn element_descriptor(
    style: &LiveStyle,
    _element: &StyledElement,
    handle: Handle,
) -> ElementDescriptor {
    let svg_namespace = style.tree.tree.namespace_uri(handle) == Some(SVG_NAMESPACE);
    let local = style.tree.tree.local_name(handle).unwrap_or("");
    ElementDescriptor {
        text: svg_namespace && local == "text",
        svg_root: svg_namespace && local == "svg",
        foreign_object: local == "foreignObject",
    }
}

fn is_hidden(style: &ComputedStyle) -> bool {
    matches!(style.get("display"), Some("none" | "contents"))
}

fn admit(
    style: &LiveStyle,
    capture: &LiveCapture,
    element: &StyledElement,
    fonts: &FontRegistry,
) -> Option<Rect> {
    let anchor = parse_anchor(&element.style)?;
    let face = admit_style_and_face(&element.style, fonts)?;
    let size = run_font_size(&element.style)?;
    if !valid_font_size(size) {
        return None;
    }
    let coords = parse_text_coordinates(element)?;
    let text = read_single_text_child(style, element, capture)?;
    if !valid_text_body(&text) {
        return None;
    }
    build_rect(&text, size, face, &coords, anchor)
}

fn admit_style_and_face<'a>(
    style: &ComputedStyle,
    fonts: &'a FontRegistry,
) -> Option<&'a FontFace> {
    supported_text_style(style).then_some(())?;
    certified_face(style, fonts)
}

fn valid_font_size(size: f32) -> bool {
    size.is_finite() && size > 0.0 && size.fract() == 0.0 && size <= 512.0
}

fn valid_text_body(text: &str) -> bool {
    !text.is_empty()
        && text.chars().count() <= MAX_CHARACTERS
        && text.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn read_single_text_child(
    style: &LiveStyle,
    element: &StyledElement,
    capture: &LiveCapture,
) -> Option<String> {
    let child_id = single_text_child(style, element, capture)?;
    let units = capture.original_text.get(&child_id)?;
    String::from_utf16(units).ok()
}

fn parse_anchor(style: &ComputedStyle) -> Option<TextAnchor> {
    match style.get("text-anchor").unwrap_or("start").trim() {
        "start" => Some(TextAnchor::Start),
        "middle" => Some(TextAnchor::Middle),
        "end" => Some(TextAnchor::End),
        _ => None,
    }
}

/// Chrome 158's three `text-anchor` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAnchor {
    Start,
    Middle,
    End,
}

/// The parsed input to [`compute_text_anchor_rect`].
#[derive(Debug, Clone)]
pub struct TextAnchorInput<'a> {
    /// ASCII alphanumeric characters only (the admission reuses the
    /// certified simple-run guard from [`crate::live::svg_text`]).
    pub text: &'a str,
    /// The `<text>` element's `font-size` in CSS pixels; must be
    /// finite, positive, and integral (Chrome's grid for simple runs).
    pub font_size: f32,
    /// A certified Liberation Serif / Inter / Fira Code face loaded as a
    /// web font (shaped to match Chrome's output byte-for-byte on
    /// admitted runs).
    pub face: &'a FontFace,
    /// The `x` attribute parsed as a list of numbers; `None` means the
    /// attribute was absent (treated as `[0]`).
    pub x: Option<&'a [f32]>,
    /// The `y` attribute parsed as a list of numbers; `None` means the
    /// attribute was absent (treated as `[0]`).
    pub y: Option<&'a [f32]>,
    /// The `textLength` attribute value, or `None` when absent.
    pub text_length: Option<f32>,
    /// `true` for `lengthAdjust="spacingAndGlyphs"`, `false` for
    /// `spacing` (the default). Ignored when `text_length` is `None`.
    pub length_adjust_glyphs: bool,
    /// The computed `text-anchor` value.
    pub anchor: TextAnchor,
}

/// Compute Chrome 158's `<text>` bounding rectangle for an admitted
/// element, given its text, font, positioning attributes and anchor.
/// Returns `None` when the admission declines (non-ASCII text,
/// non-integral font size, degenerate `textLength`, or `textLength` on a
/// multi-chunk run).
#[must_use]
pub fn compute_text_anchor_rect(input: &TextAnchorInput<'_>) -> Option<Rect> {
    if !valid_text_body(input.text) || !valid_font_size(input.font_size) {
        return None;
    }
    let coords = build_input_coords(input)?;
    build_rect(
        input.text,
        input.font_size,
        input.face,
        &coords,
        input.anchor,
    )
}

fn build_input_coords(input: &TextAnchorInput<'_>) -> Option<TextCoordinates> {
    let mut x = input.x.unwrap_or(&[]).to_vec();
    let mut y = input.y.unwrap_or(&[]).to_vec();
    if x.is_empty() {
        x.push(0.0);
    }
    if y.is_empty() {
        y.push(0.0);
    }
    if !x.iter().chain(y.iter()).all(|v| v.is_finite()) {
        return None;
    }
    let length = input
        .text_length
        .map(validate_text_length)
        .transpose()
        .ok()?;
    Some(TextCoordinates {
        x,
        y,
        length,
        length_adjust_glyphs: input.length_adjust_glyphs,
    })
}

fn validate_text_length(value: f32) -> Result<f32, ()> {
    if value.is_finite() && value >= 0.0 {
        Ok(value)
    } else {
        Err(())
    }
}

fn supported_text_style(style: &ComputedStyle) -> bool {
    const NORMALS: &[(&str, &[&str])] = &[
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
        ("transform", &["none"]),
        ("filter", &["none"]),
    ];
    NORMALS
        .iter()
        .all(|(name, allowed)| allows_property(style, name, allowed))
}

fn allows_property(style: &ComputedStyle, name: &str, allowed: &[&str]) -> bool {
    style
        .get(name)
        .is_none_or(|value| allowed.contains(&value.trim()))
}

fn run_font_size(style: &ComputedStyle) -> Option<f32> {
    match style.get("font-size") {
        Some(v) => v.strip_suffix("px")?.parse::<f32>().ok(),
        None => Some(16.0),
    }
}

fn certified_face<'a>(style: &ComputedStyle, fonts: &'a FontRegistry) -> Option<&'a FontFace> {
    let family = extract_single_family(style, fonts)?;
    let face = fonts.select(&[family], 400, false)?;
    certified_face_matches(face, family).then_some(face)
}

fn extract_single_family<'a>(style: &'a ComputedStyle, fonts: &FontRegistry) -> Option<&'a str> {
    let family = style.get("font-family")?.trim().trim_matches(['\'', '"']);
    if family.contains(',') || !fonts.has_single_family_face(family) {
        return None;
    }
    Some(family)
}

fn certified_face_matches(face: &FontFace, family: &str) -> bool {
    face.is_web_font()
        && face.svg_text_metrics_certified()
        && face.index() == 0
        && face.weight() == 400
        && !face.is_italic()
        && face.family().eq_ignore_ascii_case(family)
}

/// Parsed `<text>` coordinate attributes. Lists keep numeric entries in
/// order; `None` for `x` / `y` means the attribute was absent (treated as
/// a single-entry list of `0`). `length` is `None` when `textLength` is
/// absent; `length_adjust_glyphs` is `true` for `spacingAndGlyphs`.
#[derive(Debug, Clone)]
struct TextCoordinates {
    x: Vec<f32>,
    y: Vec<f32>,
    length: Option<f32>,
    length_adjust_glyphs: bool,
}

fn parse_text_coordinates(element: &StyledElement) -> Option<TextCoordinates> {
    let mut coords = TextCoordinates {
        x: Vec::new(),
        y: Vec::new(),
        length: None,
        length_adjust_glyphs: false,
    };
    let mut saw_x = false;
    let mut saw_y = false;
    for attr in &element.attrs {
        apply_text_attribute(attr, &mut coords, &mut saw_x, &mut saw_y)?;
    }
    finalize_coordinates(coords, saw_x, saw_y)
}

fn apply_text_attribute(
    attr: &Attr,
    coords: &mut TextCoordinates,
    saw_x: &mut bool,
    saw_y: &mut bool,
) -> Option<()> {
    match attr.name.as_str() {
        "x" => {
            *saw_x = true;
            coords.x = parse_number_list(&attr.value)?;
        }
        "y" => {
            *saw_y = true;
            coords.y = parse_number_list(&attr.value)?;
        }
        "textLength" => coords.length = Some(parse_text_length(&attr.value)?),
        "lengthAdjust" => coords.length_adjust_glyphs = parse_length_adjust(&attr.value)?,
        name => return permissible_attr_name(name),
    }
    Some(())
}

fn parse_text_length(raw: &str) -> Option<f32> {
    let value: f32 = raw.trim().parse().ok()?;
    (value.is_finite() && value >= 0.0).then_some(value)
}

fn parse_length_adjust(raw: &str) -> Option<bool> {
    match raw.trim() {
        "spacing" => Some(false),
        "spacingAndGlyphs" => Some(true),
        _ => None,
    }
}

fn permissible_attr_name(name: &str) -> Option<()> {
    matches!(
        name,
        "id" | "class" | "style" | "fill" | "stroke" | "font-size" | "font-family" | "text-anchor"
    )
    .then_some(())
}

fn finalize_coordinates(
    mut coords: TextCoordinates,
    saw_x: bool,
    saw_y: bool,
) -> Option<TextCoordinates> {
    if (saw_x && coords.x.is_empty()) || (saw_y && coords.y.is_empty()) {
        return None;
    }
    if coords.x.is_empty() {
        coords.x.push(0.0);
    }
    if coords.y.is_empty() {
        coords.y.push(0.0);
    }
    Some(coords)
}

fn parse_number_list(raw: &str) -> Option<Vec<f32>> {
    let mut out = Vec::new();
    for token in raw.split(|c: char| c.is_ascii_whitespace() || c == ',') {
        if token.is_empty() {
            continue;
        }
        let value: f32 = token.parse().ok()?;
        if !value.is_finite() {
            return None;
        }
        out.push(value);
    }
    Some(out)
}

fn single_text_child(
    style: &LiveStyle,
    element: &StyledElement,
    capture: &LiveCapture,
) -> Option<SourceId> {
    let [StyledNode::Text(text)] = element.children.as_slice() else {
        return None;
    };
    let text_handle = text.source?;
    (style.tree.tree.node_type(text_handle) == turbo_dom::rtdom::tree::NodeType::Text)
        .then_some(source_id(capture.document, text_handle))
}

/// Shape the admitted chunks of `text` and compose the anchored bounding
/// rectangle Chrome 158's `<text>`'s `getBBox()` returns.
fn build_rect(
    text: &str,
    size: f32,
    face: &FontFace,
    coords: &TextCoordinates,
    anchor: TextAnchor,
) -> Option<Rect> {
    let chars: Vec<char> = text.chars().collect();
    let chunk_starts = chunk_starts_for(chars.len(), coords);
    if coords.length.is_some() && chunk_starts.len() > 1 {
        return None;
    }
    let metrics = face.html_metrics(size);
    let ascent = f64::from(metrics.ascent);
    let descent = f64::from(metrics.descent);
    if !ascent.is_finite() || !descent.is_finite() {
        return None;
    }
    let union = accumulate_union(
        &chars,
        &chunk_starts,
        face,
        size,
        coords,
        anchor,
        ascent,
        descent,
    )?;
    rect_from_union(union)
}

fn chunk_starts_for(n: usize, coords: &TextCoordinates) -> Vec<usize> {
    // text-chunk boundaries: a new chunk starts at the first character and
    // at any character with an explicit x or y (SVG 2 §11.5). The lists'
    // first entries always exist (the admission fills them).
    let mut starts = vec![0usize];
    for i in 1..n {
        if i < coords.x.len() || i < coords.y.len() {
            starts.push(i);
        }
    }
    starts
}

#[allow(clippy::too_many_arguments)]
fn accumulate_union(
    chars: &[char],
    chunk_starts: &[usize],
    face: &FontFace,
    size: f32,
    coords: &TextCoordinates,
    anchor: TextAnchor,
    ascent: f64,
    descent: f64,
) -> Option<[f64; 4]> {
    let mut state = ChunkWalkState {
        carry_x: f64::from(coords.x[0]),
        carry_y: f64::from(coords.y[0]),
        union: None,
    };
    for (idx, &start) in chunk_starts.iter().enumerate() {
        let end = chunk_starts.get(idx + 1).copied().unwrap_or(chars.len());
        let chunk = ChunkRequest {
            chars: &chars[start..end],
            start,
            face,
            size,
            coords,
            anchor,
            ascent,
            descent,
        };
        process_chunk(&chunk, &mut state)?;
    }
    state.union
}

struct ChunkWalkState {
    carry_x: f64,
    carry_y: f64,
    union: Option<[f64; 4]>,
}

struct ChunkRequest<'a> {
    chars: &'a [char],
    start: usize,
    face: &'a FontFace,
    size: f32,
    coords: &'a TextCoordinates,
    anchor: TextAnchor,
    ascent: f64,
    descent: f64,
}

fn process_chunk(req: &ChunkRequest<'_>, state: &mut ChunkWalkState) -> Option<()> {
    let chunk_text: String = req.chars.iter().collect();
    let anchor_x = req
        .coords
        .x
        .get(req.start)
        .copied()
        .map_or(state.carry_x, f64::from);
    let anchor_y = req
        .coords
        .y
        .get(req.start)
        .copied()
        .map_or(state.carry_y, f64::from);
    let geom = chunk_geometry(&chunk_text, req.face, req.size)?;
    let ys = chunk_y_positions(
        req.chars,
        req.start,
        anchor_y as f32,
        req.coords,
        state.carry_y,
    );
    let (shift, extent) = anchor_shift(req.anchor, geom.natural, req.coords, req.start);
    let chunk_origin_x = anchor_x + shift;
    state.union = union_chunk_boxes(req, state.union, &geom, &ys, chunk_origin_x, extent);
    state.carry_x = carry_after_chunk(&geom, chunk_origin_x, state.carry_x);
    if let Some(&last) = ys.last() {
        state.carry_y = last;
    }
    Some(())
}

fn union_chunk_boxes(
    req: &ChunkRequest<'_>,
    mut union: Option<[f64; 4]>,
    geom: &ChunkGeometry,
    ys: &[f64],
    chunk_origin_x: f64,
    extent: f64,
) -> Option<[f64; 4]> {
    for (i, &y_val) in ys.iter().enumerate() {
        let (abs_start, abs_end) =
            position_char(geom, i, chunk_origin_x, extent, req.coords, req.start);
        let top = y_val - req.ascent;
        let bottom = y_val + req.descent;
        union = Some(union_rect(union, [abs_start, abs_end, top, bottom]));
    }
    union
}

fn carry_after_chunk(geom: &ChunkGeometry, chunk_origin_x: f64, fallback: f64) -> f64 {
    geom.chars
        .last()
        .map_or(fallback, |&(_, local_end)| chunk_origin_x + local_end)
}

fn rect_from_union(union: [f64; 4]) -> Option<Rect> {
    let [left, right, top, bottom] = union;
    let width = right - left;
    let height = bottom - top;
    if [left, top, width, height].iter().any(|v| !v.is_finite()) {
        return None;
    }
    Some(Rect {
        x: left as f32,
        y: top as f32,
        width: width as f32,
        height: height as f32,
    })
}

/// One shaped chunk: the per-character grid-snapped `(start_x, end_x)`
/// pairs, laid out at chunk origin 0, and the chunk's Chrome-grid natural
/// extent (`SvgTextSimpleGeometry::length`).
struct ChunkGeometry {
    /// Per-character `(start_x, end_x)` in local chunk coordinates.
    chars: Vec<(f64, f64)>,
    /// Chrome's `getComputedTextLength` for this chunk (ceil-snapped total
    /// pen advance).
    natural: f64,
}

fn chunk_geometry(chunk_text: &str, face: &FontFace, size: f32) -> Option<ChunkGeometry> {
    let units: Vec<u16> = chunk_text.encode_utf16().collect();
    let source = SvgTextSource {
        id: SourceId(0),
        units: &units,
    };
    let map = SvgTextSourceMap::new(std::slice::from_ref(&source)).ok()?;
    let (geometry, _) = map
        .simple_geometry_and_hit_ends(face, size, 0.0, 0.0)
        .ok()??;
    if geometry.characters.len() != chunk_text.chars().count() {
        return None;
    }
    Some(ChunkGeometry {
        chars: geometry
            .characters
            .iter()
            .map(|c| (c.start_x, c.end_x))
            .collect(),
        natural: geometry.length,
    })
}

fn chunk_y_positions(
    chars: &[char],
    start: usize,
    anchor_y: f32,
    coords: &TextCoordinates,
    carry_y: f64,
) -> Vec<f64> {
    let mut out = Vec::with_capacity(chars.len());
    let mut current_y = if coords.y.get(start).is_some() {
        f64::from(anchor_y)
    } else {
        carry_y
    };
    for (i, _) in chars.iter().enumerate() {
        if i > 0 {
            if let Some(&y_explicit) = coords.y.get(start + i) {
                current_y = f64::from(y_explicit);
            }
        }
        out.push(current_y);
    }
    out
}

/// Chunk anchor shift and the chunk's effective horizontal extent.
/// `extent` is the width consumers (shift and `position_char`'s length
/// scaling / spacing) use: `textLength` when set at the first chunk,
/// otherwise the shaped natural extent.
fn anchor_shift(
    anchor: TextAnchor,
    natural: f64,
    coords: &TextCoordinates,
    start: usize,
) -> (f64, f64) {
    let extent = match coords.length {
        Some(v) if start == 0 => f64::from(v),
        _ => natural,
    };
    let shift = match anchor {
        TextAnchor::Start => 0.0,
        TextAnchor::Middle => -extent / 2.0,
        TextAnchor::End => -extent,
    };
    (shift, extent)
}

/// Map the i-th character's local `(start_x, end_x)` to absolute
/// coordinates, including any `textLength`-driven scaling (spacingAndGlyphs)
/// or inter-character delta (spacing).
fn position_char(
    geom: &ChunkGeometry,
    i: usize,
    chunk_origin_x: f64,
    extent: f64,
    coords: &TextCoordinates,
    chunk_start: usize,
) -> (f64, f64) {
    let (local_start, local_end) = geom.chars[i];
    if !text_length_active(geom, coords, chunk_start) {
        return (chunk_origin_x + local_start, chunk_origin_x + local_end);
    }
    if coords.length_adjust_glyphs {
        scaled_char(geom, local_start, local_end, chunk_origin_x, extent)
    } else {
        spaced_char(geom, i, local_start, local_end, chunk_origin_x, extent)
    }
}

fn text_length_active(geom: &ChunkGeometry, coords: &TextCoordinates, chunk_start: usize) -> bool {
    coords.length.is_some() && chunk_start == 0 && geom.natural > 0.0
}

fn scaled_char(
    geom: &ChunkGeometry,
    local_start: f64,
    local_end: f64,
    chunk_origin_x: f64,
    extent: f64,
) -> (f64, f64) {
    let scale = extent / geom.natural;
    (
        chunk_origin_x + local_start * scale,
        chunk_origin_x + local_end * scale,
    )
}

fn spaced_char(
    geom: &ChunkGeometry,
    i: usize,
    local_start: f64,
    local_end: f64,
    chunk_origin_x: f64,
    extent: f64,
) -> (f64, f64) {
    if geom.chars.len() <= 1 {
        return (chunk_origin_x + local_start, chunk_origin_x + local_end);
    }
    let gaps = (geom.chars.len() - 1) as f64;
    let delta = (extent - geom.natural) / gaps;
    let offset = (i as f64) * delta;
    (
        chunk_origin_x + local_start + offset,
        chunk_origin_x + local_end + offset,
    )
}

fn union_rect(current: Option<[f64; 4]>, added: [f64; 4]) -> [f64; 4] {
    match current {
        None => added,
        Some(existing) => [
            existing[0].min(added[0]),
            existing[1].max(added[1]),
            existing[2].min(added[2]),
            existing[3].max(added[3]),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_list_parses_whitespace_and_commas() {
        assert_eq!(parse_number_list("20"), Some(vec![20.0]));
        assert_eq!(parse_number_list("20 50 80"), Some(vec![20.0, 50.0, 80.0]));
        assert_eq!(parse_number_list("1,2  3"), Some(vec![1.0, 2.0, 3.0]));
        assert!(parse_number_list("").unwrap_or_default().is_empty());
        assert!(parse_number_list("abc").is_none());
        assert!(parse_number_list("1 NaN").is_none());
    }

    #[test]
    fn text_anchor_parses_from_style() {
        assert_eq!(
            parse_anchor(&ComputedStyle::default()),
            Some(TextAnchor::Start)
        );
        let middle = ComputedStyle::from_pairs([("text-anchor", "middle")]);
        assert_eq!(parse_anchor(&middle), Some(TextAnchor::Middle));
        let end = ComputedStyle::from_pairs([("text-anchor", "end")]);
        assert_eq!(parse_anchor(&end), Some(TextAnchor::End));
        let bad = ComputedStyle::from_pairs([("text-anchor", "whatever")]);
        assert_eq!(parse_anchor(&bad), None);
    }

    #[test]
    fn anchor_shift_defaults_to_natural_extent() {
        let coords = TextCoordinates {
            x: vec![0.0],
            y: vec![0.0],
            length: None,
            length_adjust_glyphs: false,
        };
        let (shift, extent) = anchor_shift(TextAnchor::Start, 50.0, &coords, 0);
        assert!(shift.abs() < 1e-9);
        assert!((extent - 50.0).abs() < 1e-9);
        let (shift, _) = anchor_shift(TextAnchor::Middle, 50.0, &coords, 0);
        assert!((shift + 25.0).abs() < 1e-9);
        let (shift, _) = anchor_shift(TextAnchor::End, 50.0, &coords, 0);
        assert!((shift + 50.0).abs() < 1e-9);
    }

    #[test]
    fn anchor_shift_uses_text_length_at_first_chunk() {
        let coords = TextCoordinates {
            x: vec![0.0],
            y: vec![0.0],
            length: Some(80.0),
            length_adjust_glyphs: false,
        };
        let (shift, extent) = anchor_shift(TextAnchor::Middle, 60.0, &coords, 0);
        assert!((extent - 80.0).abs() < 1e-9);
        assert!((shift + 40.0).abs() < 1e-9);
        // A later chunk ignores textLength.
        let (shift, extent) = anchor_shift(TextAnchor::Middle, 60.0, &coords, 5);
        assert!((extent - 60.0).abs() < 1e-9);
        assert!((shift + 30.0).abs() < 1e-9);
    }

    #[test]
    fn union_rect_stretches_each_side() {
        let a = union_rect(None, [10.0, 20.0, 30.0, 40.0]);
        assert_eq!(a, [10.0, 20.0, 30.0, 40.0]);
        let b = union_rect(Some(a), [5.0, 25.0, 25.0, 45.0]);
        assert_eq!(b, [5.0, 25.0, 25.0, 45.0]);
    }
}
