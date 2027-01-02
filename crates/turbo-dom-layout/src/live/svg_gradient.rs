//! Conservative live SVG gradient data for `<linearGradient>` / `<radialGradient>`.
//! The accessor returns authored data plus Chrome 158's defaults, so an embedder's
//! paint resolver can reconstruct the gradient without re-reading the DOM.
use super::{source_id, LiveCapture, LiveStyle};
use crate::layout::value::{parse_color, Rgba};
use crate::layout_snapshot::SourceId;
use crate::{StyledElement, StyledNode};
use std::collections::BTreeMap;

/// Hard cap on `<stop>` children admitted per gradient.
const MAX_STOPS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvgGradientKind {
    Linear,
    Radial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SvgGradientUnits {
    UserSpaceOnUse,
    #[default]
    ObjectBoundingBox,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SvgGradientSpread {
    #[default]
    Pad,
    Reflect,
    Repeat,
}

/// A gradient endpoint coordinate: value plus its unit (Number or Percentage).
/// Chrome's SVG DOM exposes the authored numeric value (10% → 10) and a unit tag;
/// this mirrors that, so an embedder's paint can resolve against the referencing
/// element's bounding box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvgGradientLength {
    pub value: f32,
    pub unit: SvgGradientLengthUnit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvgGradientLengthUnit {
    /// An SVG user unit (`unitType = 1`), the gradient coordinate in user space.
    Number,
    /// A percentage (`unitType = 2`); the authored percent value (e.g. 10 for `10%`).
    Percentage,
}

/// Either kind's geometry endpoints. SVG 1.1 defaults match Chrome's DOM:
/// linear `(0%, 0%)` -> `(100%, 0%)`; radial `cx=cy=50%`, `r=50%`, `fx=fy=50%`, `fr=0%`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SvgGradientEndpoints {
    Linear {
        x1: SvgGradientLength,
        y1: SvgGradientLength,
        x2: SvgGradientLength,
        y2: SvgGradientLength,
    },
    Radial {
        cx: SvgGradientLength,
        cy: SvgGradientLength,
        r: SvgGradientLength,
        fx: SvgGradientLength,
        fy: SvgGradientLength,
        fr: SvgGradientLength,
    },
}

/// A single `<stop>` entry: the authored offset (unclamped, f32-rounded), the
/// resolved paint color (without `stop-opacity`), and the stop-opacity itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvgGradientStop {
    pub offset: f32,
    pub color: Rgba,
    pub stop_opacity: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SvgGradient {
    pub kind: SvgGradientKind,
    pub units: SvgGradientUnits,
    pub spread: SvgGradientSpread,
    /// Parsed `gradientTransform` matrix, `None` when absent/empty/invalid.
    pub transform: Option<[f64; 6]>,
    pub endpoints: SvgGradientEndpoints,
    pub stops: Vec<SvgGradientStop>,
}

/// Walk the live styled tree for every SVG gradient element, keyed by its
/// [`SourceId`]. Gradients not in the SVG namespace, or whose stops exceed
/// [`MAX_STOPS`], are omitted.
pub(super) fn collect(
    style: &LiveStyle,
    capture: &LiveCapture,
    styled: &[StyledNode],
) -> BTreeMap<SourceId, SvgGradient> {
    let mut out = BTreeMap::new();
    let mut pending: Vec<&StyledNode> = styled.iter().rev().collect();
    while let Some(node) = pending.pop() {
        let StyledNode::Element(element) = node else {
            continue;
        };
        if let Some(handle) = element.source {
            let ns = style.tree.tree.namespace_uri(handle);
            let local = style.tree.tree.local_name(handle).unwrap_or("");
            if ns == Some("http://www.w3.org/2000/svg") {
                if let Some(kind) = gradient_kind(local) {
                    if let Some(gradient) = build(kind, element) {
                        out.insert(source_id(capture.document, handle), gradient);
                    }
                }
            }
        }
        pending.extend(element.children.iter().rev());
    }
    out
}

fn gradient_kind(local: &str) -> Option<SvgGradientKind> {
    match local {
        "linearGradient" => Some(SvgGradientKind::Linear),
        "radialGradient" => Some(SvgGradientKind::Radial),
        _ => None,
    }
}

fn build(kind: SvgGradientKind, element: &StyledElement) -> Option<SvgGradient> {
    let stops = collect_stops(element)?;
    let units = parse_units(attr(element, "gradientUnits"));
    let spread = parse_spread(attr(element, "spreadMethod"));
    let transform = attr(element, "gradientTransform").and_then(parse_transform_list);
    let endpoints = match kind {
        SvgGradientKind::Linear => linear_endpoints(element),
        SvgGradientKind::Radial => radial_endpoints(element),
    };
    Some(SvgGradient {
        kind,
        units,
        spread,
        transform,
        endpoints,
        stops,
    })
}

fn attr<'a>(element: &'a StyledElement, name: &str) -> Option<&'a str> {
    element
        .attrs
        .iter()
        .find(|a| a.name == name)
        .map(|a| a.value.as_str())
}

fn parse_units(raw: Option<&str>) -> SvgGradientUnits {
    match raw.map(str::trim) {
        Some("userSpaceOnUse") => SvgGradientUnits::UserSpaceOnUse,
        _ => SvgGradientUnits::ObjectBoundingBox,
    }
}

fn parse_spread(raw: Option<&str>) -> SvgGradientSpread {
    match raw.map(str::trim) {
        Some("reflect") => SvgGradientSpread::Reflect,
        Some("repeat") => SvgGradientSpread::Repeat,
        _ => SvgGradientSpread::Pad,
    }
}

fn linear_endpoints(element: &StyledElement) -> SvgGradientEndpoints {
    let hundred_percent = SvgGradientLength {
        value: 100.0,
        unit: SvgGradientLengthUnit::Percentage,
    };
    let zero_percent = SvgGradientLength {
        value: 0.0,
        unit: SvgGradientLengthUnit::Percentage,
    };
    SvgGradientEndpoints::Linear {
        x1: endpoint(element, "x1", zero_percent),
        y1: endpoint(element, "y1", zero_percent),
        x2: endpoint(element, "x2", hundred_percent),
        y2: endpoint(element, "y2", zero_percent),
    }
}

fn radial_endpoints(element: &StyledElement) -> SvgGradientEndpoints {
    let fifty_percent = SvgGradientLength {
        value: 50.0,
        unit: SvgGradientLengthUnit::Percentage,
    };
    let zero_percent = SvgGradientLength {
        value: 0.0,
        unit: SvgGradientLengthUnit::Percentage,
    };
    SvgGradientEndpoints::Radial {
        cx: endpoint(element, "cx", fifty_percent),
        cy: endpoint(element, "cy", fifty_percent),
        r: endpoint(element, "r", fifty_percent),
        fx: endpoint(element, "fx", fifty_percent),
        fy: endpoint(element, "fy", fifty_percent),
        fr: endpoint(element, "fr", zero_percent),
    }
}

fn endpoint(element: &StyledElement, name: &str, default: SvgGradientLength) -> SvgGradientLength {
    attr(element, name)
        .and_then(parse_length)
        .unwrap_or(default)
}

fn parse_length(raw: &str) -> Option<SvgGradientLength> {
    let trimmed = raw.trim();
    if let Some(num) = trimmed.strip_suffix('%') {
        let value: f32 = num.trim().parse().ok()?;
        return Some(SvgGradientLength {
            value,
            unit: SvgGradientLengthUnit::Percentage,
        });
    }
    let value: f32 = trimmed.parse().ok()?;
    Some(SvgGradientLength {
        value,
        unit: SvgGradientLengthUnit::Number,
    })
}

fn collect_stops(element: &StyledElement) -> Option<Vec<SvgGradientStop>> {
    let mut stops = Vec::new();
    for child in &element.children {
        let StyledNode::Element(stop) = child else {
            continue;
        };
        if stop_local_name(stop) != Some("stop") {
            continue;
        }
        if stops.len() >= MAX_STOPS {
            return None;
        }
        stops.push(resolve_stop(stop));
    }
    Some(stops)
}

fn stop_local_name(element: &StyledElement) -> Option<&str> {
    // Presentation hints use the element's local name through its tag; use the raw
    // attribute path and let the caller confirm the SVG namespace via its ancestor.
    match &element.tag {
        crate::Tag::Html(name) => Some(name.as_str()),
        crate::Tag::Marker(_) => None,
    }
}

fn resolve_stop(stop: &StyledElement) -> SvgGradientStop {
    SvgGradientStop {
        offset: parse_stop_offset(&stop.attrs),
        color: resolve_stop_color(stop),
        stop_opacity: resolve_stop_opacity(stop),
    }
}

fn parse_stop_offset(attrs: &[crate::tag::Attr]) -> f32 {
    attrs
        .iter()
        .find(|a| a.name == "offset")
        .and_then(|a| {
            let raw = a.value.trim();
            if let Some(pct) = raw.strip_suffix('%') {
                pct.trim().parse::<f32>().ok().map(|v| v / 100.0)
            } else {
                raw.parse::<f32>().ok()
            }
        })
        .unwrap_or(0.0)
}

fn resolve_stop_color(stop: &StyledElement) -> Rgba {
    let raw = inline_style_value(stop, "stop-color")
        .or_else(|| attr(stop, "stop-color"))
        .unwrap_or("black");
    if raw.trim().eq_ignore_ascii_case("currentcolor") {
        return stop
            .style
            .get("color")
            .and_then(parse_color)
            .unwrap_or(Rgba::BLACK);
    }
    parse_color(raw).unwrap_or(Rgba::BLACK)
}

fn resolve_stop_opacity(stop: &StyledElement) -> f32 {
    inline_style_value(stop, "stop-opacity")
        .or_else(|| attr(stop, "stop-opacity"))
        .and_then(|v| v.trim().parse::<f32>().ok())
        .map_or(1.0, |v| v.clamp(0.0, 1.0))
}

/// Pick a single property out of the raw `style` attribute: inline-style wins over
/// a matching presentation attribute, matching Chrome 158's cascade for an `<stop>`
/// in the live path (SVG presentation attributes are not re-applied here).
fn inline_style_value<'a>(element: &'a StyledElement, property: &str) -> Option<&'a str> {
    let style = attr(element, "style")?;
    style
        .split(';')
        .filter_map(|part| part.split_once(':'))
        .find(|(name, _)| name.trim().eq_ignore_ascii_case(property))
        .map(|(_, value)| value.trim())
}

/// Parse an SVG transform list (spaces OR commas as separators, angles in degrees)
/// into a 2D affine matrix. `None` when no function parses.
fn parse_transform_list(raw: &str) -> Option<[f64; 6]> {
    let mut acc: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut any = false;
    for (name, args) in scan_functions(raw) {
        let next = eval_function(&name, &args)?;
        acc = multiply(acc, next);
        any = true;
    }
    any.then_some(acc)
}

fn skip_sep(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
        i += 1;
    }
    i
}

fn scan_to(bytes: &[u8], mut i: usize, stop: u8) -> usize {
    while i < bytes.len() && bytes[i] != stop {
        i += 1;
    }
    i
}

fn parse_args(raw: &str) -> Vec<f64> {
    raw.split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f64>().ok())
        .collect()
}

fn scan_functions(raw: &str) -> Vec<(String, Vec<f64>)> {
    let bytes = raw.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        i = skip_sep(bytes, i);
        let name_end = scan_to(bytes, i, b'(');
        if name_end >= bytes.len() {
            break;
        }
        let name = raw[i..name_end].trim().to_ascii_lowercase();
        let args_start = name_end + 1;
        let args_end = scan_to(bytes, args_start, b')');
        if !name.is_empty() {
            out.push((
                name,
                parse_args(&raw[args_start..args_end.min(bytes.len())]),
            ));
        }
        i = args_end.saturating_add(1);
    }
    out
}

fn eval_function(name: &str, args: &[f64]) -> Option<[f64; 6]> {
    match name {
        "matrix" if args.len() == 6 => Some([args[0], args[1], args[2], args[3], args[4], args[5]]),
        "translate" => {
            let tx = *args.first()?;
            let ty = args.get(1).copied().unwrap_or(0.0);
            Some([1.0, 0.0, 0.0, 1.0, tx, ty])
        }
        "scale" => {
            let sx = *args.first()?;
            let sy = args.get(1).copied().unwrap_or(sx);
            Some([sx, 0.0, 0.0, sy, 0.0, 0.0])
        }
        "rotate" => rotate_matrix(args),
        "skewx" => {
            let a = args.first()?.to_radians().tan();
            Some([1.0, 0.0, a, 1.0, 0.0, 0.0])
        }
        "skewy" => {
            let a = args.first()?.to_radians().tan();
            Some([1.0, a, 0.0, 1.0, 0.0, 0.0])
        }
        _ => None,
    }
}

fn rotate_matrix(args: &[f64]) -> Option<[f64; 6]> {
    let (sn, c) = args.first()?.to_radians().sin_cos();
    if let (Some(&cx), Some(&cy)) = (args.get(1), args.get(2)) {
        let m = [c, sn, -sn, c, 0.0, 0.0];
        let pre = [1.0, 0.0, 0.0, 1.0, cx, cy];
        let post = [1.0, 0.0, 0.0, 1.0, -cx, -cy];
        return Some(multiply(multiply(pre, m), post));
    }
    Some([c, sn, -sn, c, 0.0, 0.0])
}

fn multiply(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_units_defaults_to_object_bounding_box() {
        assert_eq!(parse_units(None), SvgGradientUnits::ObjectBoundingBox);
        assert_eq!(parse_units(Some("")), SvgGradientUnits::ObjectBoundingBox);
        assert_eq!(
            parse_units(Some("bogus")),
            SvgGradientUnits::ObjectBoundingBox
        );
        assert_eq!(
            parse_units(Some("userSpaceOnUse")),
            SvgGradientUnits::UserSpaceOnUse
        );
    }

    #[test]
    fn parse_spread_defaults_to_pad() {
        assert_eq!(parse_spread(None), SvgGradientSpread::Pad);
        assert_eq!(parse_spread(Some("reflect")), SvgGradientSpread::Reflect);
        assert_eq!(parse_spread(Some("repeat")), SvgGradientSpread::Repeat);
        assert_eq!(parse_spread(Some("pad")), SvgGradientSpread::Pad);
    }

    #[test]
    fn parse_length_handles_number_and_percent() {
        assert_eq!(
            parse_length("10%"),
            Some(SvgGradientLength {
                value: 10.0,
                unit: SvgGradientLengthUnit::Percentage
            })
        );
        assert_eq!(
            parse_length("0.5"),
            Some(SvgGradientLength {
                value: 0.5,
                unit: SvgGradientLengthUnit::Number
            })
        );
        assert_eq!(parse_length("bogus"), None);
    }

    #[test]
    fn transform_list_parses_matrix_and_composes() {
        let translate = parse_transform_list("translate(10 20)").unwrap();
        assert_eq!(translate, [1.0, 0.0, 0.0, 1.0, 10.0, 20.0]);
        let matrix = parse_transform_list("matrix(1 0 0 1 10 10)").unwrap();
        assert_eq!(matrix, [1.0, 0.0, 0.0, 1.0, 10.0, 10.0]);
        let composed = parse_transform_list("rotate(45) scale(2 0.5)").unwrap();
        let expected_a = 45f64.to_radians().cos() * 2.0;
        assert!((composed[0] - expected_a).abs() < 1e-12);
    }

    #[test]
    fn transform_list_empty_or_unknown_returns_none() {
        assert_eq!(parse_transform_list(""), None);
        assert_eq!(parse_transform_list("unknown(1 2)"), None);
    }

    #[test]
    fn stop_offset_clamps_nothing_percent_is_hundredth() {
        let pct = vec![crate::tag::Attr {
            name: "offset".into(),
            value: "50%".into(),
        }];
        assert_eq!(parse_stop_offset(&pct), 0.5);
        let num = vec![crate::tag::Attr {
            name: "offset".into(),
            value: "-0.2".into(),
        }];
        assert!((parse_stop_offset(&num) + 0.2).abs() < 1e-6);
    }
}
