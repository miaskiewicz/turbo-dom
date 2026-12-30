//! Fractional `globalAlpha` composited on top of a `createPattern` draw matches Chrome 158
//! for every v0.8.11-supported pattern transform shape (integer translation, uniform integer
//! scale 2..=16, right-angle rotation). Fractional alpha outside the supported transform set
//! stays rejected by the painter's own tests.
use sha2::{Digest, Sha256};

#[test]
fn fractional_alpha_patterns_match_chrome158() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_pattern_fractional_alpha_chrome158.json"
    ))
    .unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../scripts/canvas-pattern-fractional-alpha-chrome.cjs"
            ))
        ),
        fixture["probeSha256"]
    );
    assert_eq!(fixture["browser"], "158.0.8127.88");
    let rows = fixture["cases"].as_array().unwrap();
    assert_eq!(rows.len(), 12);
    for row in rows {
        let id = row["id"].as_str().unwrap();
        let actual = turbo_dom_raster::canvas_ops_rgba(6, 4, &row["ops"].to_string())
            .unwrap_or_else(|error| panic!("case {id}: {error}"));
        let expected: Vec<u8> = row["rgba"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_u64().unwrap() as u8)
            .collect();
        assert_eq!(actual, expected, "case {id}");
    }
}
