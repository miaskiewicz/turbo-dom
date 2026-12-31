//! Chrome 158's `<foreignObject>` content box geometry computed from the live
//! styled forest ([turbo-dom#667]).
//!
//! A `<foreignObject>` embeds HTML (or any non-SVG namespace) inside SVG. The
//! wrapper itself lives in the SVG user-coordinate system: four SVG lengths
//! (`x`, `y`, `width`, `height`) position and size its rect, and the rect is
//! transformed into the nearest viewport by the ancestor CTM (viewBox mapping
//! plus every `transform` attribute on the chain). HTML inside lays out with
//! CSS pixels at the local SVG scale — the width / height user-unit values
//! are the content box's size, and the ancestor CTM scales / rotates /
//! translates it into user space.
//!
//! The reported CTM is Chrome's `foreignObject.parentNode.getCTM()`: the
//! parent-to-nearest-viewport matrix. It is composed of pure SVG pieces:
//!
//! - each ancestor `<svg>`'s `viewBox` mapping (sized by the embedder's
//!   layout box on the outermost one, by `width` / `height` / `x` / `y`
//!   attributes on a nested one),
//! - each ancestor's SVG `transform` attribute (SVG transform grammar).
//!
//! The foreignObject's OWN `transform` attribute and any CSS `transform` are
//! not folded into the reported CTM: the stored matrix is the *parent* CTM,
//! so `(x, y)` maps correctly without double-counting, and an embedder that
//! holds the fo's own transform composes it in on top. CSS `transform` on
//! ancestor SVG elements is left out because Chrome's `getCTM()` on a
//! non-absolute-positioned root `<svg>` returns it undecorated by any
//! outer CSS transform; the SVG CTM is an internal-coordinates matrix.
//!
//! [`collect`] admits one entry per live `<foreignObject>` whose ancestor
//! chain is in a SVG viewport and composes cleanly: same budgets as
//! [`super::svg_ctm`] (`[MAX_DEPTH]` chain length), decline on any
//! unparseable SVG transform attribute, nested `<svg>` with a non-numeric
//! `x` / `y` / `width` / `height`, or outermost `<svg>` missing the
//! embedder's stamped layout box
//! (`--turbo-dom-svg-outer-used-box`).
//!
//! [turbo-dom#667]: https://github.com/miaskiewicz/turbo-dom/issues/667

use std::collections::BTreeMap;

use turbo_dom::Handle;

use super::svg_ctm::{multiply, parse_svg_transform_list};
use super::{source_id, LiveCapture, LiveTree};
use crate::layout_snapshot::SourceId;
use crate::{StyledElement, StyledNode};

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// Row-major 2D affine (`SVGMatrix`).
type Matrix = [f64; 6];

const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// Ancestor chain cap, matching [`super::svg_ctm::MAX_DEPTH`] in spirit.
const MAX_DEPTH: usize = 512;

/// A foreignObject's content box in its local SVG user-coordinate system plus
/// the CTM that maps that system to the nearest viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvgForeignObjectLayout {
    /// `x` attribute (user units). Defaults to `0` when absent.
    pub x: f64,
    /// `y` attribute (user units). Defaults to `0` when absent.
    pub y: f64,
    /// `width` attribute (user units). Defaults to `0` when absent.
    pub width: f64,
    /// `height` attribute (user units). Defaults to `0` when absent.
    pub height: f64,
    /// CTM from the foreignObject's parent coordinate system to the nearest
    /// viewport — Chrome's `foreignObject.parentNode.getCTM()`. Row-major
    /// `SVGMatrix` form (`(x, y) -> (a*x + c*y + e, b*x + d*y + f)`).
    pub ctm: [f64; 6],
}

/// Collect every live `<foreignObject>` element's geometry. A foreignObject
/// outside any `<svg>` viewport, or inside one whose chain declines, is left
/// unadmitted.
pub(super) fn collect(
    live: &LiveTree<'_>,
    capture: &LiveCapture,
    styled: &[StyledNode],
) -> BTreeMap<SourceId, SvgForeignObjectLayout> {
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
    out: &mut BTreeMap<SourceId, SvgForeignObjectLayout>,
) {
    for node in nodes {
        let StyledNode::Element(element) = node else {
            continue;
        };
        if let Some(handle) = element.source {
            if is_foreign_object(live, handle) {
                if let Some(layout) = admit(live, element, ancestors) {
                    out.insert(source_id(capture.document, handle), layout);
                }
            }
        }
        ancestors.push(element);
        walk(live, capture, &element.children, ancestors, out);
        ancestors.pop();
    }
}

fn admit(
    live: &LiveTree<'_>,
    element: &StyledElement,
    ancestors: &[&StyledElement],
) -> Option<SvgForeignObjectLayout> {
    let svg_index = ancestor_svg_index(live, ancestors)?;
    let ctm = compose_parent_ctm(live, &ancestors[svg_index..])?;
    let x = length_attribute(element, "x");
    let y = length_attribute(element, "y");
    let width = length_attribute(element, "width");
    let height = length_attribute(element, "height");
    Some(SvgForeignObjectLayout {
        x,
        y,
        width,
        height,
        ctm,
    })
}

fn is_foreign_object(live: &LiveTree<'_>, handle: Handle) -> bool {
    live.tree.namespace_uri(handle) == Some(SVG_NAMESPACE)
        && live.tree.local_name(handle) == Some("foreignObject")
}

/// The first ancestor `<svg>` (searched from the deepest ancestor upward):
/// the start of the parent chain that composes into the CTM.
fn ancestor_svg_index(live: &LiveTree<'_>, ancestors: &[&StyledElement]) -> Option<usize> {
    ancestors
        .iter()
        .enumerate()
        .rev()
        .find_map(|(index, ancestor)| {
            let handle = ancestor.source?;
            (live.tree.namespace_uri(handle) == Some(SVG_NAMESPACE)
                && live.tree.local_name(handle) == Some("svg"))
            .then_some(index)
        })
}

/// Compose the parent CTM over `chain`, which is the slice from the nearest
/// ancestor `<svg>` (inclusive) down to the foreignObject's direct parent
/// (inclusive). Declines on an unparseable SVG `transform` attribute, a
/// nested `<svg>` whose `width` / `height` / `x` / `y` cannot parse, or on
/// any outermost `<svg>` missing its stamped layout box.
fn compose_parent_ctm(live: &LiveTree<'_>, chain: &[&StyledElement]) -> Option<Matrix> {
    if chain.is_empty() || chain.len() > MAX_DEPTH {
        return None;
    }
    let mut result = IDENTITY;
    for (index, step) in chain.iter().enumerate() {
        let is_outermost = index == 0;
        result = apply_step(live, step, is_outermost, result)?;
    }
    result
        .iter()
        .all(|value| value.is_finite())
        .then_some(result)
}

fn apply_step(
    live: &LiveTree<'_>,
    step: &StyledElement,
    is_outermost: bool,
    result: Matrix,
) -> Option<Matrix> {
    let handle = step.source?;
    let is_svg = live.tree.namespace_uri(handle) == Some(SVG_NAMESPACE)
        && live.tree.local_name(handle) == Some("svg");
    let result = if is_svg {
        apply_svg_viewport(step, is_outermost, result)?
    } else {
        result
    };
    apply_transform_attribute(step, result)
}

fn apply_svg_viewport(step: &StyledElement, is_outermost: bool, result: Matrix) -> Option<Matrix> {
    // The chain's outermost entry (the nearest ancestor `<svg>`) acts as the
    // viewport. Prefer the embedder's stamped layout box; fall back to the
    // `<svg>`'s own `width` / `height` attributes so a nested ancestor
    // `<svg>` (not the document root) still composes.
    let outer_box = if is_outermost {
        let box_ = outer_viewport_box(step).or_else(|| nested_viewport_box(step))?;
        Some(box_)
    } else {
        None
    };
    let viewport = svg_viewport_matrix(step, outer_box)?;
    Some(multiply(result, viewport))
}

fn apply_transform_attribute(step: &StyledElement, result: Matrix) -> Option<Matrix> {
    let Some(raw) = attribute(step, "transform") else {
        return Some(result);
    };
    let parsed = parse_svg_transform_list(raw)?;
    Some(multiply(result, parsed))
}

/// A nested `<svg>`'s own viewport rect built from its `width` / `height`
/// attributes (with `x = y = 0` — the nested `x` / `y` enter the viewport
/// matrix's translate column, not its content box). Used as a fallback for
/// the chain's outermost entry when the embedder has not stamped
/// `--turbo-dom-svg-outer-used-box`, so a chain rooted at a nested `<svg>`
/// still composes.
fn nested_viewport_box(element: &StyledElement) -> Option<[f64; 4]> {
    let width = parse_length_attribute(element, "width")?;
    let height = parse_length_attribute(element, "height")?;
    Some([0.0, 0.0, width, height])
}

/// The outermost `<svg>`'s used layout box (the embedder stamps it into the
/// element's computed style as the `--turbo-dom-svg-outer-used-box` custom
/// property).
fn outer_viewport_box(element: &StyledElement) -> Option<[f64; 4]> {
    let raw = element.style.get("--turbo-dom-svg-outer-used-box")?;
    let parts: Vec<f64> = raw
        .split_whitespace()
        .map(|part| part.parse::<f64>().ok().filter(|v| v.is_finite()))
        .collect::<Option<Vec<_>>>()?;
    (parts.len() == 4).then_some([parts[0], parts[1], parts[2], parts[3]])
}

/// Compose an `<svg>`'s own viewport matrix (viewBox mapping plus the nested
/// x/y offset). Mirrors Chrome's inner viewport mapping.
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
    let (sx, sy, tx, ty) = aspect_fit(
        width,
        height,
        bw,
        bh,
        x,
        y,
        parse_preserve_aspect_ratio(attribute(element, "preserveAspectRatio")),
    );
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

/// The `align` component of a parsed `preserveAspectRatio`.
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
            Align::XY(x, _) => x.offset(span),
        }
    }

    fn dy(self, span: f64) -> f64 {
        match self {
            Align::None => 0.0,
            Align::XY(_, y) => y.offset(span),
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

fn parse_preserve_aspect_ratio(raw: Option<&str>) -> (Align, Scale) {
    let Some(raw) = raw else {
        return (Align::XY(Axis::Mid, Axis::Mid), Scale::Meet);
    };
    let mut parts = raw.split_ascii_whitespace();
    let Some(align_token) = parts.next() else {
        return (Align::XY(Axis::Mid, Axis::Mid), Scale::Meet);
    };
    let scale = match parts.next() {
        Some("slice") => Scale::Slice,
        _ => Scale::Meet,
    };
    if align_token.eq_ignore_ascii_case("none") {
        return (Align::None, scale);
    }
    let Some(stripped) = align_token
        .strip_prefix('x')
        .and_then(|s| s.find('Y').map(|i| (&s[..i], &s[i + 1..])))
    else {
        return (Align::XY(Axis::Mid, Axis::Mid), scale);
    };
    let (x_letters, y_letters) = stripped;
    let align = match (axis_from_letters(x_letters), axis_from_letters(y_letters)) {
        (Some(xa), Some(ya)) => Align::XY(xa, ya),
        _ => Align::XY(Axis::Mid, Axis::Mid),
    };
    (align, scale)
}

fn axis_from_letters(letters: &str) -> Option<Axis> {
    match letters {
        "Min" => Some(Axis::Min),
        "Mid" => Some(Axis::Mid),
        "Max" => Some(Axis::Max),
        _ => None,
    }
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

fn attribute<'a>(element: &'a StyledElement, name: &str) -> Option<&'a str> {
    element
        .attrs
        .iter()
        .find(|attr| attr.name == name)
        .map(|attr| attr.value.as_str())
}

/// Parse a bare SVG length attribute as a finite number: digits, optional
/// sign, optional fractional part, optional exponent. Trailing units decline.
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

/// Parse a bare SVG length attribute as a finite number, reporting `0` for
/// absent / malformed values. Used for the foreignObject's own
/// `x` / `y` / `width` / `height`, which Chrome's `baseVal.value` reads as
/// zero on any parse failure.
fn length_attribute(element: &StyledElement, name: &str) -> f64 {
    let Some(attr) = element.attrs.iter().find(|attr| attr.name == name) else {
        return 0.0;
    };
    let trimmed = attr.value.trim();
    if trimmed.is_empty() {
        return 0.0;
    }
    trimmed
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
}

// ---------------------------------------------------------------------------
// Test-support: pure-function parent-CTM compose over a chain descriptor.
// Used by the crate's integration test against the Chrome 158 fixture, so it
// can reconstruct the compose without going through the full snapshot
// pipeline. The admission rules match [`admit`] above byte-exact.
// ---------------------------------------------------------------------------

/// One ancestor of a foreignObject's parent chain, outermost first. The
/// chain's first entry MUST be the ancestor `<svg>` viewport (that is where
/// Chrome's CTM composition starts); non-viewport elements between it and
/// the foreignObject's direct parent follow in source order.
#[derive(Clone, Debug, PartialEq)]
pub struct ForeignObjectParentStep<'a> {
    /// SVG local name (`"svg"`, `"g"`, `"a"`, ...).
    pub local_name: &'a str,
    /// SVG attributes read by the compose: `viewBox`, `preserveAspectRatio`,
    /// `transform`, `x`, `y`, `width`, `height`. Others are ignored. The
    /// slice reports the DOM's own attribute order.
    pub attrs: &'a [(&'a str, &'a str)],
    /// The outermost entry's layout rect (`x`, `y`, `width`, `height`) in CSS
    /// pixels. `None` on non-root entries. If the outermost is a nested-size
    /// `<svg>` with `width` / `height` attributes, pass `None` here too and
    /// the compose reads the attributes.
    pub outer_used_box: Option<[f64; 4]>,
}

/// Pure parent-CTM compose for test harnesses: builds synthetic styled
/// elements in-place and runs the same admission as [`admit`]. The chain is
/// outermost-first and must start with an `<svg>` ancestor (as [`admit`]
/// does); an empty chain or a chain whose first entry is not `<svg>`
/// declines.
#[must_use]
pub fn compose_parent_ctm_from_spec(chain: &[ForeignObjectParentStep<'_>]) -> Option<[f64; 6]> {
    if chain.is_empty() || chain.len() > MAX_DEPTH {
        return None;
    }
    if chain[0].local_name != "svg" {
        return None;
    }
    let mut result = IDENTITY;
    for (index, step) in chain.iter().enumerate() {
        result = apply_spec_step(step, index == 0, result)?;
    }
    result
        .iter()
        .all(|value| value.is_finite())
        .then_some(result)
}

fn apply_spec_step(
    step: &ForeignObjectParentStep<'_>,
    is_outermost: bool,
    result: Matrix,
) -> Option<Matrix> {
    let is_svg = step.local_name == "svg";
    let result = if is_svg {
        apply_svg_viewport_from_spec(step, is_outermost, result)?
    } else {
        result
    };
    apply_spec_transform_attribute(step, result)
}

fn apply_svg_viewport_from_spec(
    step: &ForeignObjectParentStep<'_>,
    is_outermost: bool,
    result: Matrix,
) -> Option<Matrix> {
    let outer_box = if is_outermost {
        Some(resolve_outer_box_from_spec(step)?)
    } else {
        None
    };
    let viewport = svg_viewport_matrix_from_spec(step, outer_box)?;
    Some(multiply(result, viewport))
}

fn apply_spec_transform_attribute(
    step: &ForeignObjectParentStep<'_>,
    result: Matrix,
) -> Option<Matrix> {
    let Some(raw) = spec_attribute(step, "transform") else {
        return Some(result);
    };
    let parsed = parse_svg_transform_list(raw)?;
    Some(multiply(result, parsed))
}

fn resolve_outer_box_from_spec(step: &ForeignObjectParentStep<'_>) -> Option<[f64; 4]> {
    if let Some(box_) = step.outer_used_box {
        return Some(box_);
    }
    // Fall back to width / height attributes, with x / y = 0, so a test case
    // can describe an outer <svg width=... height=...> without restating the
    // layout box.
    let width = spec_length(step, "width")?;
    let height = spec_length(step, "height")?;
    Some([0.0, 0.0, width, height])
}

fn svg_viewport_matrix_from_spec(
    step: &ForeignObjectParentStep<'_>,
    outer_box: Option<[f64; 4]>,
) -> Option<Matrix> {
    let nested = outer_box.is_none();
    let (x, y) = spec_viewport_origin(step, nested)?;
    let (width, height) = spec_viewport_size(step, nested, outer_box)?;
    let Some(view_box) = parse_view_box(spec_attribute(step, "viewBox")) else {
        return Some([1.0, 0.0, 0.0, 1.0, x, y]);
    };
    let (bx, by, bw, bh) = view_box;
    if bw <= 0.0 || bh <= 0.0 || width <= 0.0 || height <= 0.0 {
        return Some([1.0, 0.0, 0.0, 1.0, x, y]);
    }
    let (sx, sy, tx, ty) = aspect_fit(
        width,
        height,
        bw,
        bh,
        x,
        y,
        parse_preserve_aspect_ratio(spec_attribute(step, "preserveAspectRatio")),
    );
    Some([sx, 0.0, 0.0, sy, tx - bx * sx, ty - by * sy])
}

fn spec_viewport_origin(step: &ForeignObjectParentStep<'_>, nested: bool) -> Option<(f64, f64)> {
    if nested {
        Some((spec_length(step, "x")?, spec_length(step, "y")?))
    } else {
        Some((0.0, 0.0))
    }
}

fn spec_viewport_size(
    step: &ForeignObjectParentStep<'_>,
    nested: bool,
    outer_box: Option<[f64; 4]>,
) -> Option<(f64, f64)> {
    if nested {
        Some((spec_length(step, "width")?, spec_length(step, "height")?))
    } else {
        let [_bx, _by, w, h] = outer_box?;
        Some((w, h))
    }
}

fn spec_attribute<'a>(step: &ForeignObjectParentStep<'a>, name: &str) -> Option<&'a str> {
    step.attrs
        .iter()
        .find(|(attr_name, _)| *attr_name == name)
        .map(|(_, value)| *value)
}

fn spec_length(step: &ForeignObjectParentStep<'_>, name: &str) -> Option<f64> {
    let Some(raw) = spec_attribute(step, name) else {
        return Some(0.0);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Some(0.0);
    }
    let value: f64 = trimmed.parse().ok()?;
    value.is_finite().then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_chain_declines() {
        assert_eq!(compose_parent_ctm_from_spec(&[]), None);
    }

    #[test]
    fn non_svg_outermost_declines() {
        assert_eq!(
            compose_parent_ctm_from_spec(&[ForeignObjectParentStep {
                local_name: "g",
                attrs: &[],
                outer_used_box: None,
            }]),
            None,
        );
    }

    #[test]
    fn plain_outer_svg_is_identity() {
        let got = compose_parent_ctm_from_spec(&[ForeignObjectParentStep {
            local_name: "svg",
            attrs: &[("width", "400"), ("height", "300")],
            outer_used_box: None,
        }]);
        assert_eq!(got, Some(IDENTITY));
    }

    #[test]
    fn viewbox_scales_outer_svg_by_box_ratio_meet() {
        let got = compose_parent_ctm_from_spec(&[ForeignObjectParentStep {
            local_name: "svg",
            attrs: &[
                ("width", "200"),
                ("height", "100"),
                ("viewBox", "0 0 100 50"),
            ],
            outer_used_box: None,
        }])
        .unwrap();
        assert_eq!(got, [2.0, 0.0, 0.0, 2.0, 0.0, 0.0]);
    }

    #[test]
    fn ancestor_g_transform_composes() {
        let got = compose_parent_ctm_from_spec(&[
            ForeignObjectParentStep {
                local_name: "svg",
                attrs: &[("width", "400"), ("height", "300")],
                outer_used_box: None,
            },
            ForeignObjectParentStep {
                local_name: "g",
                attrs: &[("transform", "translate(5 7)")],
                outer_used_box: None,
            },
        ])
        .unwrap();
        assert_eq!(got, [1.0, 0.0, 0.0, 1.0, 5.0, 7.0]);
    }

    #[test]
    fn length_attribute_reports_zero_on_missing_or_malformed() {
        use crate::style::ComputedStyle;
        use crate::tag::{Attr, Tag};
        let el = StyledElement {
            tag: Tag::Html("foreignObject".into()),
            attrs: vec![
                Attr {
                    name: "x".into(),
                    value: "garbage".into(),
                },
                Attr {
                    name: "y".into(),
                    value: "10px".into(),
                },
                Attr {
                    name: "width".into(),
                    value: String::new(),
                },
            ],
            style: ComputedStyle::default(),
            children: Vec::new(),
            source: None,
        };
        assert_eq!(length_attribute(&el, "x"), 0.0);
        assert_eq!(length_attribute(&el, "y"), 0.0);
        assert_eq!(length_attribute(&el, "width"), 0.0);
        assert_eq!(length_attribute(&el, "height"), 0.0);
    }
}
