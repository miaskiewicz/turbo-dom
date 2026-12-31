//! Chrome 158 fixture gate for the pure 2D composition of the CSS Individual
//! Transform Properties (`translate`, `rotate`, `scale`). The composed matrix
//! applied to the owner's (0,0,w,h) border box corners — plus the recorded
//! `transform:` offset for the one mixed case — must reproduce Chrome's
//! `getBoundingClientRect()` within 1/64 CSS px.

use sha2::{Digest, Sha256};
use turbo_dom_layout::layout_snapshot::individual_transforms::{
    individual_transform_matrix, Mat3x3,
};
use turbo_dom_layout::style::ComputedStyle;

const QUANTUM: f64 = 1.0 / 64.0;

#[test]
fn individual_transform_props_matches_chrome158() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/fixed-individual-transforms-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/individual-transform-props-chrome-control.mjs"
            ))
        )
    );
    let cases = oracle["cases"].as_array().unwrap();
    assert!(cases.len() >= 16, "fixture must hold at least 16 cases");

    for case in cases {
        let id = case["id"].as_str().unwrap();
        let w = case["width"].as_f64().unwrap();
        let h = case["height"].as_f64().unwrap();
        let style = owner_style(case["owner"].as_str().unwrap());
        let matrix = individual_transform_matrix(&style)
            .unwrap_or_else(|| panic!("{id}: individual_transform_matrix returned None"));
        let transform = case["trailingTransform"]
            .as_array()
            .map_or((0.0, 0.0), |xy| {
                (xy[0].as_f64().unwrap(), xy[1].as_f64().unwrap())
            });
        let want = case["rect"].as_array().unwrap();
        let want = (
            want[0].as_f64().unwrap(),
            want[1].as_f64().unwrap(),
            want[2].as_f64().unwrap(),
            want[3].as_f64().unwrap(),
        );
        let got = transformed_bounds(matrix, (w, h), transform);
        for (actual, expected, field) in [
            (got.0, want.0, "x"),
            (got.1, want.1, "y"),
            (got.2, want.2, "width"),
            (got.3, want.3, "height"),
        ] {
            assert!(
                (actual - expected).abs() <= QUANTUM,
                "{id} {field}: {actual} vs {expected} (|Δ| = {})",
                (actual - expected).abs()
            );
        }
    }
}

fn owner_style(owner: &str) -> ComputedStyle {
    let mut pairs: Vec<(String, String)> = Vec::new();
    for declaration in owner.split(';') {
        let declaration = declaration.trim();
        if declaration.is_empty() {
            continue;
        }
        let (name, value) = declaration.split_once(':').unwrap();
        pairs.push((name.trim().to_string(), value.trim().to_string()));
    }
    ComputedStyle::from_pairs(pairs)
}

fn transformed_bounds(m: Mat3x3, (w, h): (f64, f64), (tx, ty): (f64, f64)) -> (f64, f64, f64, f64) {
    // Chrome composes the individual chain (already in `m`) and applies the
    // `transform:` chain AFTER it; `tx`/`ty` here is a plain `translate(tx, ty)`
    // in that chain, used only for the one mixed case.
    let corners = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (x, y) in corners {
        let ax = m[0][0] * (x + tx) + m[0][1] * (y + ty) + m[0][2];
        let ay = m[1][0] * (x + tx) + m[1][1] * (y + ty) + m[1][2];
        min_x = min_x.min(ax);
        min_y = min_y.min(ay);
        max_x = max_x.max(ax);
        max_y = max_y.max(ay);
    }
    (min_x, min_y, max_x - min_x, max_y - min_y)
}
