//! The supported integer-translation pattern subset, captured from pinned Chrome.
use sha2::{Digest, Sha256};

#[test]
fn integer_translated_patterns_match_chrome158() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_pattern_integer_chrome158.json"
    ))
    .unwrap();
    let source = include_bytes!("../scripts/canvas-pattern-chrome-control.cjs");
    assert_eq!(
        format!("{:x}", Sha256::digest(source)),
        fixture["probeSha256"]
    );
    assert_eq!(fixture["browser"], "158.0.8127.88");
    let mut guarded = 0;
    for (index, row) in fixture["cases"].as_array().unwrap().iter().enumerate() {
        let expected: Vec<u8> = row["rgba"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_u64().unwrap() as u8)
            .collect();
        let ops = row["ops"].to_string();
        let actual = match turbo_dom_raster::canvas_ops_rgba(6, 4, &ops) {
            Ok(actual) => actual,
            Err(error)
                if error.contains("pattern global alpha")
                    || error.contains("pattern readback half tie") =>
            {
                guarded += 1;
                continue;
            }
            Err(error) => panic!("case {index}: {error}"),
        };
        assert_eq!(actual, expected, "RGBA case {index}");
        let png = turbo_dom_raster::canvas_ops_png(6, 4, &ops).unwrap();
        let actual_png = image::load_from_memory(&png).unwrap().to_rgba8().into_raw();
        assert_eq!(actual_png, expected, "PNG case {index}");
    }
    assert!(guarded > 0, "fractional alpha cases must stay guarded");
}
