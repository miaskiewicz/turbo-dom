//! Fractional nearest sampling needs more than a fixed tie-breaking rule.
use sha2::{Digest, Sha256};

#[test]
fn chrome_fractional_nearest_ties_are_guarded() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_pattern_nearest_tie_chrome158.json"
    ))
    .unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../scripts/canvas-pattern-nearest-tie-chrome.cjs"
            ))
        ),
        fixture["probeSha256"]
    );
    assert_eq!(fixture["browser"], "158.0.8127.88");
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 3);
    let red: Vec<_> = cases[0]["rgba"]
        .as_array()
        .unwrap()
        .iter()
        .step_by(4)
        .map(|v| v.as_u64().unwrap())
        .collect();
    assert_eq!(red, [40, 160, 40, 160, 40, 160, 10, 80, 10, 80, 10, 80]);
    for case in cases {
        let error = turbo_dom_raster::canvas_ops_rgba(12, 1, &case["ops"].to_string()).unwrap_err();
        assert!(error.contains("pattern transform is unsupported"));
    }
}
