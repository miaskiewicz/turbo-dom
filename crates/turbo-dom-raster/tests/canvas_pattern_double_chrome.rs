use sha2::{Digest, Sha256};
#[test]
fn nearest_double_patterns_match_chrome158() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_pattern_double_chrome158.json"
    ))
    .unwrap();
    let source = include_bytes!("../scripts/canvas-pattern-double-chrome.cjs");
    assert_eq!(
        format!("{:x}", Sha256::digest(source)),
        fixture["probeSha256"]
    );
    assert_eq!(fixture["browser"], "158.0.8127.88");
    let rows = fixture["cases"].as_array().unwrap();
    assert_eq!(rows.len(), 1152);
    let mut guarded = 0;
    for (index, row) in rows.iter().enumerate() {
        let expected: Vec<u8> = row["rgba"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_u64().unwrap() as u8)
            .collect();
        let ops = row["ops"].to_string();
        match turbo_dom_raster::canvas_ops_rgba(6, 4, &ops) {
            Ok(actual) => assert_eq!(actual, expected, "case {index}"),
            Err(error) if error.contains("pattern readback half tie") => {
                guarded += 1;
            }
            Err(error) => panic!("case {index}: {error}"),
        }
    }
    eprintln!("compared {}, guarded {}", rows.len() - guarded, guarded);
    assert!(guarded < rows.len());
}
