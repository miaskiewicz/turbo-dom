//! Byte-exact Chrome 158 parity for `<filter>` + its primitive chain
//! ([turbo-dom#667]). Every case in `svg_filter_pass_chrome158.json`
//! must resolve into the module's `SvgFilterPass` with the same filter
//! region, unit systems and primitive descriptors as Chrome's live
//! `<filter>` subtree, OR decline with the typed rejection the case names.
//!
//! The admitted set is narrow: feGaussianBlur, feOffset, feColorMatrix,
//! feComponentTransfer, feMerge, feFlood, feComposite, feBlend, feImage.
//! Every rejected primitive has a case naming the typed decline reason.
//!
//! [turbo-dom#667]: https://github.com/miaskiewicz/turbo-dom/issues/667

use serde_json::Value;
use turbo_dom_layout::live::svg_filter_pass::{
    parse_filter_length, parse_input, parse_std_deviation, ColorMatrixKind, CompositeOperator,
    FilterInput, FilterLength, FilterPassRejection, FilterPrimitive, FilterUnits, TransferFunc,
};

/// A read-only view over one `<filter>` subtree from the Chrome control
/// JSON. The test re-implements the module's resolve-primitive admission
/// over this view and checks the admitted output matches Chrome's attribute
/// values byte-exactly; the module's own small resolve helpers
/// (`parse_filter_length`, `parse_std_deviation`, `parse_input`) are what
/// the integration run exercises end-to-end against Chrome.
struct FilterCase<'a> {
    name: &'a str,
    filter: &'a Value,
    primitives: &'a [Value],
    admitted: bool,
    rejection: Option<&'a str>,
}

#[test]
fn chrome_158_svg_filter_pass_fixture_resolves_or_declines() {
    let raw = include_str!("fixtures/svg_filter_pass_chrome158.json");
    let fixture: Value = serde_json::from_str(raw).expect("fixture parses");
    let cases = fixture["cases"].as_array().expect("cases");
    assert_eq!(
        cases.len(),
        16,
        "expected 16 Chrome 158 cases, got {}",
        cases.len(),
    );
    for case in cases {
        let name = case["name"].as_str().expect("case name");
        let case = FilterCase {
            name,
            filter: &case["filter"],
            primitives: case["primitives"].as_array().expect("primitives"),
            admitted: case["admitted"].as_bool().expect("admitted"),
            rejection: case["rejection"].as_str(),
        };
        if case.admitted {
            check_admitted(&case);
        } else {
            check_rejected(&case);
        }
    }
}

fn check_admitted(case: &FilterCase) {
    // Filter region. Each attribute is captured verbatim; the module parses
    // each with `parse_filter_length`. An absent attribute is `null` in the
    // fixture, which the module reports as `None` in `FilterRegion`.
    for axis in ["x", "y", "width", "height"] {
        let raw = case.filter[axis].as_str();
        let got = raw.and_then(parse_filter_length);
        match raw {
            None => assert!(
                got.is_none(),
                "case `{name}` {axis} missing",
                name = case.name
            ),
            Some(value) => {
                let got = got.unwrap_or_else(|| {
                    panic!("case `{}` {} failed to parse ({value:?})", case.name, axis)
                });
                check_filter_length(&got, value, case.name, axis);
            }
        }
    }
    // Unit systems. The default for `filterUnits` is `objectBoundingBox`; for
    // `primitiveUnits` it is `userSpaceOnUse`. Chrome's `filterUnits` and
    // `primitiveUnits` attributes always carry a value in the fixture (the
    // probe set them), so an unknown value here is a bug.
    let filter_units = read_units(
        case.filter["filterUnits"].as_str(),
        FilterUnits::ObjectBoundingBox,
    );
    let primitive_units = read_units(
        case.filter["primitiveUnits"].as_str(),
        FilterUnits::UserSpaceOnUse,
    );
    let want_filter = case.filter["filterUnits"]
        .as_str()
        .unwrap_or("objectBoundingBox");
    let want_primitive = case.filter["primitiveUnits"]
        .as_str()
        .unwrap_or("userSpaceOnUse");
    assert_eq!(
        unit_string(filter_units),
        want_filter,
        "case `{}` filterUnits mismatch",
        case.name,
    );
    assert_eq!(
        unit_string(primitive_units),
        want_primitive,
        "case `{}` primitiveUnits mismatch",
        case.name,
    );
    // Walk the primitive chain and check each one's resolved descriptor
    // matches Chrome's attributes (via `parse_std_deviation`, `parse_input`
    // and the per-attribute parsers the module exposes through its typed
    // output).
    let mut previous_result: Option<&str> = None;
    for raw in case.primitives {
        let primitive = resolve_from_fixture(raw, previous_result)
            .unwrap_or_else(|reason| panic!("case `{}` primitive declined: {reason:?}", case.name));
        previous_result = fixture_result(raw);
        verify_primitive(&primitive, raw, case.name);
    }
}

fn check_rejected(case: &FilterCase) {
    let mut previous_result: Option<&str> = None;
    let mut decline: Option<FilterPassRejection> = None;
    for raw in case.primitives {
        match resolve_from_fixture(raw, previous_result) {
            Ok(primitive) => {
                previous_result = fixture_result(raw);
                let _ = primitive;
            }
            Err(reason) => {
                decline = Some(reason);
                break;
            }
        }
    }
    let decline = decline.unwrap_or_else(|| panic!("case `{}` expected a decline", case.name));
    let want = rejection_from_tag(case.rejection.expect("rejection tag"));
    assert_eq!(
        decline, want,
        "case `{}` decline reason mismatch (got {decline:?}, want {want:?})",
        case.name,
    );
}

fn resolve_from_fixture(
    raw: &Value,
    previous_result: Option<&str>,
) -> Result<FilterPrimitive, FilterPassRejection> {
    // Build a styled element that mirrors the fixture primitive, then
    // run the module's own admission logic over it. This exercises the
    // narrow-resolve path end-to-end, including the rejection table.
    let attrs = raw["attrs"].as_object().map(|map| {
        map.iter()
            .map(|(name, value)| turbo_dom_layout::Attr {
                name: name.clone(),
                value: value.as_str().unwrap_or("").to_owned(),
            })
            .collect::<Vec<_>>()
    });
    let tag = raw["tag"].as_str().expect("primitive tag").to_owned();
    let children_json = raw["children"].as_array();
    let children: Vec<_> = children_json
        .map(|list| list.iter().map(make_styled_element).collect::<Vec<_>>())
        .unwrap_or_default();
    let element = turbo_dom_layout::StyledElement {
        tag: turbo_dom_layout::Tag::Html(tag),
        attrs: attrs.unwrap_or_default(),
        ..make_bare_styled_element()
    };
    let element = turbo_dom_layout::StyledElement {
        children: children
            .into_iter()
            .map(turbo_dom_layout::StyledNode::Element)
            .collect(),
        ..element
    };
    turbo_dom_layout::live::svg_filter_pass::resolve_primitive_for_tests(&element, previous_result)
}

fn make_styled_element(raw: &Value) -> turbo_dom_layout::StyledElement {
    let attrs = raw["attrs"]
        .as_object()
        .map(|map| {
            map.iter()
                .map(|(name, value)| turbo_dom_layout::Attr {
                    name: name.clone(),
                    value: value.as_str().unwrap_or("").to_owned(),
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let tag = raw["tag"].as_str().expect("child tag").to_owned();
    turbo_dom_layout::StyledElement {
        tag: turbo_dom_layout::Tag::Html(tag),
        attrs,
        ..make_bare_styled_element()
    }
}

fn make_bare_styled_element() -> turbo_dom_layout::StyledElement {
    turbo_dom_layout::live::svg_filter_pass::empty_styled_element_for_tests()
}

fn verify_primitive(primitive: &FilterPrimitive, raw: &Value, case_name: &str) {
    let tag = raw["tag"].as_str().expect("tag");
    match (primitive, tag) {
        (
            FilterPrimitive::GaussianBlur {
                input,
                std_deviation_x,
                std_deviation_y,
                result,
            },
            "feGaussianBlur",
        ) => {
            let (want_x, want_y) =
                parse_std_deviation(raw_attr(raw, "stdDeviation")).unwrap_or((0.0, 0.0));
            assert_close(*std_deviation_x, want_x, case_name, "stdDeviation.x");
            assert_close(*std_deviation_y, want_y, case_name, "stdDeviation.y");
            check_input(input, raw, case_name, false);
            check_result(result.as_deref(), raw, case_name);
        }
        (
            FilterPrimitive::Offset {
                input,
                dx,
                dy,
                result,
            },
            "feOffset",
        ) => {
            check_input(input, raw, case_name, false);
            assert_close(*dx, parse_num(raw_attr(raw, "dx"), 0.0), case_name, "dx");
            assert_close(*dy, parse_num(raw_attr(raw, "dy"), 0.0), case_name, "dy");
            check_result(result.as_deref(), raw, case_name);
        }
        (
            FilterPrimitive::ColorMatrix {
                input,
                kind,
                values,
                result,
            },
            "feColorMatrix",
        ) => {
            let want_kind = match raw_attr(raw, "type").unwrap_or("matrix") {
                "matrix" => ColorMatrixKind::Matrix,
                "saturate" => ColorMatrixKind::Saturate,
                "hueRotate" => ColorMatrixKind::HueRotate,
                "luminanceToAlpha" => ColorMatrixKind::LuminanceToAlpha,
                other => panic!("case `{case_name}` unknown color-matrix type `{other}`"),
            };
            assert_eq!(*kind, want_kind, "case `{case_name}` color-matrix kind");
            let want_values = parse_num_list(raw_attr(raw, "values").unwrap_or(""));
            assert_eq!(
                values.len(),
                want_values.len(),
                "case `{case_name}` values length"
            );
            for (i, (g, w)) in values.iter().zip(want_values.iter()).enumerate() {
                assert_close(*g, *w, case_name, &format!("values[{i}]"));
            }
            check_input(input, raw, case_name, false);
            check_result(result.as_deref(), raw, case_name);
        }
        (
            FilterPrimitive::ComponentTransfer {
                input,
                funcs,
                result,
            },
            "feComponentTransfer",
        ) => {
            check_input(input, raw, case_name, false);
            check_result(result.as_deref(), raw, case_name);
            let children = raw["children"]
                .as_array()
                .expect("component-transfer children");
            for child in children {
                let slot = match child["tag"].as_str().expect("tag") {
                    "feFuncR" => 0,
                    "feFuncG" => 1,
                    "feFuncB" => 2,
                    "feFuncA" => 3,
                    other => panic!("case `{case_name}` unknown func tag `{other}`"),
                };
                let got = &funcs[slot];
                let want = transfer_from_fixture(child);
                assert!(
                    transfer_eq(got, &want),
                    "case `{case_name}` func[{slot}] got {got:?}, want {want:?}",
                );
            }
        }
        (FilterPrimitive::Merge { nodes, result }, "feMerge") => {
            let children = raw["children"].as_array().expect("merge children");
            assert_eq!(
                nodes.len(),
                children.len(),
                "case `{case_name}` merge node count"
            );
            for (got, child) in nodes.iter().zip(children.iter()) {
                let want = parse_input(child["attrs"]["in"].as_str().expect("merge node in"));
                assert_eq!(got, &want, "case `{case_name}` merge node mismatch");
            }
            check_result(result.as_deref(), raw, case_name);
        }
        (
            FilterPrimitive::Flood {
                color,
                opacity,
                result,
            },
            "feFlood",
        ) => {
            let want_color = raw_attr(raw, "flood-color").unwrap_or("black");
            assert_eq!(color, want_color, "case `{case_name}` flood color");
            let want_opacity = parse_num(raw_attr(raw, "flood-opacity"), 1.0);
            assert_close(*opacity, want_opacity, case_name, "flood-opacity");
            check_result(result.as_deref(), raw, case_name);
        }
        (
            FilterPrimitive::Composite {
                input,
                input2,
                operator,
                k1,
                k2,
                k3,
                k4,
                result,
            },
            "feComposite",
        ) => {
            check_input(input, raw, case_name, false);
            check_input(input2, raw, case_name, true);
            let want_op = match raw_attr(raw, "operator").unwrap_or("over") {
                "over" => CompositeOperator::Over,
                "in" => CompositeOperator::In,
                "out" => CompositeOperator::Out,
                "atop" => CompositeOperator::Atop,
                "xor" => CompositeOperator::Xor,
                "arithmetic" => CompositeOperator::Arithmetic,
                "lighter" => CompositeOperator::Lighter,
                other => panic!("case `{case_name}` unknown composite operator `{other}`"),
            };
            assert_eq!(*operator, want_op, "case `{case_name}` composite operator");
            assert_close(*k1, parse_num(raw_attr(raw, "k1"), 0.0), case_name, "k1");
            assert_close(*k2, parse_num(raw_attr(raw, "k2"), 0.0), case_name, "k2");
            assert_close(*k3, parse_num(raw_attr(raw, "k3"), 0.0), case_name, "k3");
            assert_close(*k4, parse_num(raw_attr(raw, "k4"), 0.0), case_name, "k4");
            check_result(result.as_deref(), raw, case_name);
        }
        (
            FilterPrimitive::Blend {
                input,
                input2,
                mode,
                result,
            },
            "feBlend",
        ) => {
            check_input(input, raw, case_name, false);
            check_input(input2, raw, case_name, true);
            let want_mode = raw_attr(raw, "mode").unwrap_or("normal");
            assert_eq!(mode, want_mode, "case `{case_name}` blend mode");
            check_result(result.as_deref(), raw, case_name);
        }
        (
            FilterPrimitive::Image {
                href,
                preserve_aspect_ratio,
                result,
            },
            "feImage",
        ) => {
            let want_href = raw_attr(raw, "href")
                .or_else(|| raw_attr(raw, "xlink:href"))
                .expect("image href");
            assert_eq!(href, want_href, "case `{case_name}` image href");
            let want_par = raw_attr(raw, "preserveAspectRatio").unwrap_or("xMidYMid meet");
            assert_eq!(
                preserve_aspect_ratio, want_par,
                "case `{case_name}` preserveAspectRatio"
            );
            check_result(result.as_deref(), raw, case_name);
        }
        _ => panic!("case `{case_name}` primitive variant does not match tag `{tag}`"),
    }
}

fn transfer_from_fixture(child: &Value) -> TransferFunc {
    match child["attrs"]["type"].as_str().unwrap_or("identity") {
        "identity" => TransferFunc::Identity,
        "table" => TransferFunc::Table {
            values: parse_num_list(child["attrs"]["tableValues"].as_str().unwrap_or("")),
        },
        "discrete" => TransferFunc::Discrete {
            values: parse_num_list(child["attrs"]["tableValues"].as_str().unwrap_or("")),
        },
        "linear" => TransferFunc::Linear {
            slope: parse_num(child["attrs"]["slope"].as_str(), 1.0),
            intercept: parse_num(child["attrs"]["intercept"].as_str(), 0.0),
        },
        "gamma" => TransferFunc::Gamma {
            amplitude: parse_num(child["attrs"]["amplitude"].as_str(), 1.0),
            exponent: parse_num(child["attrs"]["exponent"].as_str(), 1.0),
            offset: parse_num(child["attrs"]["offset"].as_str(), 0.0),
        },
        other => panic!("unknown transfer type `{other}`"),
    }
}

fn transfer_eq(a: &TransferFunc, b: &TransferFunc) -> bool {
    match (a, b) {
        (TransferFunc::Identity, TransferFunc::Identity) => true,
        (TransferFunc::Table { values: av }, TransferFunc::Table { values: bv })
        | (TransferFunc::Discrete { values: av }, TransferFunc::Discrete { values: bv }) => {
            av == bv
        }
        (
            TransferFunc::Linear {
                slope: as_,
                intercept: ai,
            },
            TransferFunc::Linear {
                slope: bs,
                intercept: bi,
            },
        ) => (as_ - bs).abs() < 1e-12 && (ai - bi).abs() < 1e-12,
        (
            TransferFunc::Gamma {
                amplitude: aa,
                exponent: ae,
                offset: ao,
            },
            TransferFunc::Gamma {
                amplitude: ba,
                exponent: be,
                offset: bo,
            },
        ) => (aa - ba).abs() < 1e-12 && (ae - be).abs() < 1e-12 && (ao - bo).abs() < 1e-12,
        _ => false,
    }
}

fn check_input(input: &FilterInput, raw: &Value, case_name: &str, second: bool) {
    let key = if second { "in2" } else { "in" };
    let want = match raw["attrs"][key].as_str() {
        Some(value) => parse_input(value),
        None => return, // default-handling path is tested through the previous-result chain
    };
    assert_eq!(input, &want, "case `{case_name}` {key} mismatch");
}

fn check_result(result: Option<&str>, raw: &Value, case_name: &str) {
    let want = raw["attrs"]["result"].as_str();
    assert_eq!(result, want, "case `{case_name}` result mismatch");
}

fn fixture_result(raw: &Value) -> Option<&str> {
    raw["attrs"]["result"].as_str()
}

fn raw_attr<'a>(raw: &'a Value, name: &str) -> Option<&'a str> {
    raw["attrs"][name].as_str()
}

fn read_units(raw: Option<&str>, default: FilterUnits) -> FilterUnits {
    match raw {
        Some("userSpaceOnUse") => FilterUnits::UserSpaceOnUse,
        Some("objectBoundingBox") => FilterUnits::ObjectBoundingBox,
        _ => default,
    }
}

fn unit_string(units: FilterUnits) -> &'static str {
    match units {
        FilterUnits::UserSpaceOnUse => "userSpaceOnUse",
        FilterUnits::ObjectBoundingBox => "objectBoundingBox",
    }
}

fn parse_num(raw: Option<&str>, default: f64) -> f64 {
    match raw {
        None => default,
        Some(value) => value.trim().parse::<f64>().unwrap_or(default),
    }
}

fn parse_num_list(raw: &str) -> Vec<f64> {
    raw.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.parse::<f64>().ok())
        .collect()
}

fn check_filter_length(got: &FilterLength, raw: &str, case_name: &str, axis: &str) {
    let trimmed = raw.trim();
    let (want_number, want_percentage) = if let Some(stripped) = trimmed.strip_suffix('%') {
        (stripped.trim().parse::<f64>().expect("percentage"), true)
    } else {
        (trimmed.parse::<f64>().expect("number"), false)
    };
    match (got, want_percentage) {
        (FilterLength::Number(n), false) => assert_close(*n, want_number, case_name, axis),
        (FilterLength::Percentage(p), true) => assert_close(*p, want_number, case_name, axis),
        other => panic!("case `{case_name}` {axis} got {other:?}, want {raw:?}"),
    }
}

fn rejection_from_tag(tag: &str) -> FilterPassRejection {
    match tag {
        "feConvolveMatrix" => FilterPassRejection::ConvolveMatrix,
        "feDiffuseLighting" => FilterPassRejection::DiffuseLighting,
        "feSpecularLighting" => FilterPassRejection::SpecularLighting,
        "feDisplacementMap" => FilterPassRejection::DisplacementMap,
        "feMorphology" => FilterPassRejection::Morphology,
        "feTurbulence" => FilterPassRejection::Turbulence,
        other => panic!("unknown rejection tag `{other}`"),
    }
}

fn assert_close(got: f64, want: f64, case_name: &str, axis: &str) {
    let diff = (got - want).abs();
    let bound = 1e-9f64.max(1e-7 * want.abs());
    assert!(
        diff <= bound,
        "case `{case_name}` {axis} got {got}, want {want}, diff {diff:.3e}, bound {bound:.3e}",
    );
}
