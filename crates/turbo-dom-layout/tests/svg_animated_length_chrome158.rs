//! Chrome 158 `SVGAnimatedLength` parity for the bounded pure
//! read-from-StyledTree accessor (turbo-dom#667).
//!
//! The fixture `svg_animated_length_chrome158.json` is captured by
//! `scripts/svg-animated-length-chrome-control.mjs` against the pinned
//! Chrome-for-Testing 158 binary. Each case authors a single geometry
//! attribute on a probe element inside a `500x400` outer `<svg>` (with a
//! `20px` host `font-size`) and records Chrome's
//! `baseVal.{value,valueInSpecifiedUnits,unitType}`; this test replays each
//! case through the pure accessor and asserts the three reflected scalars
//! match within a small `f32` tolerance (absolute units reproduce exactly,
//! relative units match the same `fround` path Blink uses).

use serde_json::Value;
use turbo_dom_layout::live::svg_animated_length::{resolve_attribute, SvgAnimatedLength};

const FIXTURE: &str = include_str!("fixtures/svg_animated_length_chrome158.json");

/// Byte-equal-to-Chrome tolerance: 1/512 of a CSS pixel on the raw/value
/// scalars. The relative unit resolutions share Chrome's own `fround`
/// multiply, so the only drift is Blink's f32 saturation on the `r`
/// geometric mean. Larger drift fails this test.
const EPSILON: f32 = 1.0 / 512.0;

struct Case {
    name: String,
    attr: String,
    raw: String,
    value: f32,
    value_in_specified_units: f32,
    unit_type: u8,
}

fn read_case(raw: &Value) -> Case {
    let obj = raw.as_object().expect("case is an object");
    Case {
        name: obj["name"].as_str().expect("name").to_owned(),
        attr: obj["attr"].as_str().expect("attr").to_owned(),
        raw: obj["raw"].as_str().expect("raw").to_owned(),
        value: f32_of(&obj["value"]),
        value_in_specified_units: f32_of(&obj["valueInSpecifiedUnits"]),
        unit_type: obj["unitType"].as_u64().expect("unitType") as u8,
    }
}

fn f32_of(value: &Value) -> f32 {
    let f64_value = value.as_f64().expect("number");
    #[allow(clippy::cast_possible_truncation)]
    let narrowed = f64_value as f32;
    narrowed
}

fn resolve(case: &Case, viewport: (f32, f32), font_size: f32) -> SvgAnimatedLength {
    resolve_attribute(&case.attr, &case.raw, viewport, font_size).unwrap_or_else(|| {
        panic!(
            "case {name:?} failed to resolve attr={attr:?} raw={raw:?}",
            name = case.name,
            attr = case.attr,
            raw = case.raw,
        )
    })
}

fn assert_close(case: &str, field: &str, actual: f32, expected: f32) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= EPSILON,
        "case {case:?} {field}: actual={actual} expected={expected} diff={diff}",
    );
}

fn load_fixture() -> (f32, f32, f32, Vec<Case>) {
    let parsed: Value = serde_json::from_str(FIXTURE).expect("fixture parses");
    let viewport = parsed["viewport"].as_array().expect("viewport");
    let width = f32_of(&viewport[0]);
    let height = f32_of(&viewport[1]);
    let font_size = f32_of(&parsed["fontSize"]);
    let cases = parsed["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .map(read_case)
        .collect::<Vec<_>>();
    (width, height, font_size, cases)
}

#[test]
fn every_fixture_case_matches_chrome158_base_val() {
    let (width, height, font_size, cases) = load_fixture();
    let viewport = (width, height);
    assert!(cases.len() >= 12, "expected at least 12 cases");
    for case in &cases {
        let resolved = resolve(case, viewport, font_size);
        assert_eq!(
            resolved.base_val.unit_type,
            case.unit_type,
            "case {case_name:?} unit_type mismatch",
            case_name = case.name,
        );
        assert_close(
            &case.name,
            "valueInSpecifiedUnits",
            resolved.base_val.value_in_specified_units,
            case.value_in_specified_units,
        );
        assert_close(&case.name, "value", resolved.base_val.value, case.value);
    }
}

#[test]
fn fixture_exercises_every_admitted_unit_type_and_axis_class() {
    let (_, _, _, cases) = load_fixture();
    let mut units: std::collections::BTreeSet<u8> = std::collections::BTreeSet::new();
    for case in &cases {
        units.insert(case.unit_type);
    }
    for required in [1_u8, 2, 3, 5, 6, 7, 8, 9, 10] {
        assert!(
            units.contains(&required),
            "fixture is missing unit type {required} (SVG_LENGTHTYPE_*)",
        );
    }
    let mut saw_r_axis = false;
    for case in &cases {
        if case.attr == "r" && case.unit_type == 2 {
            saw_r_axis = true;
        }
    }
    assert!(saw_r_axis, "fixture must probe the r-axis geometric mean");
}
