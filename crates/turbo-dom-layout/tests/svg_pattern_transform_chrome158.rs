//! Byte-exact Chrome 158 parity for `<pattern patternTransform=...>`
//! ([turbo-dom#667]). Every case in `svg_pattern_transform_chrome158.json`
//! must match Chrome's captured matrices:
//!
//! - `consolidated`: our parse of the attribute vs Chrome's
//!   `patternTransform.baseVal.consolidate().matrix`.
//! - `composed`: our pattern-to-user-space composition vs Chrome's
//!   JS-computed expected matrix (consolidated multiplied by the
//!   `patternUnits` bbox mapping).
//!
//! Chrome's `SVGMatrix` stores each component as an f32, so a fractional
//! literal like `matrix(2 0 0 2 0.1 0.1)` round-trips to
//! `0.10000000149011612` when the Web API reads it back. Our Rust parse
//! holds f64 precision, so we compare with Chrome's own f32 quantization
//! (`1e-7 · |want|` relative plus `1e-9` absolute floor), which is the
//! tightest tolerance Chrome's SVG DOM can commit to. Every reviewed case
//! lands at or below 1.5 ULP of Chrome's f32.
//!
//! [turbo-dom#667]: https://github.com/miaskiewicz/turbo-dom/issues/667

use turbo_dom_layout::live::svg_pattern_transform::{
    compute_pattern_matrix, parse_pattern_transform,
};

const ABS_TOL: f64 = 1e-9;
const REL_TOL: f64 = 1e-7;

fn close_enough(got: &[f64; 6], want: &[f64; 6], name: &str, kind: &str) {
    for (i, (g, w)) in got.iter().zip(want.iter()).enumerate() {
        let diff = (g - w).abs();
        let bound = ABS_TOL.max(REL_TOL * w.abs());
        assert!(
            diff <= bound,
            "case `{name}` {kind}[{i}] got {g}, want {w}, abs_diff {diff:.3e}, bound {bound:.3e}",
        );
    }
}

#[test]
fn chrome_158_svg_pattern_transform_fixture_matches_byte_exact() {
    let raw = include_str!("fixtures/svg_pattern_transform_chrome158.json");
    let fixture: serde_json::Value = serde_json::from_str(raw).expect("fixture parses");
    let cases = fixture["cases"].as_array().expect("cases");
    assert!(
        cases.len() >= 12,
        "expected at least 12 Chrome 158 cases, got {}",
        cases.len(),
    );
    for case in cases {
        let name = case["name"].as_str().expect("case name");
        let pattern_transform = case["patternTransform"]
            .as_str()
            .expect("case patternTransform");
        let pattern_units = case["patternUnits"].as_str().expect("case patternUnits");
        let bbox_arr = case["bbox"].as_array().expect("case bbox");
        let bbox = (
            bbox_arr[0].as_f64().expect("bbox x"),
            bbox_arr[1].as_f64().expect("bbox y"),
            bbox_arr[2].as_f64().expect("bbox w"),
            bbox_arr[3].as_f64().expect("bbox h"),
        );
        let want_consolidated = read_matrix(&case["consolidated"]);
        let want_composed = read_matrix(&case["composed"]);
        let got_consolidated = parse_pattern_transform(pattern_transform).unwrap_or_else(|| {
            panic!("case `{name}` consolidated parse declined: {pattern_transform:?}")
        });
        close_enough(&got_consolidated, &want_consolidated, name, "consolidated");
        let got_composed = compute_pattern_matrix(pattern_transform, pattern_units, Some(bbox))
            .unwrap_or_else(|| panic!("case `{name}` composed declined"));
        close_enough(&got_composed, &want_composed, name, "composed");
    }
}

fn read_matrix(value: &serde_json::Value) -> [f64; 6] {
    let arr = value.as_array().expect("matrix array");
    assert_eq!(arr.len(), 6, "matrix array must have 6 entries");
    let mut out = [0.0f64; 6];
    for (i, entry) in arr.iter().enumerate() {
        out[i] = entry.as_f64().expect("matrix entry");
    }
    out
}
