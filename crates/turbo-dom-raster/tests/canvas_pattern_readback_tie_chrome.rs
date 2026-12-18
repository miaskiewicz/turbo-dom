//! Chrome's readback path can round the same pixel differently by output size.
use sha2::{Digest, Sha256};

#[test]
fn chrome_small_readback_ties_match_and_large_ties_are_guarded() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_pattern_readback_tie_chrome158.json"
    ))
    .unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../scripts/canvas-pattern-readback-tie-chrome.cjs"
            ))
        ),
        fixture["probeSha256"]
    );
    assert_eq!(fixture["browser"], "158.0.8127.88");
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(
        cases,
        &serde_json::json!([
            {"size":1,"rgba":[42,42,42,6]}, {"size":16,"rgba":[42,42,42,6]},
            {"size":64,"rgba":[43,43,43,6]}, {"size":256,"rgba":[43,43,43,6]}
        ])
        .as_array()
        .unwrap()
        .clone()
    );
    for case in cases {
        let size = case["size"].as_u64().unwrap() as u32;
        let paint = serde_json::json!({"__canvasPattern":{"width":1,"height":1,"rgba":[24,24,24,6],"repetition":"repeat","transform":[1,0,0,1,0,0],"smoothing":false}});
        let ops = serde_json::json!([["fillRect", [0, 0, size, size], paint]]).to_string();
        if size < 64 {
            let expected: Vec<u8> = serde_json::from_value(case["rgba"].clone()).unwrap();
            let pixels = turbo_dom_raster::canvas_ops_rgba(size, size, &ops).unwrap();
            assert!(pixels
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel.as_slice() == expected));
        } else {
            assert!(turbo_dom_raster::canvas_ops_rgba(size, size, &ops)
                .unwrap_err()
                .contains("readback half tie"));
        }
    }
}
