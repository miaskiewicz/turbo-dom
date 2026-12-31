//! Bounded `<textPath>` admission (turbo-dom#667 batch 6).
//!
//! This slice admits a `<text>` whose only drawn content is a single
//! `<textPath>` referencing an in-document `<path>` whose `d` attribute is a
//! straight single-segment polyline (one `M` followed by one `L`, optionally
//! closed with `Z`). The admitted `<textPath>` attributes are limited to
//! `href` / `xlink:href`, an optional `startOffset` (number or percent of the
//! path length), `method="align"` (the default) and `spacing="auto"` (the
//! default); any `textLength`, `lengthAdjust`, or child other than the
//! textPath's own text content stays rejected. Chrome places each glyph with
//! its advance midpoint on the path rotated by the tangent, and for a single
//! straight segment that tangent is constant, so the whole run is the
//! horizontal simple-text geometry at origin (0, 0) carried by a `[cos θ,
//! sin θ, -sin θ, cos θ, P0.x + offset * cos θ, P0.y + offset * sin θ]`
//! transform. Multi-segment lines, cubic / arc segments and multiple
//! subpaths require arc-length re-parametrization and stay deferred.
//!
//! The admitted geometry is stored in [`SvgTextSimpleGeometry::transform`]:
//! characters remain in the pre-transform horizontal frame, and consumers
//! that want SVG-space positions apply the transform.

use super::source_id;
use crate::layout_snapshot::SourceId;
use crate::style::StyledText;
use crate::svg_text_sources::{SvgTextSimpleGeometry, SvgTextSource, SvgTextSourceMap};
use crate::{FontFace, StyledElement, StyledNode};
use std::collections::HashMap;
use turbo_dom::Tree;

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// Parsed form of an admitted `d="M a b L c d [Z]"` path.
#[derive(Debug, Clone, Copy)]
pub(super) struct StraightPath {
    pub start: (f64, f64),
    pub tangent: (f64, f64),
    pub length: f64,
}

/// Parse a path `d` attribute strictly as `M a b L c d` with an optional
/// trailing `Z` close. Returns `None` for any other shape (multiple `M`,
/// relative commands, additional `L` segments, cubic / arc / quadratic /
/// smooth commands, or malformed input). The parser rejects a zero-length
/// segment so the tangent is always well defined.
fn advance_path_command(
    first: char,
    command: Option<char>,
    numbers_len: usize,
) -> Option<(char, bool)> {
    match first {
        'M' if command.is_none() => Some(('M', false)),
        'L' if command == Some('M') && numbers_len == 2 => Some(('L', false)),
        'Z' | 'z' if command == Some('L') && numbers_len == 4 => Some(('Z', true)),
        _ => None,
    }
}

fn parse_path_token(
    token: &str,
    command: &mut Option<char>,
    numbers: &mut Vec<f64>,
    closed: &mut bool,
) -> Option<()> {
    if *closed {
        return None;
    }
    let first = token.chars().next()?;
    if first.is_ascii_alphabetic() {
        if token.len() != 1 {
            return None;
        }
        let (next_command, newly_closed) = advance_path_command(first, *command, numbers.len())?;
        *command = Some(next_command);
        *closed = newly_closed;
        return Some(());
    }
    let value: f64 = token.parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    numbers.push(value);
    (numbers.len() <= 4).then_some(())
}

pub(super) fn parse_path_d_straight(raw: &str) -> Option<StraightPath> {
    let mut command: Option<char> = None;
    let mut numbers: Vec<f64> = Vec::new();
    let mut closed = false;
    for token in raw.split(|c: char| c.is_ascii_whitespace() || c == ',') {
        if token.is_empty() {
            continue;
        }
        parse_path_token(token, &mut command, &mut numbers, &mut closed)?;
    }
    if numbers.len() != 4 || !matches!(command, Some('L' | 'Z')) {
        return None;
    }
    let dx = numbers[2] - numbers[0];
    let dy = numbers[3] - numbers[1];
    let length = dx.hypot(dy);
    if !length.is_finite() || length <= 0.0 {
        return None;
    }
    Some(StraightPath {
        start: (numbers[0], numbers[1]),
        tangent: (dx / length, dy / length),
        length,
    })
}

/// Parsed form of a `startOffset` value: either a user-space number or a
/// percent of the referenced path's total length. Chrome rejects any other
/// unit, multiple numbers, or a sign-prefixed percent, so we do too.
enum StartOffset {
    Number(f64),
    Percent(f64),
}

fn parse_start_offset(raw: &str) -> Option<StartOffset> {
    let trimmed = raw.trim();
    if let Some(body) = trimmed.strip_suffix('%') {
        let value: f64 = body.trim().parse().ok()?;
        return value.is_finite().then_some(StartOffset::Percent(value));
    }
    let value: f64 = trimmed.parse().ok()?;
    value.is_finite().then_some(StartOffset::Number(value))
}

/// Resolve a `href` / `xlink:href` value to the path element it references.
/// Only same-document fragment references are admitted this slice.
fn resolve_href(tree: &Tree, raw: &str) -> Option<turbo_dom::Handle> {
    let id = raw.strip_prefix('#')?;
    if id.is_empty() || id.contains('/') || id.contains(':') {
        return None;
    }
    let handle = tree.get_element_by_id(id)?;
    (tree.namespace_uri(handle) == Some(SVG_NAMESPACE) && tree.local_name(handle) == Some("path"))
        .then_some(handle)
}

/// Pick the `href` or `xlink:href` attribute value from a `<textPath>`.
/// Returns `None` if neither is set, or if both are set to different values.
fn textpath_href(textpath: &StyledElement) -> Option<String> {
    let mut found: Option<&str> = None;
    for attr in &textpath.attrs {
        if attr.name == "href" || attr.name.ends_with(":href") || attr.name == "xlink:href" {
            if let Some(existing) = found {
                if existing != attr.value {
                    return None;
                }
            } else {
                found = Some(&attr.value);
            }
        }
    }
    found.map(str::to_owned)
}

/// Admitted `<textPath>` attribute shape: `method` and `spacing` carry their
/// default value or are absent; every other attribute besides `href` /
/// `xlink:href` / `startOffset` / id / class / style is rejected.
fn textpath_attrs_admit(textpath: &StyledElement) -> bool {
    textpath.attrs.iter().all(|attr| match attr.name.as_str() {
        "href" | "xlink:href" | "startOffset" | "id" | "class" | "style" => true,
        "method" => attr.value.trim() == "align",
        "spacing" => attr.value.trim() == "auto",
        name => name.ends_with(":href"),
    })
}

/// Find the `startOffset` attribute on an admitted `<textPath>`.
fn textpath_start_offset(textpath: &StyledElement) -> Option<StartOffset> {
    textpath
        .attrs
        .iter()
        .find(|a| a.name == "startOffset")
        .map_or(Some(StartOffset::Number(0.0)), |a| {
            parse_start_offset(&a.value)
        })
}

/// A `<text>` admits a `<textPath>` child when it holds exactly one child, an
/// SVG `<textPath>` element, whose own children are Text nodes only.
pub(super) fn text_has_only_textpath_child<'a>(
    text: &'a StyledElement,
    tree: &Tree,
) -> Option<&'a StyledElement> {
    let mut found: Option<&StyledElement> = None;
    for child in &text.children {
        match child {
            StyledNode::Element(element) => {
                if found.is_some() {
                    return None;
                }
                let handle = element.source?;
                if tree.namespace_uri(handle) != Some(SVG_NAMESPACE)
                    || tree.local_name(handle) != Some("textPath")
                {
                    return None;
                }
                for inner in &element.children {
                    if !matches!(inner, StyledNode::Text(_)) {
                        return None;
                    }
                }
                found = Some(element);
            }
            StyledNode::Text(_) => return None,
        }
    }
    found
}

/// Collect the concatenated UTF-16 source slices of a `<textPath>`'s text
/// children. Each child must have an original-text entry; otherwise the run
/// is rejected (synthetic text content cannot certify SVG geometry).
fn collect_textpath_sources<'a>(
    textpath: &'a StyledElement,
    document: u32,
    original_text: &'a HashMap<SourceId, Vec<u16>>,
) -> Option<Vec<SvgTextSource<'a>>> {
    let mut sources = Vec::with_capacity(textpath.children.len());
    for child in &textpath.children {
        let StyledNode::Text(text) = child else {
            return None;
        };
        let source = text_source(text, document, original_text)?;
        sources.push(source);
    }
    (!sources.is_empty()).then_some(sources)
}

fn text_source<'a>(
    text: &StyledText,
    document: u32,
    original_text: &'a HashMap<SourceId, Vec<u16>>,
) -> Option<SvgTextSource<'a>> {
    let handle = text.source?;
    let id = source_id(document, handle);
    let units = original_text.get(&id)?;
    Some(SvgTextSource { id, units })
}

/// Build the geometry for an admitted `<text>`-with-`<textPath>` run.
///
/// Characters are laid out as horizontal simple text at local origin `(0,
/// 0)`, then the whole run is positioned on the path by [`path_transform`].
/// Returns `None` when the path, `startOffset`, textPath attributes or the
/// horizontal simple geometry declines the input.
#[allow(clippy::too_many_arguments)]
fn text_element_attrs_admit(text: &StyledElement) -> bool {
    // Chrome ignores the parent `<text>`'s `x` / `y` when the only child is
    // a `<textPath>`; still, we reject text with any attribute other than
    // the admitted set so unknown presentation attributes do not slip
    // through unchecked.
    const ADMITTED: &[&str] = &["id", "class", "style", "fill", "stroke", "x", "y"];
    text.attrs
        .iter()
        .all(|attr| ADMITTED.contains(&attr.name.as_str()))
}

fn resolve_start_offset(textpath: &StyledElement, length: f64) -> Option<f64> {
    Some(match textpath_start_offset(textpath)? {
        StartOffset::Number(value) => value,
        StartOffset::Percent(percent) => percent / 100.0 * length,
    })
}

fn resolve_textpath_path(tree: &Tree, textpath: &StyledElement) -> Option<StraightPath> {
    let href = textpath_href(textpath)?;
    let path_handle = resolve_href(tree, &href)?;
    let path_d = path_attr(tree, path_handle, "d")?;
    parse_path_d_straight(&path_d)
}

fn textpath_geometry_for_sources(
    textpath: &StyledElement,
    face: &FontFace,
    size: f32,
    document: u32,
    original_text: &HashMap<SourceId, Vec<u16>>,
) -> Option<(SvgTextSimpleGeometry, Vec<f64>)> {
    let sources = collect_textpath_sources(textpath, document, original_text)?;
    let map = SvgTextSourceMap::new(&sources).ok()?;
    map.simple_geometry_and_hit_ends(face, size, 0.0, 0.0)
        .ok()?
}

pub(super) fn textpath_run(
    tree: &Tree,
    text: &StyledElement,
    textpath: &StyledElement,
    face: &FontFace,
    size: f32,
    document: u32,
    original_text: &HashMap<SourceId, Vec<u16>>,
) -> Option<(SvgTextSimpleGeometry, Vec<f64>)> {
    if !text_element_attrs_admit(text) || !textpath_attrs_admit(textpath) {
        return None;
    }
    let straight = resolve_textpath_path(tree, textpath)?;
    let start_offset = resolve_start_offset(textpath, straight.length)?;
    let (mut geometry, hit_ends) =
        textpath_geometry_for_sources(textpath, face, size, document, original_text)?;
    geometry.transform = Some(path_transform(&straight, start_offset));
    Some((geometry, hit_ends))
}

/// Compose the straight-path tangent frame with the `startOffset` into a
/// 2D affine `[a b c d e f]` matrix. A local point `(x, y)` maps to
/// `(x·cos θ - y·sin θ + e, x·sin θ + y·cos θ + f)` where
/// `(e, f) = P0 + startOffset · (cos θ, sin θ)`.
fn path_transform(straight: &StraightPath, start_offset: f64) -> [f64; 6] {
    let (cos_t, sin_t) = straight.tangent;
    let (p0x, p0y) = straight.start;
    [
        cos_t,
        sin_t,
        -sin_t,
        cos_t,
        p0x + start_offset * cos_t,
        p0y + start_offset * sin_t,
    ]
}

/// Lookup an attribute value (any namespace) on an element by qualified name.
fn path_attr(tree: &Tree, handle: turbo_dom::Handle, name: &str) -> Option<String> {
    let mut found: Option<String> = None;
    tree.for_each_attr(handle, |n, v| {
        if found.is_none() && n == name {
            found = Some(v.to_owned());
        }
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_strict_m_l_z_shapes() {
        let path = parse_path_d_straight("M 10 50 L 400 50").unwrap();
        assert_eq!(path.start, (10.0, 50.0));
        assert_eq!(path.tangent, (1.0, 0.0));
        assert!((path.length - 390.0).abs() < 1e-9);

        let closed = parse_path_d_straight("M 10 50 L 400 50 Z").unwrap();
        assert_eq!(closed.start, (10.0, 50.0));
        assert!((closed.length - 390.0).abs() < 1e-9);

        let vertical = parse_path_d_straight("M 100 10 L 100 300").unwrap();
        assert_eq!(vertical.tangent, (0.0, 1.0));

        // Rejected shapes: cubic, arc, multi-M, relative, missing args,
        // trailing garbage, repeated L, extra tokens past Z.
        assert!(parse_path_d_straight("M 10 50 C 100 10 300 10 400 50").is_none());
        assert!(parse_path_d_straight("M 10 50 A 100 100 0 0 1 210 100").is_none());
        assert!(parse_path_d_straight("M 10 50 L 100 50 M 200 100 L 400 100").is_none());
        assert!(parse_path_d_straight("m 10 50 l 100 50").is_none());
        assert!(parse_path_d_straight("M 10 50 L").is_none());
        assert!(parse_path_d_straight("M 10 50 L 400 50 Q 1 2 3 4").is_none());
        assert!(parse_path_d_straight("M 10 50 L 100 50 L 200 50").is_none());
        assert!(parse_path_d_straight("M 10 50 L 400 50 Z Z").is_none());
        assert!(parse_path_d_straight("M 10 50 L 10 50").is_none());
        assert!(parse_path_d_straight("").is_none());
        assert!(parse_path_d_straight("M 10 50 L 400 nan").is_none());
    }

    #[test]
    fn start_offset_parses_number_and_percent_only() {
        assert!(matches!(
            parse_start_offset("30"),
            Some(StartOffset::Number(n)) if (n - 30.0).abs() < 1e-9,
        ));
        assert!(matches!(
            parse_start_offset("25%"),
            Some(StartOffset::Percent(p)) if (p - 25.0).abs() < 1e-9,
        ));
        assert!(parse_start_offset("30px").is_none());
        assert!(parse_start_offset("nan").is_none());
        assert!(parse_start_offset("").is_none());
    }

    #[test]
    fn transform_maps_local_origin_to_path_start() {
        let straight = parse_path_d_straight("M 10 50 L 400 50").unwrap();
        let m = path_transform(&straight, 0.0);
        assert_eq!(m, [1.0, 0.0, 0.0, 1.0, 10.0, 50.0]);
        let shifted = path_transform(&straight, 30.0);
        assert_eq!(shifted, [1.0, 0.0, 0.0, 1.0, 40.0, 50.0]);
        let vertical = parse_path_d_straight("M 100 10 L 100 300").unwrap();
        let v = path_transform(&vertical, 0.0);
        assert!((v[0]).abs() < 1e-9);
        assert!((v[1] - 1.0).abs() < 1e-9);
        assert_eq!(v[4], 100.0);
        assert_eq!(v[5], 10.0);
    }
}
