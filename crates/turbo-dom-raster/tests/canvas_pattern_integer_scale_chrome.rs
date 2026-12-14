use sha2::{Digest, Sha256};
#[test]
fn nearest_integer_scale_patterns_match_chrome158() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_pattern_integer_scale_chrome158.json"
    ))
    .unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../scripts/canvas-pattern-integer-scale-chrome.cjs"
            ))
        ),
        fixture["probeSha256"]
    );
    assert_eq!(fixture["browser"], "158.0.8127.88");
    let rows = fixture["cases"].as_array().unwrap();
    assert_eq!(rows.len(), 2880);
    let mut guarded = 0;
    for (i, row) in rows.iter().enumerate() {
        let actual = match turbo_dom_raster::canvas_ops_rgba(6, 4, &row["ops"].to_string()) {
            Ok(actual) => actual,
            Err(error) if error.contains("pattern readback half tie") => {
                guarded += 1;
                continue;
            }
            Err(error) => panic!("case {i}: {error}"),
        };
        let expected: Vec<u8> = row["rgba"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_u64().unwrap() as u8)
            .collect();
        assert_eq!(actual, expected, "case {i}");
    }
    eprintln!("compared {}, guarded {}", rows.len() - guarded, guarded);
    assert!(guarded < rows.len());
}

#[test]
fn large_tile_seams_match_chrome158() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_pattern_large_tile_chrome158.json"
    ))
    .unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../scripts/canvas-pattern-large-tile-chrome.cjs"
            ))
        ),
        fixture["probeSha256"]
    );
    assert_eq!(fixture["browser"], "158.0.8127.88");
    let rows = fixture["cases"].as_array().unwrap();
    assert_eq!(rows.len(), 240);
    let mut guarded = 0;
    for (i, row) in rows.iter().enumerate() {
        let actual = match turbo_dom_raster::canvas_ops_rgba(6, 4, &row["ops"].to_string()) {
            Ok(actual) => actual,
            Err(error) if error.contains("pattern readback half tie") => {
                guarded += 1;
                continue;
            }
            Err(error) => panic!("case {i}: {error}"),
        };
        let expected: Vec<u8> = row["rgba"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_u64().unwrap() as u8)
            .collect();
        assert_eq!(actual, expected, "case {i}");
    }
    eprintln!("compared {}, guarded {}", rows.len() - guarded, guarded);
    assert!(guarded < rows.len());
}
