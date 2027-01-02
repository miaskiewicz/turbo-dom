//! Chrome 158 `SVGAnimatedLength` reflection for the geometry attributes in
//! [`SVG_LENGTH_ATTRS`] (turbo-dom#667 bounded slice).
//!
//! This slice is a pure read-from-StyledTree accessor: it parses the live
//! styled forest's SVG geometry attribute values with Chrome 158's grammar,
//! resolves the resulting [`SvgLength`] to pixels using the element's nearest
//! SVG viewport (from the outer `SnapshotInputs` or from a nested `<svg>`'s
//! own `width`/`height` attributes) and the element's computed `font-size`,
//! and persists the result on the [`LayoutSnapshot`] so
//! [`LayoutSnapshot::svg_animated_length`] can serve it without touching the
//! live DOM. No embedder callbacks, mutation hooks or layout feedback are
//! consulted; every input is already captured.
//!
//! Chrome's `SVGLength.unitType` enum values (values 0..=10) and the base
//! absolute-unit factor table come from the browser-env `svg_lengths.js`
//! shim (`[0, 1, 0, 0, 0, 1, 96/2.54, 96/25.4, 96, 96/72, 16]`); `baseVal.value`
//! is `fround(valueInSpecifiedUnits * factor)` saturated to the Blink
//! `LayoutUnit` range `[-33_554_428, 33_554_428]`. Relative units (`em`, `ex`,
//! `%`) are resolved against the styled font-size and the nearest
//! SVG viewport's axis basis; without a definite basis the entry is omitted.

use std::collections::BTreeMap;

use super::{source_id, LiveCapture, LiveStyle};
use crate::layout_snapshot::SourceId;
use crate::style::ComputedStyle;
use crate::{StyledElement, StyledNode};

/// The SVG namespace URI; matches the live namespace probe used by the rest
/// of the `live::svg_*` family.
const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// The Chrome 158 `SVGLength.SVG_LENGTHTYPE_*` enum (values 0..=10). Kept as
/// `pub const` so an admitted entry's `unit_type` compares equal across tests
/// and the fixture rows read as the same ordinal.
pub const SVG_LENGTHTYPE_UNKNOWN: u8 = 0;
pub const SVG_LENGTHTYPE_NUMBER: u8 = 1;
pub const SVG_LENGTHTYPE_PERCENTAGE: u8 = 2;
pub const SVG_LENGTHTYPE_EMS: u8 = 3;
pub const SVG_LENGTHTYPE_EXS: u8 = 4;
pub const SVG_LENGTHTYPE_PX: u8 = 5;
pub const SVG_LENGTHTYPE_CM: u8 = 6;
pub const SVG_LENGTHTYPE_MM: u8 = 7;
pub const SVG_LENGTHTYPE_IN: u8 = 8;
pub const SVG_LENGTHTYPE_PT: u8 = 9;
pub const SVG_LENGTHTYPE_PC: u8 = 10;

/// Blink's `LayoutUnit` saturation range in CSS pixels, matching the
/// `svg_lengths.js` `max(-33554428, min(33554428, _))` clamp.
const LAYOUT_UNIT_SATURATION: f32 = 33_554_428.0;

/// Geometry attributes reflected as `SVGAnimatedLength` on the SVG elements
/// this slice admits (`<svg>`, `<rect>`, `<circle>`, `<ellipse>`, `<line>`).
pub const SVG_LENGTH_ATTRS: &[&str] = &[
    "x", "y", "width", "height", "cx", "cy", "r", "rx", "ry", "x1", "y1", "x2", "y2",
];

/// The `baseVal` side of a Chrome 158 `SVGAnimatedLength` reflection: its
/// pixel `value`, the raw `valueInSpecifiedUnits` and the enum `unitType`
/// from [`SVG_LENGTHTYPE_UNKNOWN`]..=[`SVG_LENGTHTYPE_PC`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvgLength {
    pub value: f32,
    pub value_in_specified_units: f32,
    pub unit_type: u8,
}

/// A Chrome 158 `SVGAnimatedLength` reflection with a reflected `baseVal`;
/// `animVal` is omitted this slice (SMIL has no admission here yet).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvgAnimatedLength {
    pub base_val: SvgLength,
}

/// Classify the axis an SVG length attribute resolves against. Matches
/// Chrome's `svgViewportBasis` axis choice: `r`/`rx`/`ry`/`fr` on their own
/// axes, every `*y*` and `height` on y, everything else on x.
#[derive(Debug, Clone, Copy, PartialEq)]
enum LengthAxis {
    X,
    Y,
    R,
}

fn axis_of(attr: &str) -> LengthAxis {
    match attr {
        "y" | "cy" | "y1" | "y2" | "height" | "ry" => LengthAxis::Y,
        "r" => LengthAxis::R,
        _ => LengthAxis::X,
    }
}

/// Factors for the absolute unit types. `0.0` means the unit is
/// context-dependent (`%`, `em`, `ex`) and needs a separate basis. Matches
/// the `factors` array in `crates/turbo-dom-browser-env/src/svg_lengths.js`.
fn absolute_factor(unit_type: u8) -> Option<f32> {
    match unit_type {
        SVG_LENGTHTYPE_NUMBER | SVG_LENGTHTYPE_PX => Some(1.0),
        SVG_LENGTHTYPE_CM => Some(96.0 / 2.54),
        SVG_LENGTHTYPE_MM => Some(96.0 / 25.4),
        SVG_LENGTHTYPE_IN => Some(96.0),
        SVG_LENGTHTYPE_PT => Some(96.0 / 72.0),
        SVG_LENGTHTYPE_PC => Some(16.0),
        _ => None,
    }
}

/// Parse a Chrome 158 SVG length grammar token into `(unit_type, raw value)`.
/// Blink's grammar is `([+-]?(\d+(\.\d+)?|\.\d+)([eE][+-]?\d+)?)(unit?)` with
/// ASCII whitespace around, so the token-level work stays a tight scan.
fn parse_length(raw: &str) -> Option<(u8, f32)> {
    let trimmed = trim_ascii_svg_whitespace(raw);
    if trimmed.is_empty() {
        return None;
    }
    let (number_slice, unit_slice) = split_number_and_unit(trimmed)?;
    let value: f64 = number_slice.parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    #[allow(clippy::cast_possible_truncation)]
    let saturated = value.clamp(-3.402_823_466_385_288_6e38, 3.402_823_466_385_288_6e38) as f32;
    let unit_type = classify_unit(unit_slice)?;
    Some((unit_type, saturated))
}

/// Trim the exact ASCII whitespace Chrome's SVG length grammar accepts
/// (`\t\n\f\r ` only — no other Unicode whitespace).
fn trim_ascii_svg_whitespace(input: &str) -> &str {
    input.trim_matches(|c: char| matches!(c, '\t' | '\n' | '\x0c' | '\r' | ' '))
}

/// Split a trimmed SVG length into its numeric prefix and its optional unit
/// suffix. The numeric scan matches Blink's grammar exactly: an optional
/// sign, digits with at most one decimal point and an optional ASCII
/// exponent. Returns `None` if no digits are seen or trailing garbage
/// remains after the unit suffix.
fn split_number_and_unit(input: &str) -> Option<(&str, &str)> {
    let bytes = input.as_bytes();
    let mut cursor = 0;
    if matches!(bytes.first(), Some(b'+' | b'-')) {
        cursor += 1;
    }
    let digits_start = cursor;
    cursor += scan_digits(&bytes[cursor..]);
    let has_integer = cursor > digits_start;
    if matches!(bytes.get(cursor), Some(b'.')) {
        cursor += 1;
        let frac_start = cursor;
        cursor += scan_digits(&bytes[cursor..]);
        if !has_integer && cursor == frac_start {
            return None;
        }
    } else if !has_integer {
        return None;
    }
    cursor += scan_exponent(&bytes[cursor..]);
    let (number, rest) = input.split_at(cursor);
    Some((number, rest))
}

/// Count the leading ASCII digits in `bytes`. Used for the integer and
/// fraction scans; the SVG length grammar is strictly ASCII.
fn scan_digits(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|b| b.is_ascii_digit()).count()
}

/// Parse an optional `[eE][+-]?digits` exponent, returning its byte length.
/// A lone `e`/`E` without a valid exponent body is left intact so the suffix
/// scan can read it as a unit (`em`, `ex`): Blink's regex alternative also
/// falls back when the exponent alternative cannot match.
fn scan_exponent(bytes: &[u8]) -> usize {
    if !matches!(bytes.first(), Some(b'e' | b'E')) {
        return 0;
    }
    let mut cursor = 1;
    if matches!(bytes.get(cursor), Some(b'+' | b'-')) {
        cursor += 1;
    }
    let digits = scan_digits(&bytes[cursor..]);
    if digits == 0 {
        return 0;
    }
    cursor + digits
}

/// Classify a unit suffix. The empty suffix is `NUMBER`; the rest match
/// Chrome's enum. Anything else (`vh`, `rem`, a stray letter) fails
/// admission by returning `None`.
fn classify_unit(unit: &str) -> Option<u8> {
    match unit {
        "" => Some(SVG_LENGTHTYPE_NUMBER),
        "%" => Some(SVG_LENGTHTYPE_PERCENTAGE),
        "em" => Some(SVG_LENGTHTYPE_EMS),
        "ex" => Some(SVG_LENGTHTYPE_EXS),
        "px" => Some(SVG_LENGTHTYPE_PX),
        "cm" => Some(SVG_LENGTHTYPE_CM),
        "mm" => Some(SVG_LENGTHTYPE_MM),
        "in" => Some(SVG_LENGTHTYPE_IN),
        "pt" => Some(SVG_LENGTHTYPE_PT),
        "pc" => Some(SVG_LENGTHTYPE_PC),
        _ => None,
    }
}

/// Resolve a raw unit value to Chrome pixels. Absolute units use the shared
/// factor table; `%` scales the axis basis; `em`/`ex` scale the element's
/// computed `font-size` (with `ex` approximated as `0.5 * font-size`,
/// Blink's default when the font declares no `x-height`, admitted only in
/// bounded tests here). Returns `None` when a relative unit lacks its basis.
fn resolve_pixels(unit_type: u8, value: f32, basis: AxisBasis) -> Option<f32> {
    let factor = pixel_factor(unit_type, basis)?;
    Some(saturate_pixels(value * factor))
}

fn pixel_factor(unit_type: u8, basis: AxisBasis) -> Option<f32> {
    if let Some(factor) = absolute_factor(unit_type) {
        return Some(factor);
    }
    let font_size = basis.font_size?;
    match unit_type {
        SVG_LENGTHTYPE_PERCENTAGE => basis.axis_basis.map(|axis| axis / 100.0),
        SVG_LENGTHTYPE_EMS => Some(font_size),
        SVG_LENGTHTYPE_EXS => Some(font_size * 0.5),
        _ => None,
    }
}

fn saturate_pixels(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(-LAYOUT_UNIT_SATURATION, LAYOUT_UNIT_SATURATION)
}

/// Resolution context for one length attribute: the axis basis (in CSS px)
/// the `%` unit scales, and the element's computed `font-size` (for `em`
/// and `ex`). Both may be absent; absolute units never consult them.
#[derive(Debug, Clone, Copy)]
struct AxisBasis {
    axis_basis: Option<f32>,
    font_size: Option<f32>,
}

/// Per-element viewport state propagated down the styled forest. Every
/// element carries the current SVG viewport (width, height, font-size);
/// entering an `<svg>` optionally replaces the viewport, and every styled
/// element's own `font-size` becomes the font basis for its `em`/`ex` reads.
#[derive(Debug, Clone, Copy)]
struct ViewportScope {
    width: Option<f32>,
    height: Option<f32>,
    font_size: f32,
}

impl ViewportScope {
    fn basis_for(self, axis: LengthAxis) -> AxisBasis {
        let axis_basis = match axis {
            LengthAxis::X => self.width,
            LengthAxis::Y => self.height,
            LengthAxis::R => radius_basis(self.width, self.height),
        };
        AxisBasis {
            axis_basis,
            font_size: Some(self.font_size),
        }
    }
}

/// Chrome's `r` / `fr` basis: `sqrt((w^2 + h^2) / 2)`. Only available when
/// both axes have a definite pixel basis (nested `<svg>` with `width`
/// and `height` attributes, or the outer viewport).
fn radius_basis(width: Option<f32>, height: Option<f32>) -> Option<f32> {
    let w = width?;
    let h = height?;
    Some(((w * w + h * h) / 2.0).sqrt())
}

/// Resolve the computed `font-size` on a styled element, falling back to
/// the inherited size when the cascade did not resolve a usable value.
fn element_font_size(element: &StyledElement, inherited: f32) -> f32 {
    computed_font_size(&element.style).unwrap_or(inherited)
}

fn computed_font_size(style: &ComputedStyle) -> Option<f32> {
    let raw = style.get("font-size")?;
    crate::layout::value::parse_px(raw, DEFAULT_FONT_SIZE).filter(|px| px.is_finite() && *px > 0.0)
}

/// The initial font-size used when an outer CSS-level cascade has not
/// resolved one for the element being visited. Matches Blink's default
/// medium keyword of 16 CSS pixels used by the browser-env `svg_lengths.js`
/// shim's `factors` table (index 3 = 16).
const DEFAULT_FONT_SIZE: f32 = 16.0;

/// Parse an SVG attribute to an absolute CSS pixel value, if possible. Used
/// to resolve a nested `<svg>`'s `width`/`height` attributes against the
/// parent viewport scope before entering the child viewport.
fn attribute_to_pixels(raw: &str, scope: ViewportScope, axis: LengthAxis) -> Option<f32> {
    let (unit, value) = parse_length(raw)?;
    resolve_pixels(unit, value, scope.basis_for(axis))
}

fn find_attr<'a>(element: &'a StyledElement, name: &str) -> Option<&'a str> {
    element
        .attrs
        .iter()
        .find(|attr| attr.name == name)
        .map(|attr| attr.value.as_str())
}

/// Given a styled `<svg>` and the parent viewport scope, compute the viewport
/// this `<svg>` establishes (its own CSS-pixel width/height). Each axis falls
/// back to the parent scope when the attribute is absent or unresolvable, so
/// a nested `<svg>` without explicit dimensions inherits the outer viewport
/// basis (matching Chrome 158's behaviour of nesting SVG viewports lazily).
fn svg_child_viewport(
    element: &StyledElement,
    parent: ViewportScope,
) -> (Option<f32>, Option<f32>) {
    let width = find_attr(element, "width")
        .and_then(|raw| attribute_to_pixels(raw, parent, LengthAxis::X))
        .or(parent.width);
    let height = find_attr(element, "height")
        .and_then(|raw| attribute_to_pixels(raw, parent, LengthAxis::Y))
        .or(parent.height);
    (width, height)
}

/// Build the public accessor key: an `(id, static attr name)` tuple keyed by
/// one of [`SVG_LENGTH_ATTRS`], so a later getter compares against the same
/// borrowed `&'static str` the collector stored.
fn canonical_attr(name: &str) -> Option<&'static str> {
    SVG_LENGTH_ATTRS
        .iter()
        .copied()
        .find(|canonical| *canonical == name)
}

/// Live-tree classifier used from the `live::` snapshot path. Visits the
/// styled forest in its live SVG namespace order and admits every known
/// geometry attribute on every SVG element.
///
/// # Panics
///
/// Panics only on integer path vector surgery that cannot happen in
/// practice: the recursion always restores the path to its entry depth
/// after visiting a child.
pub(crate) fn collect(
    style: &LiveStyle,
    capture: &LiveCapture,
    styled: &[StyledNode],
) -> BTreeMap<(SourceId, &'static str), SvgAnimatedLength> {
    if style.tree.document != capture.document || style.tree.tree.version != capture.tree_version {
        return BTreeMap::new();
    }
    let mut out = BTreeMap::new();
    let scope = ViewportScope {
        width: None,
        height: None,
        font_size: DEFAULT_FONT_SIZE,
    };
    for node in styled {
        visit_live(node, scope, false, style, capture, &mut out);
    }
    out
}

fn visit_live(
    node: &StyledNode,
    scope: ViewportScope,
    inside_svg: bool,
    style: &LiveStyle,
    capture: &LiveCapture,
    out: &mut BTreeMap<(SourceId, &'static str), SvgAnimatedLength>,
) {
    let StyledNode::Element(element) = node else {
        return;
    };
    let Some(handle) = element.source else {
        return;
    };
    let svg_node = style.tree.tree.namespace_uri(handle) == Some(SVG_NAMESPACE);
    let local = style.tree.tree.local_name(handle).unwrap_or("");
    let font_size = element_font_size(element, scope.font_size);
    let (child_scope, within_svg) =
        descend_viewport(element, scope, svg_node, inside_svg, local, font_size);
    if svg_node && within_svg {
        admit_element(element, handle, capture.document, child_scope, out);
    }
    for child in &element.children {
        visit_live(child, child_scope, within_svg, style, capture, out);
    }
}

/// Update the viewport scope when entering an element, and report whether
/// descendants are inside an SVG subtree. `<svg>` inside a non-SVG parent
/// starts a new viewport; `<foreignObject>` stops SVG admission.
fn descend_viewport(
    element: &StyledElement,
    scope: ViewportScope,
    svg_node: bool,
    inside_svg: bool,
    local: &str,
    font_size: f32,
) -> (ViewportScope, bool) {
    let mut child = ViewportScope {
        width: scope.width,
        height: scope.height,
        font_size,
    };
    if svg_node && local == "svg" {
        let (w, h) = svg_child_viewport(element, scope);
        child.width = w;
        child.height = h;
    }
    let within_svg = if svg_node {
        local != "foreignObject"
    } else {
        inside_svg
    };
    (child, within_svg)
}

fn admit_element(
    element: &StyledElement,
    handle: turbo_dom::Handle,
    document: u32,
    scope: ViewportScope,
    out: &mut BTreeMap<(SourceId, &'static str), SvgAnimatedLength>,
) {
    let id = source_id(document, handle);
    for attr in &element.attrs {
        let Some(name) = canonical_attr(&attr.name) else {
            continue;
        };
        let Some(length) = animated_length_from_attr(&attr.value, scope, axis_of(name)) else {
            continue;
        };
        out.insert((id, name), length);
    }
}

fn animated_length_from_attr(
    raw: &str,
    scope: ViewportScope,
    axis: LengthAxis,
) -> Option<SvgAnimatedLength> {
    let (unit_type, value_in_specified_units) = parse_length(raw)?;
    let value = resolve_pixels(unit_type, value_in_specified_units, scope.basis_for(axis))?;
    Some(SvgAnimatedLength {
        base_val: SvgLength {
            value,
            value_in_specified_units,
            unit_type,
        },
    })
}

/// A pure static entry point for tests and fixture comparison: resolves one
/// attribute against an explicit viewport basis without a live `Tree`. The
/// live classifier shares the parsing and resolution helpers underneath.
///
/// `viewport` is `(width, height)` of the nearest SVG viewport in CSS px;
/// `font_size` is the element's computed `font-size` in CSS px; `attr` must
/// be one of [`SVG_LENGTH_ATTRS`].
#[must_use]
pub fn resolve_attribute(
    attr: &str,
    raw: &str,
    viewport: (f32, f32),
    font_size: f32,
) -> Option<SvgAnimatedLength> {
    canonical_attr(attr)?;
    let scope = ViewportScope {
        width: Some(viewport.0),
        height: Some(viewport.1),
        font_size,
    };
    animated_length_from_attr(raw, scope, axis_of(attr))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn basis(width: f32, height: f32, font_size: f32) -> AxisBasis {
        ViewportScope {
            width: Some(width),
            height: Some(height),
            font_size,
        }
        .basis_for(LengthAxis::X)
    }

    #[test]
    fn number_and_px_pass_the_raw_value_through() {
        let (unit, value) = parse_length("128").unwrap();
        assert_eq!(unit, SVG_LENGTHTYPE_NUMBER);
        assert!(
            (resolve_pixels(unit, value, basis(500.0, 400.0, 16.0)).unwrap() - 128.0).abs() < 1e-5
        );
        let (unit, value) = parse_length("128px").unwrap();
        assert_eq!(unit, SVG_LENGTHTYPE_PX);
        assert!(
            (resolve_pixels(unit, value, basis(500.0, 400.0, 16.0)).unwrap() - 128.0).abs() < 1e-5
        );
    }

    #[test]
    fn absolute_physical_units_match_blink_factors() {
        let cases = [
            ("72pt", SVG_LENGTHTYPE_PT, 96.0_f32),
            ("6pc", SVG_LENGTHTYPE_PC, 96.0),
            ("1in", SVG_LENGTHTYPE_IN, 96.0),
            ("25.4mm", SVG_LENGTHTYPE_MM, 96.0),
            ("2.54cm", SVG_LENGTHTYPE_CM, 96.0),
        ];
        for (raw, unit_expected, pixels_expected) in cases {
            let (unit, value) = parse_length(raw).unwrap();
            assert_eq!(unit, unit_expected, "{raw}");
            let pixels = resolve_pixels(unit, value, basis(500.0, 400.0, 16.0)).unwrap();
            assert!((pixels - pixels_expected).abs() < 1e-4, "{raw}: {pixels}");
        }
    }

    #[test]
    fn percent_resolves_against_the_axis_basis() {
        let scope = ViewportScope {
            width: Some(500.0),
            height: Some(400.0),
            font_size: 16.0,
        };
        assert!(
            (animated_length_from_attr("50%", scope, LengthAxis::X)
                .unwrap()
                .base_val
                .value
                - 250.0)
                .abs()
                < 1e-5
        );
        assert!(
            (animated_length_from_attr("50%", scope, LengthAxis::Y)
                .unwrap()
                .base_val
                .value
                - 200.0)
                .abs()
                < 1e-5
        );
    }

    #[test]
    fn em_uses_element_font_size_and_ex_is_half() {
        let scope = ViewportScope {
            width: Some(500.0),
            height: Some(400.0),
            font_size: 20.0,
        };
        let em = animated_length_from_attr("3em", scope, LengthAxis::X).unwrap();
        assert_eq!(em.base_val.unit_type, SVG_LENGTHTYPE_EMS);
        assert!((em.base_val.value - 60.0).abs() < 1e-5);
        let ex = animated_length_from_attr("2ex", scope, LengthAxis::X).unwrap();
        assert_eq!(ex.base_val.unit_type, SVG_LENGTHTYPE_EXS);
        assert!((ex.base_val.value - 20.0).abs() < 1e-5);
    }

    #[test]
    fn radius_basis_uses_normalised_diagonal() {
        let scope = ViewportScope {
            width: Some(300.0),
            height: Some(400.0),
            font_size: 16.0,
        };
        let r = animated_length_from_attr("50%", scope, LengthAxis::R).unwrap();
        let expected = ((300.0_f32 * 300.0 + 400.0 * 400.0) / 2.0).sqrt() * 0.5;
        assert!((r.base_val.value - expected).abs() < 1e-3);
    }

    #[test]
    fn unparseable_or_relative_without_basis_returns_none() {
        assert!(parse_length("nonsense").is_none());
        assert!(parse_length("").is_none());
        assert!(parse_length("+ 12 px").is_none());
        assert!(parse_length("12vh").is_none());
        assert!(parse_length("").is_none());
        let bare = ViewportScope {
            width: None,
            height: None,
            font_size: 16.0,
        };
        assert!(animated_length_from_attr("50%", bare, LengthAxis::X).is_none());
    }

    #[test]
    fn exponent_grammar_requires_digits_after_e() {
        assert!(parse_length("1e3").is_some());
        assert!(parse_length("1e+2").is_some());
        assert!(parse_length("1e").is_none());
        assert!(parse_length(".5").is_some());
    }

    #[test]
    fn whitespace_trimming_matches_blink_ascii_set() {
        assert!(parse_length(" \t12px\n").is_some());
        assert!(parse_length("\u{00a0}12px").is_none());
    }

    #[test]
    fn saturation_clamps_to_blink_layout_unit_range() {
        let (unit, value) = parse_length("1e30").unwrap();
        let pixels = resolve_pixels(unit, value, basis(500.0, 400.0, 16.0)).unwrap();
        assert!((pixels - LAYOUT_UNIT_SATURATION).abs() < 1e-3);
        let (unit, value) = parse_length("-1e30").unwrap();
        let pixels = resolve_pixels(unit, value, basis(500.0, 400.0, 16.0)).unwrap();
        assert!((pixels + LAYOUT_UNIT_SATURATION).abs() < 1e-3);
    }

    #[test]
    fn axis_mapping_covers_every_known_attribute() {
        for name in SVG_LENGTH_ATTRS {
            let axis = axis_of(name);
            let expected = match *name {
                "y" | "cy" | "y1" | "y2" | "height" | "ry" => LengthAxis::Y,
                "r" => LengthAxis::R,
                _ => LengthAxis::X,
            };
            assert_eq!(axis, expected, "{name}");
        }
    }

    #[test]
    fn resolve_attribute_entry_point_rejects_unknown_attrs() {
        assert!(resolve_attribute("fill", "100", (500.0, 400.0), 16.0).is_none());
        assert_eq!(
            resolve_attribute("width", "50%", (500.0, 400.0), 16.0)
                .unwrap()
                .base_val
                .value,
            250.0
        );
    }

    #[test]
    fn canonical_attr_normalises_to_the_shared_static_set() {
        assert_eq!(canonical_attr("width"), Some("width"));
        assert_eq!(canonical_attr("X1"), None);
        assert_eq!(canonical_attr(""), None);
    }
}
