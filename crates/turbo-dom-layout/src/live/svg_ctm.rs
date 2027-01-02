//! Chrome 158's `SVGGraphicsElement.getCTM()` composed from the live styled
//! forest.
//!
//! Walks the element's ancestor chain up to (and including) the nearest ancestor
//! `<svg>` viewport, multiplying in order:
//!
//! - each `<svg>` ancestor's own `viewBox` mapping (sized by the layout box when
//!   the element is the outermost `<svg>`, by its `width`/`height`/`x`/`y`
//!   attributes for a nested one),
//! - each ancestor's `transform` attribute (SVG transform grammar),
//! - each ancestor's CSS `transform` (the `v0.8.11`-plus-waves 2D family:
//!   `translate` / `scale` / `rotate` / `skew{,X,Y}` / `matrix`) about its
//!   `transform-origin`.
//!
//! The admission is per element and conservative. Anything unparsed, any
//! unverified 3D transform, a percentage in `translate`/`transform-origin` on an
//! element without a Chrome-matching reference box, or a nested `<svg>` whose
//! layout box we cannot certify, all decline the source. Elements inside a
//! `foreignObject` and `foreignObject` itself decline too — Chrome admits them,
//! but they land outside the scope of the batch and keep their declines ([turbo-dom#667]).
//!
//! [turbo-dom#667]: https://github.com/miaskiewicz/turbo-dom/issues/667

use std::collections::BTreeMap;

use turbo_dom::Handle;

use super::{source_id, LiveCapture, LiveTree};
use crate::layout_snapshot::SourceId;
use crate::style::ComputedStyle;
use crate::{StyledElement, StyledNode};

/// Budget for ancestor steps a single composition walks, matching the browser-env
/// `localCTM` cap (`svg_geometry.js`). Beyond it, the admission declines.
const MAX_DEPTH: usize = 512;

/// A row-major 2D affine, `[a, b, c, d, e, f]` (the `SVGMatrix` convention):
/// `(x, y) -> (a*x + c*y + e, b*x + d*y + f)`.
pub(super) type Matrix = [f64; 6];

const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// Collect the composed `getCTM()` for every SVG graphics source whose chain is
/// fully parsed. A source missing from the output stays unadmitted (the
/// embedder's JS layer falls back to its stub).
pub(super) fn collect(
    live: &LiveTree<'_>,
    capture: &LiveCapture,
    styled: &[StyledNode],
) -> BTreeMap<SourceId, Matrix> {
    let mut out = BTreeMap::new();
    let mut ancestors: Vec<&StyledElement> = Vec::new();
    walk(live, capture, styled, &mut ancestors, &mut out);
    out
}

fn walk<'a>(
    live: &LiveTree<'_>,
    capture: &LiveCapture,
    nodes: &'a [StyledNode],
    ancestors: &mut Vec<&'a StyledElement>,
    out: &mut BTreeMap<SourceId, Matrix>,
) {
    for node in nodes {
        let StyledNode::Element(element) = node else {
            continue;
        };
        if let Some(handle) = element.source {
            if is_svg_graphics(live, handle) && !inside_foreign_object(live, ancestors) {
                if let Some(matrix) = compose(live, element, ancestors) {
                    out.insert(source_id(capture.document, handle), matrix);
                }
            }
        }
        ancestors.push(element);
        walk(live, capture, &element.children, ancestors, out);
        ancestors.pop();
    }
}

/// Chrome 158 limits `getCTM()` to elements that implement `SVGGraphicsElement`
/// (the receiver check in `svg_geometry.js::ctmReceiver`).
fn is_svg_graphics(live: &LiveTree<'_>, handle: Handle) -> bool {
    if live.tree.namespace_uri(handle) != Some("http://www.w3.org/2000/svg") {
        return false;
    }
    matches!(
        live.tree.local_name(handle).unwrap_or(""),
        "svg"
            | "g"
            | "rect"
            | "circle"
            | "ellipse"
            | "line"
            | "path"
            | "polygon"
            | "polyline"
            | "use"
            | "image"
            | "text"
            | "tspan"
            | "textPath"
            | "defs"
            | "symbol"
            | "switch"
            | "a"
    )
}

/// `foreignObject` and its descendants decline; the batch keeps Chrome's
/// receiver check (which admits `foreignObject` itself) but the compose has no
/// box to drive HTML descendants, so we drop the whole subtree uniformly.
fn inside_foreign_object(live: &LiveTree<'_>, ancestors: &[&StyledElement]) -> bool {
    ancestors.iter().any(|ancestor| {
        ancestor.source.is_some_and(|handle| {
            live.tree.namespace_uri(handle) == Some("http://www.w3.org/2000/svg")
                && live.tree.local_name(handle) == Some("foreignObject")
        })
    })
}

/// The first ancestor `<svg>` (not counting `element` itself).
fn ancestor_svg_index(live: &LiveTree<'_>, ancestors: &[&StyledElement]) -> Option<usize> {
    ancestors
        .iter()
        .enumerate()
        .rev()
        .find_map(|(index, ancestor)| {
            let handle = ancestor.source?;
            (live.tree.namespace_uri(handle) == Some("http://www.w3.org/2000/svg")
                && live.tree.local_name(handle) == Some("svg"))
            .then_some(index)
        })
}

/// Compose the full CTM for `element`, declining on the first unparseable
/// transform, viewBox or missing layout box.
fn compose(
    live: &LiveTree<'_>,
    element: &StyledElement,
    ancestors: &[&StyledElement],
) -> Option<Matrix> {
    let steps = compose_steps(element, ancestors, ancestor_svg_index(live, ancestors))?;
    let mut result = IDENTITY;
    for (i, step) in steps.iter().enumerate() {
        result = apply_step(live, step, i, steps.len(), result)?;
    }
    result
        .iter()
        .all(|value| value.is_finite())
        .then_some(result)
}

/// Collect the bottom-up chain the compose walks: the element itself, then the
/// ancestors from the first `<svg>` upward (inclusive). An element without any
/// ancestor `<svg>` walks only itself, matching Chrome 158's `localCTM` stop at
/// the viewport.
fn compose_steps<'a>(
    element: &'a StyledElement,
    ancestors: &[&'a StyledElement],
    stop: Option<usize>,
) -> Option<Vec<&'a StyledElement>> {
    let mut steps: Vec<&StyledElement> = Vec::new();
    steps.push(element);
    if let Some(index) = stop {
        for ancestor in ancestors[index..].iter().rev() {
            steps.push(ancestor);
        }
    }
    (steps.len() <= MAX_DEPTH).then_some(steps)
}

fn apply_step(
    live: &LiveTree<'_>,
    step: &StyledElement,
    index: usize,
    len: usize,
    mut result: Matrix,
) -> Option<Matrix> {
    let handle = step.source?;
    let is_svg = live.tree.namespace_uri(handle) == Some("http://www.w3.org/2000/svg")
        && live.tree.local_name(handle) == Some("svg");
    if is_svg {
        let outer_box = if index == len - 1 {
            outer_viewport_box(step)
        } else {
            None
        };
        let viewport = svg_viewport_matrix(step, outer_box)?;
        result = multiply(viewport, result);
    }
    if let Some(raw) = attribute(step, "transform") {
        let parsed = parse_svg_transform_list(raw)?;
        result = multiply(parsed, result);
    }
    match css_transform_matrix(&step.style) {
        CssTransform::Matrix(parsed) => result = multiply(parsed, result),
        CssTransform::None => {}
        CssTransform::Declined => return None,
    }
    Some(result)
}

/// The outermost `<svg>`'s used layout box. The live styled forest keeps the
/// layout box on the `<svg>` element itself as `__layoutBox` presentational
/// attribute on `StyledElement` when captured; this slice expects the caller to
/// pre-stamp it into the `<svg>` style map. Without a trusted box we decline so
/// the embedder can fall back to its JS viewport provider.
fn outer_viewport_box(element: &StyledElement) -> Option<[f64; 4]> {
    let raw = element.style.get("--turbo-dom-svg-outer-used-box")?;
    let parts: Vec<f64> = raw
        .split_whitespace()
        .map(|part| part.parse::<f64>().ok().filter(|v| v.is_finite()))
        .collect::<Option<Vec<_>>>()?;
    (parts.len() == 4).then_some([parts[0], parts[1], parts[2], parts[3]])
}

/// Compute an `<svg>`'s own viewport matrix (viewBox mapping plus the nested x/y
/// offset). Mirrors `svg_geometry.js::svgViewportMatrix`.
fn svg_viewport_matrix(element: &StyledElement, outer_box: Option<[f64; 4]>) -> Option<Matrix> {
    let nested = outer_box.is_none();
    let (x, y) = viewport_origin(element, nested)?;
    let Some(view_box) = parse_view_box(attribute(element, "viewBox")) else {
        return Some([1.0, 0.0, 0.0, 1.0, x, y]);
    };
    let (bx, by, bw, bh) = view_box;
    if bw <= 0.0 || bh <= 0.0 {
        return Some([1.0, 0.0, 0.0, 1.0, x, y]);
    }
    let (width, height) = viewport_size(element, nested, outer_box)?;
    if width <= 0.0 || height <= 0.0 {
        return Some([1.0, 0.0, 0.0, 1.0, x, y]);
    }
    let align = parse_preserve_aspect_ratio(attribute(element, "preserveAspectRatio"));
    let (sx, sy, tx, ty) = aspect_fit(width, height, bw, bh, x, y, align);
    Some([sx, 0.0, 0.0, sy, tx - bx * sx, ty - by * sy])
}

fn viewport_origin(element: &StyledElement, nested: bool) -> Option<(f64, f64)> {
    if nested {
        Some((
            parse_length_attribute(element, "x")?,
            parse_length_attribute(element, "y")?,
        ))
    } else {
        Some((0.0, 0.0))
    }
}

fn viewport_size(
    element: &StyledElement,
    nested: bool,
    outer_box: Option<[f64; 4]>,
) -> Option<(f64, f64)> {
    if nested {
        Some((
            parse_length_attribute(element, "width")?,
            parse_length_attribute(element, "height")?,
        ))
    } else {
        let [_bx, _by, w, h] = outer_box?;
        Some((w, h))
    }
}

fn aspect_fit(
    width: f64,
    height: f64,
    bw: f64,
    bh: f64,
    x: f64,
    y: f64,
    align: (Align, Scale),
) -> (f64, f64, f64, f64) {
    let (align, scale_mode) = align;
    let sx = width / bw;
    let sy = height / bh;
    if matches!(align, Align::None) {
        return (sx, sy, x, y);
    }
    let scale = if matches!(scale_mode, Scale::Slice) {
        sx.max(sy)
    } else {
        sx.min(sy)
    };
    let dx = width - bw * scale;
    let dy = height - bh * scale;
    (scale, scale, x + align.dx(dx), y + align.dy(dy))
}

/// Read a bare `getAttribute` value from the styled element's capture (SVG
/// attribute names keep their original case because they are parsed in the SVG
/// namespace).
fn attribute<'a>(element: &'a StyledElement, name: &str) -> Option<&'a str> {
    element
        .attrs
        .iter()
        .find(|attr| attr.name == name)
        .map(|attr| attr.value.as_str())
}

/// Outcome of reading an element's CSS `transform` under the batch's rules.
enum CssTransform {
    /// A parsed matrix contributes to the chain.
    Matrix(Matrix),
    /// The property is absent, `none`, or empty: no contribution.
    None,
    /// An unsupported value or unresolved `transform-origin`: decline.
    Declined,
}

/// The CSS `transform` from the computed style.
fn css_transform_matrix(style: &ComputedStyle) -> CssTransform {
    let raw = match style.get("transform") {
        None => return CssTransform::None,
        Some(value) => value.trim(),
    };
    if raw.is_empty() || raw.eq_ignore_ascii_case("none") {
        return CssTransform::None;
    }
    let Some(base) = parse_css_transform_list(raw) else {
        return CssTransform::Declined;
    };
    // `transform-origin` is admitted only when it resolves to a bare numeric
    // offset in px (the probe's `transform-origin: 10px 20px`). Any percentage
    // would need the element's own border box, which this collector does not
    // carry yet, so we decline.
    let Some((ox, oy)) = parse_transform_origin(style.get("transform-origin")) else {
        return CssTransform::Declined;
    };
    if ox == 0.0 && oy == 0.0 {
        return CssTransform::Matrix(base);
    }
    let shift = [1.0, 0.0, 0.0, 1.0, ox, oy];
    let unshift = [1.0, 0.0, 0.0, 1.0, -ox, -oy];
    CssTransform::Matrix(multiply(multiply(shift, base), unshift))
}

/// Parse `transform-origin: <len> <len>` into pure CSS pixels. Any percentage,
/// keyword or three-value form declines (`None`).
fn parse_transform_origin(raw: Option<&str>) -> Option<(f64, f64)> {
    let Some(raw) = raw else {
        return Some((0.0, 0.0));
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Some((0.0, 0.0));
    }
    let mut parts = trimmed.split_whitespace();
    let (Some(a), Some(b)) = (parts.next(), parts.next()) else {
        return None;
    };
    if parts.next().is_some() {
        return None;
    }
    Some((parse_px_length(a)?, parse_px_length(b)?))
}

/// Parse a bare SVG length attribute as a finite number: digits, optional sign,
/// optional fractional part, optional exponent. Trailing units decline.
fn parse_length_attribute(element: &StyledElement, name: &str) -> Option<f64> {
    let Some(raw) = attribute(element, name) else {
        return Some(0.0);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Some(0.0);
    }
    let value: f64 = trimmed.parse().ok()?;
    value.is_finite().then_some(value)
}

/// A CSS `transform` `translate()` arg or `transform-origin` component in
/// absolute pixels (Chrome's fast-path cases: unitless 0, number + `px`).
/// Percentages, other units, `calc()` and keywords decline.
fn parse_px_length(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed == "0" {
        return Some(0.0);
    }
    let body = trimmed.strip_suffix("px")?;
    let value: f64 = body.parse().ok()?;
    value.is_finite().then_some(value)
}

/// The `align` component of a parsed `preserveAspectRatio`: `none` for no
/// alignment, or an `(x, y)` pair over the Chrome 158 grammar.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Align {
    None,
    XY(Axis, Axis),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Axis {
    Min,
    Mid,
    Max,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Scale {
    Meet,
    Slice,
}

impl Align {
    fn dx(self, span: f64) -> f64 {
        match self {
            Align::None => 0.0,
            Align::XY(axis, _) => axis.offset(span),
        }
    }
    fn dy(self, span: f64) -> f64 {
        match self {
            Align::None => 0.0,
            Align::XY(_, axis) => axis.offset(span),
        }
    }
}

impl Axis {
    fn offset(self, span: f64) -> f64 {
        match self {
            Axis::Min => 0.0,
            Axis::Mid => span / 2.0,
            Axis::Max => span,
        }
    }
    fn from_letters(letters: &str) -> Option<Self> {
        match letters {
            "Min" => Some(Axis::Min),
            "Mid" => Some(Axis::Mid),
            "Max" => Some(Axis::Max),
            _ => None,
        }
    }
}

fn parse_preserve_aspect_ratio(raw: Option<&str>) -> (Align, Scale) {
    let Some(raw) = raw else {
        return (Align::XY(Axis::Mid, Axis::Mid), Scale::Meet);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (Align::XY(Axis::Mid, Axis::Mid), Scale::Meet);
    }
    let mut tokens = trimmed.split_ascii_whitespace();
    let align_token = tokens.next().unwrap_or("");
    let scale_token = tokens.next();
    if tokens.next().is_some() {
        return (Align::XY(Axis::Mid, Axis::Mid), Scale::Meet);
    }
    let scale = match scale_token {
        None | Some("meet") => Scale::Meet,
        Some("slice") => Scale::Slice,
        _ => return (Align::XY(Axis::Mid, Axis::Mid), Scale::Meet),
    };
    let align = if align_token == "none" {
        Align::None
    } else if align_token.len() == 8 && align_token.starts_with('x') {
        let xaxis = &align_token[1..4];
        let yaxis = &align_token[5..8];
        if &align_token[4..5] != "Y" {
            return (Align::XY(Axis::Mid, Axis::Mid), scale);
        }
        match (Axis::from_letters(xaxis), Axis::from_letters(yaxis)) {
            (Some(x), Some(y)) => Align::XY(x, y),
            _ => Align::XY(Axis::Mid, Axis::Mid),
        }
    } else {
        Align::XY(Axis::Mid, Axis::Mid)
    };
    (align, scale)
}

fn parse_view_box(raw: Option<&str>) -> Option<(f64, f64, f64, f64)> {
    let raw = raw?.trim();
    let tokens: Vec<_> = raw
        .split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|s| !s.is_empty())
        .collect();
    if tokens.len() != 4 {
        return None;
    }
    let values: Option<Vec<f64>> = tokens
        .iter()
        .map(|t| t.parse::<f64>().ok().filter(|v| v.is_finite()))
        .collect();
    let v = values?;
    Some((v[0], v[1], v[2], v[3]))
}

/// `[a, b, c, d, e, f] = left · right` where each matrix is row-major `SVGMatrix`
/// form (`(x, y) -> (ax+cy+e, bx+dy+f)`).
pub(super) fn multiply(left: Matrix, right: Matrix) -> Matrix {
    [
        left[0] * right[0] + left[2] * right[1],
        left[1] * right[0] + left[3] * right[1],
        left[0] * right[2] + left[2] * right[3],
        left[1] * right[2] + left[3] * right[3],
        left[0] * right[4] + left[2] * right[5] + left[4],
        left[1] * right[4] + left[3] * right[5] + left[5],
    ]
}

/// Parse an SVG `transform` attribute list (translate/scale/rotate/skewX/skewY/
/// matrix) into one composed matrix. Any unrecognized function or malformed
/// argument list declines (`None`).
pub(super) fn parse_svg_transform_list(raw: &str) -> Option<Matrix> {
    let mut remaining = raw.trim_start();
    let mut result = IDENTITY;
    let mut any = false;
    while !remaining.is_empty() {
        let name_end = remaining
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(remaining.len());
        if name_end == 0 {
            return None;
        }
        let name = &remaining[..name_end];
        let rest = remaining[name_end..].trim_start();
        let paren_rest = rest.strip_prefix('(')?;
        let close = paren_rest.find(')')?;
        let args_str = &paren_rest[..close];
        let args: Vec<f64> = parse_number_list(args_str)?;
        let step = svg_transform_fn(name, &args)?;
        result = multiply(result, step);
        any = true;
        remaining = paren_rest[close + 1..]
            .trim_start_matches(|c: char| c == ',' || c.is_ascii_whitespace());
    }
    any.then_some(result)
}

fn parse_number_list(raw: &str) -> Option<Vec<f64>> {
    raw.split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<f64>().ok().filter(|v| v.is_finite()))
        .collect()
}

fn svg_transform_fn(name: &str, args: &[f64]) -> Option<Matrix> {
    match name {
        "translate" => match args.len() {
            1 => Some([1.0, 0.0, 0.0, 1.0, args[0], 0.0]),
            2 => Some([1.0, 0.0, 0.0, 1.0, args[0], args[1]]),
            _ => None,
        },
        "scale" => match args.len() {
            1 => Some([args[0], 0.0, 0.0, args[0], 0.0, 0.0]),
            2 => Some([args[0], 0.0, 0.0, args[1], 0.0, 0.0]),
            _ => None,
        },
        "rotate" => match args.len() {
            1 => {
                let (s, c) = args[0].to_radians().sin_cos();
                Some([c, s, -s, c, 0.0, 0.0])
            }
            3 => {
                let (s, c) = args[0].to_radians().sin_cos();
                let (cx, cy) = (args[1], args[2]);
                Some(multiply(
                    [1.0, 0.0, 0.0, 1.0, cx, cy],
                    multiply([c, s, -s, c, 0.0, 0.0], [1.0, 0.0, 0.0, 1.0, -cx, -cy]),
                ))
            }
            _ => None,
        },
        "skewX" => {
            if args.len() != 1 {
                return None;
            }
            Some([1.0, 0.0, args[0].to_radians().tan(), 1.0, 0.0, 0.0])
        }
        "skewY" => {
            if args.len() != 1 {
                return None;
            }
            Some([1.0, args[0].to_radians().tan(), 0.0, 1.0, 0.0, 0.0])
        }
        "matrix" => {
            (args.len() == 6).then(|| [args[0], args[1], args[2], args[3], args[4], args[5]])
        }
        _ => None,
    }
}

/// Parse a CSS 2D `transform` (`v0.8.11`'s own waves — the whole translate /
/// scale / rotate / skew / matrix family — plus `translate3d` / `scale3d` when
/// their `z` component is zero and `rotate3d` only on the Z axis).
fn parse_css_transform_list(raw: &str) -> Option<Matrix> {
    let mut remaining = raw.trim();
    let mut result = IDENTITY;
    let mut any = false;
    while !remaining.is_empty() {
        let name_end = remaining
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '-')
            .unwrap_or(remaining.len());
        if name_end == 0 {
            return None;
        }
        let name = &remaining[..name_end];
        let rest = remaining[name_end..].trim_start();
        let paren_rest = rest.strip_prefix('(')?;
        let close = paren_rest.find(')')?;
        let args_str = &paren_rest[..close];
        let step = css_transform_fn(name, args_str)?;
        result = multiply(result, step);
        any = true;
        remaining = paren_rest[close + 1..]
            .trim_start_matches(|c: char| c == ',' || c.is_ascii_whitespace());
    }
    any.then_some(result)
}

fn css_transform_fn(name: &str, args: &str) -> Option<Matrix> {
    css_translate_family(name, args)
        .or_else(|| css_scale_family(name, args))
        .or_else(|| css_rotate_family(name, args))
        .or_else(|| css_skew_family(name, args))
        .or_else(|| css_matrix_family(name, args))
}

fn css_matrix_family(name: &str, args: &str) -> Option<Matrix> {
    match name {
        "none" => Some(IDENTITY),
        "matrix" => css_fn_matrix(args),
        _ => None,
    }
}

fn css_translate_family(name: &str, args: &str) -> Option<Matrix> {
    match name {
        "translate" | "translate3d" => css_fn_translate(name, args),
        "translateX" => Some([1.0, 0.0, 0.0, 1.0, parse_px_length(args)?, 0.0]),
        "translateY" => Some([1.0, 0.0, 0.0, 1.0, 0.0, parse_px_length(args)?]),
        "translateZ" => (parse_px_length(args)? == 0.0).then_some(IDENTITY),
        _ => None,
    }
}

fn css_scale_family(name: &str, args: &str) -> Option<Matrix> {
    match name {
        "scale" | "scale3d" => css_fn_scale(name, args),
        "scaleX" => Some([args.trim().parse::<f64>().ok()?, 0.0, 0.0, 1.0, 0.0, 0.0]),
        "scaleY" => Some([1.0, 0.0, 0.0, args.trim().parse::<f64>().ok()?, 0.0, 0.0]),
        "scaleZ" => (args.trim().parse::<f64>().ok()? == 1.0).then_some(IDENTITY),
        _ => None,
    }
}

fn css_rotate_family(name: &str, args: &str) -> Option<Matrix> {
    match name {
        "rotate" | "rotateZ" => css_fn_rotate(args),
        "rotate3d" => css_fn_rotate3d(args),
        _ => None,
    }
}

fn css_skew_family(name: &str, args: &str) -> Option<Matrix> {
    match name {
        "skew" => css_fn_skew(args),
        "skewX" => Some([
            1.0,
            0.0,
            parse_css_angle(args.trim())?.to_radians().tan(),
            1.0,
            0.0,
            0.0,
        ]),
        "skewY" => Some([
            1.0,
            parse_css_angle(args.trim())?.to_radians().tan(),
            0.0,
            1.0,
            0.0,
            0.0,
        ]),
        _ => None,
    }
}

fn css_fn_matrix(args: &str) -> Option<Matrix> {
    let values: Vec<f64> = parse_number_list(args)?;
    (values.len() == 6).then(|| {
        [
            values[0], values[1], values[2], values[3], values[4], values[5],
        ]
    })
}

fn css_fn_translate(name: &str, args: &str) -> Option<Matrix> {
    let parts: Vec<&str> = args.split(',').map(str::trim).collect();
    if name == "translate3d" {
        return css_translate3d(&parts);
    }
    if !(1..=2).contains(&parts.len()) {
        return None;
    }
    let tx = parse_px_length(parts[0])?;
    let ty = parts.get(1).copied().map_or(Some(0.0), parse_px_length)?;
    Some([1.0, 0.0, 0.0, 1.0, tx, ty])
}

fn css_translate3d(parts: &[&str]) -> Option<Matrix> {
    if parts.len() != 3 {
        return None;
    }
    let tx = parse_px_length(parts[0])?;
    let ty = parse_px_length(parts[1])?;
    let tz = parse_px_length(parts[2])?;
    if tz != 0.0 {
        return None;
    }
    Some([1.0, 0.0, 0.0, 1.0, tx, ty])
}

fn css_fn_scale(name: &str, args: &str) -> Option<Matrix> {
    let values: Vec<f64> = parse_number_list(args)?;
    if name == "scale3d" {
        if values.len() != 3 || values[2] != 1.0 {
            return None;
        }
        return Some([values[0], 0.0, 0.0, values[1], 0.0, 0.0]);
    }
    match values.len() {
        1 => Some([values[0], 0.0, 0.0, values[0], 0.0, 0.0]),
        2 => Some([values[0], 0.0, 0.0, values[1], 0.0, 0.0]),
        _ => None,
    }
}

fn css_fn_rotate(args: &str) -> Option<Matrix> {
    let angle = parse_css_angle(args.trim())?;
    let (s, c) = angle.to_radians().sin_cos();
    Some([c, s, -s, c, 0.0, 0.0])
}

fn css_fn_rotate3d(args: &str) -> Option<Matrix> {
    let parts: Vec<&str> = args.split(',').map(str::trim).collect();
    if parts.len() != 4 {
        return None;
    }
    let sign = rotate3d_axis_sign(parts[0], parts[1], parts[2])?;
    let angle = parse_css_angle(parts[3])? * sign;
    let (s, c) = angle.to_radians().sin_cos();
    Some([c, s, -s, c, 0.0, 0.0])
}

fn rotate3d_axis_sign(x: &str, y: &str, z: &str) -> Option<f64> {
    let xv: f64 = x.parse().ok()?;
    let yv: f64 = y.parse().ok()?;
    let zv: f64 = z.parse().ok()?;
    if xv != 0.0 || yv != 0.0 || zv == 0.0 {
        return None;
    }
    Some(if zv > 0.0 { 1.0 } else { -1.0 })
}

fn css_fn_skew(args: &str) -> Option<Matrix> {
    let parts: Vec<&str> = args.split(',').map(str::trim).collect();
    if parts.is_empty() || parts.len() > 2 {
        return None;
    }
    let x = parse_css_angle(parts[0])?.to_radians().tan();
    let y = if parts.len() == 2 {
        parse_css_angle(parts[1])?.to_radians().tan()
    } else {
        0.0
    };
    Some([1.0, y, x, 1.0, 0.0, 0.0])
}

/// Parse a CSS `<angle>`: deg, grad, rad, turn, and unitless 0.
fn parse_css_angle(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed == "0" {
        return Some(0.0);
    }
    for (unit, scale) in [
        ("deg", 1.0),
        ("grad", 0.9),
        ("rad", 180.0 / std::f64::consts::PI),
        ("turn", 360.0),
    ] {
        if let Some(body) = trimmed.strip_suffix(unit) {
            let value: f64 = body.parse().ok()?;
            return value.is_finite().then_some(value * scale);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-9;

    fn approx(a: Matrix, b: Matrix) {
        for index in 0..6 {
            assert!(
                (a[index] - b[index]).abs() < EPS,
                "matrix[{index}] = {} vs {}",
                a[index],
                b[index]
            );
        }
    }

    #[test]
    fn multiply_composes_svg_matrices_in_svgmatrix_order() {
        let a = [1.0, 0.0, 0.0, 1.0, 5.0, 8.0];
        let b = [2.0, 0.0, 0.0, 3.0, 0.0, 0.0];
        approx(multiply(a, b), [2.0, 0.0, 0.0, 3.0, 5.0, 8.0]);
        approx(multiply(b, a), [2.0, 0.0, 0.0, 3.0, 10.0, 24.0]);
    }

    #[test]
    fn parse_svg_transform_accepts_chrome_158_shapes() {
        let result = parse_svg_transform_list("translate(5 8)").unwrap();
        approx(result, [1.0, 0.0, 0.0, 1.0, 5.0, 8.0]);
        let result = parse_svg_transform_list("scale(2 3)").unwrap();
        approx(result, [2.0, 0.0, 0.0, 3.0, 0.0, 0.0]);
        let result = parse_svg_transform_list("matrix(1,0,0,1,7,9)").unwrap();
        approx(result, [1.0, 0.0, 0.0, 1.0, 7.0, 9.0]);
        let result = parse_svg_transform_list("translate(10,20) scale(2)").unwrap();
        approx(result, [2.0, 0.0, 0.0, 2.0, 10.0, 20.0]);
        let result = parse_svg_transform_list("rotate(90)").unwrap();
        approx(result, [0.0, 1.0, -1.0, 0.0, 0.0, 0.0]);
        let result = parse_svg_transform_list("rotate(90 10 20)").unwrap();
        approx(result, [0.0, 1.0, -1.0, 0.0, 30.0, 10.0]);
        let result = parse_svg_transform_list("skewX(45)").unwrap();
        approx(result, [1.0, 0.0, 1.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn parse_svg_transform_declines_malformed_lists() {
        assert!(parse_svg_transform_list("translate 5 8").is_none());
        assert!(parse_svg_transform_list("translate(5)x").is_none());
        assert!(parse_svg_transform_list("translate(5,").is_none());
        assert!(parse_svg_transform_list("mystery(1)").is_none());
        assert!(parse_svg_transform_list("translate(5),scale(2)").is_some());
        assert!(parse_svg_transform_list("translate( 5 )").is_some());
    }

    #[test]
    fn parse_css_transform_covers_the_v0_8_11_wave_family() {
        approx(
            parse_css_transform_list("matrix(1,0,0,1,7,9)").unwrap(),
            [1.0, 0.0, 0.0, 1.0, 7.0, 9.0],
        );
        approx(
            parse_css_transform_list("translate(2px, 3px) scale(2)").unwrap(),
            [2.0, 0.0, 0.0, 2.0, 2.0, 3.0],
        );
        approx(parse_css_transform_list("rotate(1turn)").unwrap(), IDENTITY);
        approx(
            parse_css_transform_list("skew(45deg, 0deg)").unwrap(),
            [1.0, 0.0, 1.0, 1.0, 0.0, 0.0],
        );
        approx(
            parse_css_transform_list("scale3d(2, 3, 1)").unwrap(),
            [2.0, 0.0, 0.0, 3.0, 0.0, 0.0],
        );
        approx(
            parse_css_transform_list("rotate3d(0, 0, -1, 90deg)").unwrap(),
            [0.0, -1.0, 1.0, 0.0, 0.0, 0.0],
        );
        assert!(parse_css_transform_list("perspective(100px)").is_none());
        assert!(parse_css_transform_list("translateZ(10px)").is_none());
        assert!(parse_css_transform_list("scale3d(2, 3, 2)").is_none());
    }

    fn css_matrix_or_panic(style: &ComputedStyle) -> Matrix {
        match css_transform_matrix(style) {
            CssTransform::Matrix(matrix) => matrix,
            CssTransform::None => panic!("expected a transform, got none"),
            CssTransform::Declined => panic!("transform declined"),
        }
    }

    #[test]
    fn transform_origin_shifts_the_css_matrix_about_its_anchor() {
        let style = ComputedStyle::from_pairs([
            ("transform", "scale(2)"),
            ("transform-origin", "10px 20px"),
        ]);
        approx(
            css_matrix_or_panic(&style),
            [2.0, 0.0, 0.0, 2.0, -10.0, -20.0],
        );
    }

    #[test]
    fn transform_origin_declines_unsupported_units() {
        let style =
            ComputedStyle::from_pairs([("transform", "scale(2)"), ("transform-origin", "50% 50%")]);
        assert!(matches!(
            css_transform_matrix(&style),
            CssTransform::Declined
        ));
        let style =
            ComputedStyle::from_pairs([("transform", "scale(2)"), ("transform-origin", "1em 0px")]);
        assert!(matches!(
            css_transform_matrix(&style),
            CssTransform::Declined
        ));
    }

    #[test]
    fn view_box_grammar_demands_four_finite_numbers() {
        assert_eq!(
            parse_view_box(Some("0 0 100 100")),
            Some((0.0, 0.0, 100.0, 100.0))
        );
        assert_eq!(
            parse_view_box(Some("0,0,100,100")),
            Some((0.0, 0.0, 100.0, 100.0))
        );
        assert_eq!(
            parse_view_box(Some("\n 0 0 20 20 ")),
            Some((0.0, 0.0, 20.0, 20.0))
        );
        assert_eq!(parse_view_box(Some("0 0 100")), None);
        assert_eq!(parse_view_box(Some("0 0 100 100 extra")), None);
        assert_eq!(parse_view_box(Some("0 0 NaN 100")), None);
        assert_eq!(parse_view_box(None), None);
    }

    #[test]
    fn preserve_aspect_ratio_defaults_to_xmidymid_meet() {
        assert_eq!(
            parse_preserve_aspect_ratio(None),
            (Align::XY(Axis::Mid, Axis::Mid), Scale::Meet)
        );
        assert_eq!(
            parse_preserve_aspect_ratio(Some("none")),
            (Align::None, Scale::Meet)
        );
        assert_eq!(
            parse_preserve_aspect_ratio(Some("xMaxYMax slice")),
            (Align::XY(Axis::Max, Axis::Max), Scale::Slice)
        );
        assert_eq!(
            parse_preserve_aspect_ratio(Some("xMinYMin")),
            (Align::XY(Axis::Min, Axis::Min), Scale::Meet)
        );
    }

    fn styled_svg(
        local: &str,
        attrs: &[(&str, &str)],
        style_pairs: &[(&str, &str)],
    ) -> StyledElement {
        StyledElement {
            tag: crate::Tag::Html(local.to_string()),
            attrs: attrs
                .iter()
                .map(|(name, value)| crate::Attr {
                    name: (*name).to_string(),
                    value: (*value).to_string(),
                })
                .collect(),
            style: ComputedStyle::from_pairs(style_pairs.iter().copied()),
            children: Vec::new(),
            source: None,
        }
    }

    /// Outer `<svg>` with `viewBox="0 0 100 100"` in a 200x100 box picks
    /// `xMidYMid meet` with `scale = min(2, 1) = 1` and centers horizontally
    /// (`dx = 100`), reproducing Chrome 158's `[1, 0, 0, 1, 50, 0]`.
    #[test]
    fn outer_svg_viewport_matches_chrome_158_nested_fixture() {
        let outer = styled_svg(
            "svg",
            &[("viewBox", "0 0 100 100")],
            &[("--turbo-dom-svg-outer-used-box", "0 0 200 100")],
        );
        let viewport = svg_viewport_matrix(&outer, outer_viewport_box(&outer)).unwrap();
        approx(viewport, [1.0, 0.0, 0.0, 1.0, 50.0, 0.0]);
    }

    /// The inner `<svg>` of the Chrome 158 CTM fixture: `x=10 y=20 width=40
    /// height=20 viewBox="0 0 20 20"` -> `[1, 0, 0, 1, 20, 20]` under the default
    /// `xMidYMid meet` (`scale = min(2, 1) = 1`, `dx = 20`, `dy = 0`).
    #[test]
    fn nested_svg_viewport_centers_within_the_outer_user_box() {
        let inner = styled_svg(
            "svg",
            &[
                ("x", "10"),
                ("y", "20"),
                ("width", "40"),
                ("height", "20"),
                ("viewBox", "0 0 20 20"),
            ],
            &[],
        );
        let viewport = svg_viewport_matrix(&inner, None).unwrap();
        approx(viewport, [1.0, 0.0, 0.0, 1.0, 20.0, 20.0]);
    }

    /// Chrome 158 fixture: `scale(2)` at `transform-origin: 10px 20px` on a plain
    /// rect gives `[2, 0, 0, 2, -10, -20]`.
    #[test]
    fn css_transform_origin_reproduces_chrome_158_origin_fixture() {
        let style = ComputedStyle::from_pairs([
            ("transform", "scale(2)"),
            ("transform-origin", "10px 20px"),
        ]);
        approx(
            css_matrix_or_panic(&style),
            [2.0, 0.0, 0.0, 2.0, -10.0, -20.0],
        );
    }

    /// Chrome 158 fixture: a `rect` under `<g transform="translate(5 8)">` with
    /// `transform="scale(2 3)"` composed to `[2, 0, 0, 3, 5, 8]` when neither
    /// svg carries a viewBox (so no viewport mapping contributes).
    #[test]
    fn rect_attribute_chain_matches_chrome_158_attr_fixture() {
        let tree = turbo_dom::Tree::parse(
            "<!doctype html><svg id=\"o\"><g id=\"g\" transform=\"translate(5 8)\"><rect id=\"r\" transform=\"scale(2 3)\"></rect></g></svg>",
        );
        let mut outer = styled_svg("svg", &[], &[]);
        let mut g = styled_svg("g", &[("transform", "translate(5 8)")], &[]);
        let mut rect = styled_svg("rect", &[("transform", "scale(2 3)")], &[]);
        outer.source = Some(tree.query_selector("#o").unwrap());
        g.source = Some(tree.query_selector("#g").unwrap());
        rect.source = Some(tree.query_selector("#r").unwrap());
        let children = super::super::testing::light_children(&tree);
        let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
        let live = LiveTree {
            tree: &tree,
            document: 1,
            children: &provider,
        };
        let matrix = compose(&live, &rect, &[&outer, &g]).unwrap();
        approx(matrix, [2.0, 0.0, 0.0, 3.0, 5.0, 8.0]);
    }

    type ChainStep = (String, Vec<(String, String)>, Vec<(String, String)>);

    /// Compose a synthetic ancestor chain the fixture describes without going
    /// through the live snapshot pipeline. Every case calls this with its
    /// pre-decoded `[a, b, c, d, e, f]`, so the compose exactly mirrors the
    /// Chrome 158 run against the probe.
    fn compose_from_chain(
        chain: &[ChainStep],
        outer_used_box: Option<[f64; 4]>,
        target_index: usize,
    ) -> Option<Matrix> {
        let tree = turbo_dom::Tree::parse(&fixture_markup(chain));
        let children = super::super::testing::light_children(&tree);
        let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
        let live = LiveTree {
            tree: &tree,
            document: 1,
            children: &provider,
        };
        // Build StyledElements in chain order, stamping the outer_used_box on
        // the root `<svg>` when the fixture supplies one.
        let handles: Vec<Handle> = chain
            .iter()
            .enumerate()
            .map(|(index, _)| {
                tree.query_selector(&format!("#n{index}"))
                    .unwrap_or_else(|| panic!("missing #n{index}"))
            })
            .collect();
        let styled_elements: Vec<StyledElement> = chain
            .iter()
            .enumerate()
            .map(|(index, (local, attrs, style_pairs))| {
                let attrs_slice: Vec<(&str, &str)> = attrs
                    .iter()
                    .map(|(name, value)| (name.as_str(), value.as_str()))
                    .collect();
                let mut element = styled_svg(
                    local,
                    &attrs_slice,
                    &style_pairs
                        .iter()
                        .map(|(name, value)| (name.as_str(), value.as_str()))
                        .collect::<Vec<_>>(),
                );
                element.source = Some(handles[index]);
                if index == 0 {
                    if let Some([x, y, w, h]) = outer_used_box {
                        element
                            .style
                            .set("--turbo-dom-svg-outer-used-box", format!("{x} {y} {w} {h}"));
                    }
                }
                element
            })
            .collect();
        let ancestor_refs: Vec<&StyledElement> = styled_elements[..target_index].iter().collect();
        compose(&live, &styled_elements[target_index], &ancestor_refs)
    }

    fn fixture_markup(chain: &[ChainStep]) -> String {
        use std::fmt::Write as _;
        let mut html = String::from("<!doctype html>");
        for (index, (local, attrs, _)) in chain.iter().enumerate() {
            html.push('<');
            html.push_str(local);
            write!(html, " id=\"n{index}\"").unwrap();
            for (name, value) in attrs {
                html.push(' ');
                html.push_str(name);
                html.push_str("=\"");
                html.push_str(value);
                html.push('"');
            }
            html.push('>');
        }
        for (local, _, _) in chain.iter().rev() {
            write!(html, "</{local}>").unwrap();
        }
        html
    }

    #[test]
    fn chrome_158_svg_ctm_fixture_cases_all_admit() {
        let raw = include_str!("../../tests/fixtures/svg_ctm_chrome158.json");
        let fixture: serde_json::Value = serde_json::from_str(raw).unwrap();
        let cases = fixture["cases"].as_array().unwrap();
        assert!(!cases.is_empty(), "expected non-empty fixture");
        for case in cases {
            let name = case["name"].as_str().unwrap();
            let outer_used_box = case
                .get("outer_used_box")
                .and_then(|value| value.as_array())
                .map(|values| {
                    let mut out = [0.0_f64; 4];
                    for (slot, item) in out.iter_mut().zip(values) {
                        *slot = item.as_f64().unwrap();
                    }
                    out
                });
            let target_index = case["target_index"].as_u64().unwrap() as usize;
            let expected: Matrix = {
                let values = case["expected"].as_array().unwrap();
                let mut out = [0.0_f64; 6];
                for (slot, item) in out.iter_mut().zip(values) {
                    *slot = item.as_f64().unwrap();
                }
                out
            };
            let chain: Vec<ChainStep> = case["chain"]
                .as_array()
                .unwrap()
                .iter()
                .map(|step| {
                    let local = step["local"].as_str().unwrap().to_string();
                    let attrs: Vec<(String, String)> = step["attrs"]
                        .as_object()
                        .map(|map| {
                            map.iter()
                                .map(|(key, value)| {
                                    (key.clone(), value.as_str().unwrap().to_string())
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let style: Vec<(String, String)> = step["style"]
                        .as_object()
                        .map(|map| {
                            map.iter()
                                .map(|(key, value)| {
                                    (key.clone(), value.as_str().unwrap().to_string())
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    (local, attrs, style)
                })
                .collect();
            let matrix = compose_from_chain(&chain, outer_used_box, target_index)
                .unwrap_or_else(|| panic!("case {name} failed to admit"));
            for (index, (got, want)) in matrix.iter().zip(expected.iter()).enumerate() {
                assert!(
                    (got - want).abs() < EPS,
                    "case {name} matrix[{index}] = {got} vs {want}"
                );
            }
        }
    }

    /// End-to-end over a captured live tree: without a stamped outer
    /// `--turbo-dom-svg-outer-used-box` on the outermost `<svg>`, every SVG
    /// graphics element in the subtree still admits with the identity (no
    /// viewBox to apply).
    #[test]
    fn element_without_svg_viewport_declines_gracefully() {
        let tree = turbo_dom::Tree::parse(
            "<!doctype html><svg id=\"o\"><g id=\"g\"><rect id=\"r\"></rect></g></svg>",
        );
        let children = super::super::testing::light_children(&tree);
        let capture = super::super::testing::capture_light(&tree, &children);
        let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
        let live = LiveTree {
            tree: &tree,
            document: super::super::testing::DOCUMENT,
            children: &provider,
        };
        let style = super::super::LiveStyle {
            tree: live,
            origins: &[],
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(crate::style::parse_declarations(text)),
        };
        let styled = super::super::style::style(&style, &capture).unwrap();
        let out = collect(&style.tree, &capture, &styled);
        // Every SVG graphics source admits; the outer's CTM is identity (no
        // viewBox to apply), and descendants inherit the identity too.
        let rect_id = super::super::testing::id(&tree, "#r");
        let outer_id = super::super::testing::id(&tree, "#o");
        let g_id = super::super::testing::id(&tree, "#g");
        assert!(
            out.contains_key(&outer_id),
            "outer should admit: got {:?}",
            out.keys().collect::<Vec<_>>()
        );
        assert!(out.contains_key(&g_id), "g should admit");
        assert!(out.contains_key(&rect_id), "rect should admit");
        approx(out[&outer_id], IDENTITY);
        approx(out[&g_id], IDENTITY);
        approx(out[&rect_id], IDENTITY);
    }
}
