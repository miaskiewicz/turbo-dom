//! Chrome 158's resolved `<filter>` element plus its primitive chain
//! ([turbo-dom#667]). An admitted filter is a [`SvgFilterPass`]: the
//! filter region (`x`/`y`/`width`/`height`), its `filterUnits` and
//! `primitiveUnits`, and the ordered list of narrow primitives this
//! engine understands (feGaussianBlur, feOffset, feColorMatrix,
//! feComponentTransfer, feMerge, feFlood, feComposite, feBlend,
//! feImage).
//!
//! The admission is deliberately narrow: primitives that need ancestor
//! chain state (`feConvolveMatrix`), lighting (`feDiffuseLighting`,
//! `feSpecularLighting`), pixel-domain warps (`feDisplacementMap`,
//! `feMorphology`) and procedural noise (`feTurbulence`) are rejected
//! with a typed reason ([`FilterPassRejection`]). A single rejected
//! primitive declines the whole chain; its reason is recorded on the
//! element through [`LayoutSnapshot::svg_filter_pass_rejection`] so a
//! caller can see why `svg_filter_pass` returned `None` and fall back
//! to its own stub.
//!
//! [turbo-dom#667]: https://github.com/miaskiewicz/turbo-dom/issues/667
//! [`LayoutSnapshot::svg_filter_pass_rejection`]: crate::layout_snapshot::LayoutSnapshot::svg_filter_pass_rejection

use std::collections::BTreeMap;

use turbo_dom::Handle;

use super::{source_id, LiveCapture, LiveTree};
use crate::layout_snapshot::SourceId;
use crate::{StyledElement, StyledNode};

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// A `<filter>` the engine understands: its filter region, unit systems and
/// its ordered primitive chain. An embedder composes the pass against its
/// own paint target; this module only resolves the chain into typed data.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgFilterPass {
    pub filter_units: FilterUnits,
    pub primitive_units: FilterUnits,
    pub region: FilterRegion,
    pub primitives: Vec<FilterPrimitive>,
}

/// The two Chrome-recognised unit spaces for a filter's region and its
/// primitive coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterUnits {
    UserSpaceOnUse,
    ObjectBoundingBox,
}

/// The authored filter region. Each side is `None` when the attribute is
/// absent; the component carries the authored kind (a plain SVG length or a
/// percentage) so the caller composes it against the referencing element.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilterRegion {
    pub x: Option<FilterLength>,
    pub y: Option<FilterLength>,
    pub width: Option<FilterLength>,
    pub height: Option<FilterLength>,
}

/// A number or a percentage from the filter attribute grammar. The
/// percentage form is kept verbatim so a `userSpaceOnUse` region and an
/// `objectBoundingBox` region are composed in their own spaces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FilterLength {
    Number(f64),
    Percentage(f64),
}

/// A primitive's named input slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterInput {
    SourceGraphic,
    SourceAlpha,
    BackgroundImage,
    BackgroundAlpha,
    FillPaint,
    StrokePaint,
    /// Another primitive's `result`.
    Named(String),
}

/// One primitive in a resolved chain. Each variant carries the attributes
/// turbo-dom-layout composes against; defaults (`in` -> previous primitive,
/// numeric defaults, etc.) are resolved here so the caller consumes a
/// normalised chain.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterPrimitive {
    GaussianBlur {
        input: FilterInput,
        std_deviation_x: f64,
        std_deviation_y: f64,
        result: Option<String>,
    },
    Offset {
        input: FilterInput,
        dx: f64,
        dy: f64,
        result: Option<String>,
    },
    ColorMatrix {
        input: FilterInput,
        kind: ColorMatrixKind,
        values: Vec<f64>,
        result: Option<String>,
    },
    ComponentTransfer {
        input: FilterInput,
        funcs: [TransferFunc; 4],
        result: Option<String>,
    },
    Merge {
        nodes: Vec<FilterInput>,
        result: Option<String>,
    },
    Flood {
        color: String,
        opacity: f64,
        result: Option<String>,
    },
    Composite {
        input: FilterInput,
        input2: FilterInput,
        operator: CompositeOperator,
        k1: f64,
        k2: f64,
        k3: f64,
        k4: f64,
        result: Option<String>,
    },
    Blend {
        input: FilterInput,
        input2: FilterInput,
        mode: String,
        result: Option<String>,
    },
    Image {
        href: String,
        preserve_aspect_ratio: String,
        result: Option<String>,
    },
}

/// The `feColorMatrix` `type` values Chrome admits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMatrixKind {
    Matrix,
    Saturate,
    HueRotate,
    LuminanceToAlpha,
}

/// The `feComposite` `operator` values Chrome admits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompositeOperator {
    Over,
    In,
    Out,
    Atop,
    Xor,
    Arithmetic,
    Lighter,
}

/// One channel's component-transfer function. The RGBA order of
/// [`FilterPrimitive::ComponentTransfer`] is `[R, G, B, A]`, mirroring
/// Chrome's slot order.
#[derive(Debug, Clone, PartialEq)]
pub enum TransferFunc {
    Identity,
    Table {
        values: Vec<f64>,
    },
    Discrete {
        values: Vec<f64>,
    },
    Linear {
        slope: f64,
        intercept: f64,
    },
    Gamma {
        amplitude: f64,
        exponent: f64,
        offset: f64,
    },
}

/// Why admission declined. Each rejected primitive has its own variant so
/// an embedder can route them separately.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FilterPassRejection {
    #[error("feConvolveMatrix is not supported by the native filter pass")]
    ConvolveMatrix,
    #[error("feDiffuseLighting is not supported by the native filter pass")]
    DiffuseLighting,
    #[error("feSpecularLighting is not supported by the native filter pass")]
    SpecularLighting,
    #[error("feDisplacementMap is not supported by the native filter pass")]
    DisplacementMap,
    #[error("feMorphology is not supported by the native filter pass")]
    Morphology,
    #[error("feTurbulence is not supported by the native filter pass")]
    Turbulence,
    #[error("filter primitive is not recognised by the native filter pass")]
    UnknownPrimitive,
    #[error("filter primitive has an unsupported attribute value")]
    UnsupportedAttribute,
}

/// Admissions and rejections collected from the live styled forest.
#[derive(Debug, Default)]
pub(super) struct FilterPasses {
    pub admitted: BTreeMap<SourceId, SvgFilterPass>,
    pub rejected: BTreeMap<SourceId, FilterPassRejection>,
}

/// Walk the live styled forest and admit every `<filter>` element whose
/// primitive chain the engine understands. A chain carrying a rejected
/// primitive records its reason in [`FilterPasses::rejected`] so the
/// caller can report it — `admitted` stays absent for that element.
pub(super) fn collect(
    live: &LiveTree<'_>,
    capture: &LiveCapture,
    styled: &[StyledNode],
) -> FilterPasses {
    let mut out = FilterPasses::default();
    walk(live, capture, styled, &mut out);
    out
}

fn walk(live: &LiveTree<'_>, capture: &LiveCapture, nodes: &[StyledNode], out: &mut FilterPasses) {
    for node in nodes {
        let StyledNode::Element(element) = node else {
            continue;
        };
        if let Some(handle) = element.source {
            if is_svg_filter(live, handle) {
                let id = source_id(capture.document, handle);
                match resolve_filter(element) {
                    Ok(pass) => {
                        out.admitted.insert(id, pass);
                    }
                    Err(reason) => {
                        out.rejected.insert(id, reason);
                    }
                }
            }
        }
        walk(live, capture, &element.children, out);
    }
}

fn is_svg_filter(live: &LiveTree<'_>, handle: Handle) -> bool {
    live.tree.namespace_uri(handle) == Some(SVG_NAMESPACE)
        && live.tree.local_name(handle) == Some("filter")
}

fn resolve_filter(element: &StyledElement) -> Result<SvgFilterPass, FilterPassRejection> {
    let filter_units = read_units(
        attribute(element, "filterUnits"),
        FilterUnits::ObjectBoundingBox,
    );
    let primitive_units = read_units(
        attribute(element, "primitiveUnits"),
        FilterUnits::UserSpaceOnUse,
    );
    let region = FilterRegion {
        x: attribute(element, "x").and_then(parse_filter_length),
        y: attribute(element, "y").and_then(parse_filter_length),
        width: attribute(element, "width").and_then(parse_filter_length),
        height: attribute(element, "height").and_then(parse_filter_length),
    };
    let mut primitives = Vec::with_capacity(element.children.len());
    let mut previous_result: Option<String> = None;
    for child in &element.children {
        let StyledNode::Element(child) = child else {
            continue;
        };
        let primitive = resolve_primitive(child, previous_result.as_deref())?;
        previous_result = primitive_result(&primitive).map(str::to_owned);
        primitives.push(primitive);
    }
    Ok(SvgFilterPass {
        filter_units,
        primitive_units,
        region,
        primitives,
    })
}

fn resolve_primitive(
    element: &StyledElement,
    previous_result: Option<&str>,
) -> Result<FilterPrimitive, FilterPassRejection> {
    let tag = local_name(element).ok_or(FilterPassRejection::UnknownPrimitive)?;
    match tag {
        "feConvolveMatrix" => Err(FilterPassRejection::ConvolveMatrix),
        "feDiffuseLighting" => Err(FilterPassRejection::DiffuseLighting),
        "feSpecularLighting" => Err(FilterPassRejection::SpecularLighting),
        "feDisplacementMap" => Err(FilterPassRejection::DisplacementMap),
        "feMorphology" => Err(FilterPassRejection::Morphology),
        "feTurbulence" => Err(FilterPassRejection::Turbulence),
        "feGaussianBlur" => resolve_gaussian_blur(element, previous_result),
        "feOffset" => resolve_offset(element, previous_result),
        "feColorMatrix" => resolve_color_matrix(element, previous_result),
        "feComponentTransfer" => resolve_component_transfer(element, previous_result),
        "feMerge" => resolve_merge(element),
        "feFlood" => resolve_flood(element),
        "feComposite" => resolve_composite(element, previous_result),
        "feBlend" => resolve_blend(element, previous_result),
        "feImage" => resolve_image(element),
        _ => Err(FilterPassRejection::UnknownPrimitive),
    }
}

fn resolve_gaussian_blur(
    element: &StyledElement,
    previous_result: Option<&str>,
) -> Result<FilterPrimitive, FilterPassRejection> {
    let input = input_or_default(attribute(element, "in"), previous_result);
    let (std_deviation_x, std_deviation_y) =
        parse_std_deviation(attribute(element, "stdDeviation"))
            .ok_or(FilterPassRejection::UnsupportedAttribute)?;
    Ok(FilterPrimitive::GaussianBlur {
        input,
        std_deviation_x,
        std_deviation_y,
        result: attribute(element, "result").map(str::to_owned),
    })
}

fn resolve_offset(
    element: &StyledElement,
    previous_result: Option<&str>,
) -> Result<FilterPrimitive, FilterPassRejection> {
    let input = input_or_default(attribute(element, "in"), previous_result);
    let dx = parse_number_default(attribute(element, "dx"), 0.0)?;
    let dy = parse_number_default(attribute(element, "dy"), 0.0)?;
    Ok(FilterPrimitive::Offset {
        input,
        dx,
        dy,
        result: attribute(element, "result").map(str::to_owned),
    })
}

fn resolve_color_matrix(
    element: &StyledElement,
    previous_result: Option<&str>,
) -> Result<FilterPrimitive, FilterPassRejection> {
    let input = input_or_default(attribute(element, "in"), previous_result);
    let kind = match attribute(element, "type").unwrap_or("matrix") {
        "matrix" => ColorMatrixKind::Matrix,
        "saturate" => ColorMatrixKind::Saturate,
        "hueRotate" => ColorMatrixKind::HueRotate,
        "luminanceToAlpha" => ColorMatrixKind::LuminanceToAlpha,
        _ => return Err(FilterPassRejection::UnsupportedAttribute),
    };
    let raw_values = attribute(element, "values").unwrap_or("");
    let values = parse_number_list(raw_values);
    Ok(FilterPrimitive::ColorMatrix {
        input,
        kind,
        values,
        result: attribute(element, "result").map(str::to_owned),
    })
}

fn resolve_component_transfer(
    element: &StyledElement,
    previous_result: Option<&str>,
) -> Result<FilterPrimitive, FilterPassRejection> {
    let input = input_or_default(attribute(element, "in"), previous_result);
    let mut funcs = [
        TransferFunc::Identity,
        TransferFunc::Identity,
        TransferFunc::Identity,
        TransferFunc::Identity,
    ];
    for child in &element.children {
        let StyledNode::Element(child) = child else {
            continue;
        };
        let slot = match local_name(child) {
            Some("feFuncR") => 0,
            Some("feFuncG") => 1,
            Some("feFuncB") => 2,
            Some("feFuncA") => 3,
            _ => continue,
        };
        funcs[slot] = transfer_func(child)?;
    }
    Ok(FilterPrimitive::ComponentTransfer {
        input,
        funcs,
        result: attribute(element, "result").map(str::to_owned),
    })
}

fn transfer_func(element: &StyledElement) -> Result<TransferFunc, FilterPassRejection> {
    match attribute(element, "type").unwrap_or("identity") {
        "identity" => Ok(TransferFunc::Identity),
        "table" => Ok(TransferFunc::Table {
            values: parse_number_list(attribute(element, "tableValues").unwrap_or("")),
        }),
        "discrete" => Ok(TransferFunc::Discrete {
            values: parse_number_list(attribute(element, "tableValues").unwrap_or("")),
        }),
        "linear" => Ok(TransferFunc::Linear {
            slope: parse_number_default(attribute(element, "slope"), 1.0)?,
            intercept: parse_number_default(attribute(element, "intercept"), 0.0)?,
        }),
        "gamma" => Ok(TransferFunc::Gamma {
            amplitude: parse_number_default(attribute(element, "amplitude"), 1.0)?,
            exponent: parse_number_default(attribute(element, "exponent"), 1.0)?,
            offset: parse_number_default(attribute(element, "offset"), 0.0)?,
        }),
        _ => Err(FilterPassRejection::UnsupportedAttribute),
    }
}

fn resolve_merge(element: &StyledElement) -> Result<FilterPrimitive, FilterPassRejection> {
    let mut nodes = Vec::new();
    for child in &element.children {
        let StyledNode::Element(child) = child else {
            continue;
        };
        if local_name(child) != Some("feMergeNode") {
            continue;
        }
        let raw = attribute(child, "in").ok_or(FilterPassRejection::UnsupportedAttribute)?;
        nodes.push(parse_input(raw));
    }
    Ok(FilterPrimitive::Merge {
        nodes,
        result: attribute(element, "result").map(str::to_owned),
    })
}

fn resolve_flood(element: &StyledElement) -> Result<FilterPrimitive, FilterPassRejection> {
    let color = attribute(element, "flood-color")
        .unwrap_or("black")
        .to_owned();
    let opacity = parse_number_default(attribute(element, "flood-opacity"), 1.0)?;
    Ok(FilterPrimitive::Flood {
        color,
        opacity,
        result: attribute(element, "result").map(str::to_owned),
    })
}

fn resolve_composite(
    element: &StyledElement,
    previous_result: Option<&str>,
) -> Result<FilterPrimitive, FilterPassRejection> {
    let input = input_or_default(attribute(element, "in"), previous_result);
    let input2_raw = attribute(element, "in2").ok_or(FilterPassRejection::UnsupportedAttribute)?;
    let input2 = parse_input(input2_raw);
    let operator = match attribute(element, "operator").unwrap_or("over") {
        "over" => CompositeOperator::Over,
        "in" => CompositeOperator::In,
        "out" => CompositeOperator::Out,
        "atop" => CompositeOperator::Atop,
        "xor" => CompositeOperator::Xor,
        "arithmetic" => CompositeOperator::Arithmetic,
        "lighter" => CompositeOperator::Lighter,
        _ => return Err(FilterPassRejection::UnsupportedAttribute),
    };
    Ok(FilterPrimitive::Composite {
        input,
        input2,
        operator,
        k1: parse_number_default(attribute(element, "k1"), 0.0)?,
        k2: parse_number_default(attribute(element, "k2"), 0.0)?,
        k3: parse_number_default(attribute(element, "k3"), 0.0)?,
        k4: parse_number_default(attribute(element, "k4"), 0.0)?,
        result: attribute(element, "result").map(str::to_owned),
    })
}

fn resolve_blend(
    element: &StyledElement,
    previous_result: Option<&str>,
) -> Result<FilterPrimitive, FilterPassRejection> {
    let input = input_or_default(attribute(element, "in"), previous_result);
    let input2_raw = attribute(element, "in2").ok_or(FilterPassRejection::UnsupportedAttribute)?;
    let input2 = parse_input(input2_raw);
    let mode = attribute(element, "mode").unwrap_or("normal").to_owned();
    Ok(FilterPrimitive::Blend {
        input,
        input2,
        mode,
        result: attribute(element, "result").map(str::to_owned),
    })
}

fn resolve_image(element: &StyledElement) -> Result<FilterPrimitive, FilterPassRejection> {
    let href = attribute(element, "href")
        .or_else(|| attribute(element, "xlink:href"))
        .ok_or(FilterPassRejection::UnsupportedAttribute)?
        .to_owned();
    let preserve_aspect_ratio = attribute(element, "preserveAspectRatio")
        .unwrap_or("xMidYMid meet")
        .to_owned();
    Ok(FilterPrimitive::Image {
        href,
        preserve_aspect_ratio,
        result: attribute(element, "result").map(str::to_owned),
    })
}

fn input_or_default(raw: Option<&str>, previous_result: Option<&str>) -> FilterInput {
    match raw {
        Some(value) => parse_input(value),
        None => match previous_result {
            Some(name) => FilterInput::Named(name.to_owned()),
            None => FilterInput::SourceGraphic,
        },
    }
}

/// Parse an `in` / `in2` / `feMergeNode in` value. Named slots match the
/// SVG Filter spec verbatim; any other identifier is a `result` back
/// reference.
#[must_use]
pub fn parse_input(raw: &str) -> FilterInput {
    match raw.trim() {
        "SourceGraphic" => FilterInput::SourceGraphic,
        "SourceAlpha" => FilterInput::SourceAlpha,
        "BackgroundImage" => FilterInput::BackgroundImage,
        "BackgroundAlpha" => FilterInput::BackgroundAlpha,
        "FillPaint" => FilterInput::FillPaint,
        "StrokePaint" => FilterInput::StrokePaint,
        other => FilterInput::Named(other.to_owned()),
    }
}

fn read_units(raw: Option<&str>, default: FilterUnits) -> FilterUnits {
    match raw {
        Some("userSpaceOnUse") => FilterUnits::UserSpaceOnUse,
        Some("objectBoundingBox") => FilterUnits::ObjectBoundingBox,
        _ => default,
    }
}

/// Parse an `x`/`y`/`width`/`height` filter-region component: a bare number
/// or a percentage. Any other form (named units, calc, etc.) declines
/// ([`None`]).
#[must_use]
pub fn parse_filter_length(raw: &str) -> Option<FilterLength> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(stripped) = trimmed.strip_suffix('%') {
        return stripped
            .trim()
            .parse::<f64>()
            .ok()
            .map(FilterLength::Percentage);
    }
    trimmed.parse::<f64>().ok().map(FilterLength::Number)
}

/// Parse an `stdDeviation` attribute — one or two numbers; one number
/// applies to both axes. Chrome's negative-value clamp lives at the caller
/// so the parsed values round-trip.
#[must_use]
pub fn parse_std_deviation(raw: Option<&str>) -> Option<(f64, f64)> {
    let raw = raw.unwrap_or("0");
    let parts = parse_number_list(raw);
    match parts.len() {
        0 => Some((0.0, 0.0)),
        1 => Some((parts[0], parts[0])),
        _ => Some((parts[0], parts[1])),
    }
}

fn parse_number_default(raw: Option<&str>, default: f64) -> Result<f64, FilterPassRejection> {
    match raw {
        None => Ok(default),
        Some(value) => value
            .trim()
            .parse::<f64>()
            .map_err(|_| FilterPassRejection::UnsupportedAttribute),
    }
}

fn parse_number_list(raw: &str) -> Vec<f64> {
    raw.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse::<f64>().ok())
        .collect()
}

fn primitive_result(primitive: &FilterPrimitive) -> Option<&str> {
    match primitive {
        FilterPrimitive::GaussianBlur { result, .. }
        | FilterPrimitive::Offset { result, .. }
        | FilterPrimitive::ColorMatrix { result, .. }
        | FilterPrimitive::ComponentTransfer { result, .. }
        | FilterPrimitive::Merge { result, .. }
        | FilterPrimitive::Flood { result, .. }
        | FilterPrimitive::Composite { result, .. }
        | FilterPrimitive::Blend { result, .. }
        | FilterPrimitive::Image { result, .. } => result.as_deref(),
    }
}

fn attribute<'a>(element: &'a StyledElement, name: &str) -> Option<&'a str> {
    element
        .attrs
        .iter()
        .find(|attr| attr.name == name)
        .map(|attr| attr.value.as_str())
}

fn local_name(element: &StyledElement) -> Option<&str> {
    match &element.tag {
        crate::Tag::Html(name) => Some(name.as_str()),
        crate::Tag::Marker(_) => None,
    }
}

/// Resolve one primitive from an already-built [`StyledElement`]. The
/// `previous_result` is the preceding primitive's `result` (or `None` for
/// the first). Exposed for tests and byte-exact Chrome parity.
#[cfg(any(test, feature = "test-support"))]
pub fn resolve_primitive_for_tests(
    element: &StyledElement,
    previous_result: Option<&str>,
) -> Result<FilterPrimitive, FilterPassRejection> {
    resolve_primitive(element, previous_result)
}

/// A bare [`StyledElement`] for tests: tag `Html("")`, no attrs, no
/// children, default `ComputedStyle`, no source.
#[cfg(any(test, feature = "test-support"))]
#[must_use]
pub fn empty_styled_element_for_tests() -> StyledElement {
    StyledElement {
        tag: crate::Tag::Html(String::new()),
        attrs: Vec::new(),
        style: crate::ComputedStyle::default(),
        children: Vec::new(),
        source: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_length_admits_number_and_percentage() {
        assert_eq!(parse_filter_length("12"), Some(FilterLength::Number(12.0)));
        assert_eq!(
            parse_filter_length(" -10 "),
            Some(FilterLength::Number(-10.0))
        );
        assert_eq!(
            parse_filter_length("120%"),
            Some(FilterLength::Percentage(120.0))
        );
        assert_eq!(
            parse_filter_length(" 0 % "),
            Some(FilterLength::Percentage(0.0))
        );
        assert_eq!(parse_filter_length(""), None);
        assert_eq!(parse_filter_length("12px"), None);
    }

    #[test]
    fn std_deviation_admits_one_or_two_numbers() {
        assert_eq!(parse_std_deviation(Some("3")), Some((3.0, 3.0)));
        assert_eq!(parse_std_deviation(Some("4 2")), Some((4.0, 2.0)));
        assert_eq!(parse_std_deviation(Some("1,2")), Some((1.0, 2.0)));
        assert_eq!(parse_std_deviation(None), Some((0.0, 0.0)));
    }

    #[test]
    fn input_names_match_spec_tokens() {
        assert_eq!(parse_input("SourceGraphic"), FilterInput::SourceGraphic);
        assert_eq!(parse_input("SourceAlpha"), FilterInput::SourceAlpha);
        assert_eq!(parse_input("BackgroundImage"), FilterInput::BackgroundImage);
        assert_eq!(parse_input("FillPaint"), FilterInput::FillPaint);
        assert_eq!(parse_input(" shadow "), FilterInput::Named("shadow".into()),);
    }
}
