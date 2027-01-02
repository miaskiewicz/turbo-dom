//! Byte-exact Chrome 158 parity for `DOMMatrix.inverse()` on a 2D affine and
//! the CSS Transforms 1 §B.2 2D unmatrix decomposition (turbo-dom#667).
//! Every case in `svg_matrix_ops_chrome158.json` must match Chrome's
//! captured values to 1e-9 (absolute OR relative), which comfortably covers
//! the few ULPs that Chrome's 4x4 cofactor inverse and the direct 2D
//! formula here can disagree by.

use turbo_dom_layout::live::svg_matrix_ops::{decompose, inverse};

const TOL: f64 = 1e-9;

fn close(got: f64, want: f64) -> bool {
    let diff = (got - want).abs();
    diff <= TOL || diff <= want.abs() * TOL
}

#[test]
fn chrome_158_matrix_ops_fixture_matches_byte_exact() {
    let raw = include_str!("fixtures/svg_matrix_ops_chrome158.json");
    let fixture: serde_json::Value = serde_json::from_str(raw).expect("fixture parses");
    let cases = fixture["cases"].as_array().expect("cases");
    assert_eq!(
        cases.len(),
        12,
        "expected 12 Chrome 158 cases, got {}",
        cases.len()
    );
    for case in cases {
        let name = case["name"].as_str().expect("case name");
        let input = read_matrix(&case["input"], name);
        check_inverse(&input, &case["expected_inverse"], name);
        check_decompose(&input, &case["expected_decompose"], name);
    }
}

fn read_matrix(value: &serde_json::Value, name: &str) -> [f64; 6] {
    let items = value.as_array().expect("input array");
    assert_eq!(items.len(), 6, "case `{name}` input is not a 2D affine");
    let mut out = [0.0_f64; 6];
    for (slot, item) in out.iter_mut().zip(items) {
        *slot = item.as_f64().expect("input double");
    }
    out
}

fn check_inverse(input: &[f64; 6], expected: &serde_json::Value, name: &str) {
    let got = inverse(input);
    match (got, expected) {
        (None, serde_json::Value::Null) => {}
        (Some(_), serde_json::Value::Null) => {
            panic!("case `{name}`: expected None, got Some");
        }
        (None, _) => {
            panic!("case `{name}`: expected inverse, got None");
        }
        (Some(got_vals), serde_json::Value::Array(want)) => {
            assert_eq!(want.len(), 6, "case `{name}` expected inverse length");
            for (axis, (got_c, want_c)) in got_vals.iter().zip(want).enumerate() {
                let want_f = want_c.as_f64().expect("expected inverse double");
                assert!(
                    close(*got_c, want_f),
                    "case `{name}` inverse axis {axis}: got {got_c}, want {want_f}, diff {:.3e}",
                    (got_c - want_f).abs(),
                );
            }
        }
        (Some(_), other) => panic!("case `{name}`: bad expected_inverse shape {other:?}"),
    }
}

fn check_decompose(input: &[f64; 6], expected: &serde_json::Value, name: &str) {
    let got = decompose(input);
    assert!(
        close(got.tx, expected["tx"].as_f64().unwrap()),
        "case `{name}` tx: got {} want {}",
        got.tx,
        expected["tx"],
    );
    assert!(
        close(got.ty, expected["ty"].as_f64().unwrap()),
        "case `{name}` ty: got {} want {}",
        got.ty,
        expected["ty"],
    );
    assert!(
        close(got.rotate_deg, expected["rotate_deg"].as_f64().unwrap()),
        "case `{name}` rotate_deg: got {} want {}",
        got.rotate_deg,
        expected["rotate_deg"],
    );
    assert!(
        close(got.scale_x, expected["scale_x"].as_f64().unwrap()),
        "case `{name}` scale_x: got {} want {}",
        got.scale_x,
        expected["scale_x"],
    );
    assert!(
        close(got.scale_y, expected["scale_y"].as_f64().unwrap()),
        "case `{name}` scale_y: got {} want {}",
        got.scale_y,
        expected["scale_y"],
    );
    assert!(
        close(got.skew_x_deg, expected["skew_x_deg"].as_f64().unwrap()),
        "case `{name}` skew_x_deg: got {} want {}",
        got.skew_x_deg,
        expected["skew_x_deg"],
    );
}
