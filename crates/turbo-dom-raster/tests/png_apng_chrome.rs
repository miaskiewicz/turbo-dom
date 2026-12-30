//! Chrome 158 `CanvasImageSource` parity for animated PNG (APNG) files
//! (turbo-dom#673, APNG slice).
//!
//! Chrome's `drawImage(HTMLImageElement, …)` samples an animated PNG's DEFAULT
//! frame (Blink's `imageForDefaultFrame()`), so the oracle captures frame-0
//! RGBA for every case. The fixture lives at
//! `tests/fixtures/png_apng_chrome158.json`, recorded by
//! `scripts/png-apng-chrome-control.mjs`.
//!
//! On the Rust side `PngAnimation::decode` + `composite_to_rgba(0)` must
//! produce the same frame-0 RGBA for every APNG case; a non-APNG case
//! falls through to `PngFrame::decode`. The frame-by-frame compositor at
//! indices 1..N is validated under the APNG spec in
//! `turbo-dom-layout::image::format_tests::apng_*`.
use serde_json::Value;
use std::path::PathBuf;
use turbo_dom_layout::image::{PngAnimation, PngBudget, PngFrame};

fn raster_fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn layout_fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../turbo-dom-layout/tests/fixtures")
}

fn fixture() -> Value {
    let path = raster_fixtures().join("png_apng_chrome158.json");
    serde_json::from_str(&std::fs::read_to_string(&path).expect("fixture json")).unwrap()
}

fn png_bytes(rel: &str) -> Vec<u8> {
    std::fs::read(layout_fixtures().join(rel)).expect("png bytes")
}

fn rgba_array(value: &Value) -> Vec<u8> {
    value
        .as_array()
        .expect("rgba array")
        .iter()
        .map(|v| v.as_u64().expect("u8") as u8)
        .collect()
}

#[test]
fn every_apng_fixture_is_admitted_and_frame0_matches_chrome_158() {
    let json = fixture();
    let cases = json["cases"].as_array().expect("cases");
    assert!(cases.len() >= 6, "the six registered APNG + control cases");
    for case in cases {
        let id = case["id"].as_str().expect("id");
        let bytes = png_bytes(case["file"].as_str().expect("file"));
        let loaded = case["loaded"].as_bool().expect("loaded");
        assert!(loaded, "Chrome 158 admitted every case; the oracle agrees");
        let want_width = case["width"].as_u64().unwrap() as u32;
        let want_height = case["height"].as_u64().unwrap() as u32;
        let want_frame0 = rgba_array(&case["frame0"]);
        // APNG cases decode through PngAnimation and composite frame 0;
        // non-APNG cases fall through to PngFrame.
        if let Some(anim) = PngAnimation::decode(&bytes, PngBudget::ImageCrate) {
            assert_eq!(anim.width, want_width, "{id} width");
            assert_eq!(anim.height, want_height, "{id} height");
            let image = anim
                .composite_to_rgba(0)
                .unwrap_or_else(|| panic!("{id}: composite frame 0"));
            assert_eq!(image.rgba, want_frame0, "{id} frame 0 RGBA");
        } else {
            let frame = PngFrame::decode(&bytes, PngBudget::ImageCrate)
                .unwrap_or_else(|| panic!("{id}: decoder rejected an admitted PNG"));
            assert_eq!(frame.width, want_width, "{id} width");
            assert_eq!(frame.height, want_height, "{id} height");
            assert_eq!(frame.to_rgba8(), want_frame0, "{id} frame 0 RGBA");
        }
    }
}
