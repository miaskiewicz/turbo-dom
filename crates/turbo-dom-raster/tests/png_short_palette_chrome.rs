//! Chrome 158 `CanvasImageSource` parity for indexed-colour PNGs whose `PLTE`
//! chunk is shorter than `2^bit_depth` (turbo-dom#673).
//!
//! The oracle `tests/fixtures/png_short_palette_chrome158.json` is recorded
//! straight from Chrome 158 by `scripts/png-short-palette-chrome-control.mjs`:
//! each case draws a tiny PNG via `drawImage` and reads the canvas back with
//! `getImageData`, so the fixture carries the exact pixels a page would see.
//! The shared PNG decoder (turbo-dom-layout) normalizes the input to match —
//! PLTE padded by repeating the last declared entry, missing `IEND` appended
//! when at least one IDAT has been seen.
use serde_json::Value;
use std::path::PathBuf;
use turbo_dom_raster::decode_image;

fn raster_fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn layout_fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../turbo-dom-layout/tests/fixtures")
}

fn fixture() -> Value {
    let path = raster_fixtures().join("png_short_palette_chrome158.json");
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
fn every_short_palette_png_decodes_to_the_chrome_158_pixels() {
    let json = fixture();
    let cases = json["cases"].as_array().expect("cases");
    assert!(cases.len() >= 5, "all four admit cases plus the reject");
    for case in cases {
        let id = case["id"].as_str().expect("id");
        let bytes = png_bytes(case["file"].as_str().expect("file"));
        let loaded = case["loaded"].as_bool().expect("loaded");
        let decoded = decode_image(&bytes);
        if !loaded {
            assert!(decoded.is_none(), "{id}: Chrome refused; decoder must too");
            continue;
        }
        let image = decoded.unwrap_or_else(|| panic!("{id}: decoder rejected an admitted PNG"));
        assert!(!image.placeholder, "{id}: must decode, not placeholder");
        assert_eq!(
            image.width,
            case["width"].as_u64().unwrap() as u32,
            "{id} w"
        );
        assert_eq!(
            image.height,
            case["height"].as_u64().unwrap() as u32,
            "{id} h"
        );
        assert_eq!(image.rgba, rgba_array(&case["rgba"]), "{id} rgba");
    }
}

#[test]
fn a_png_with_a_missing_signature_is_still_refused() {
    // The normalizer only fixes short PLTE and a missing `IEND`; any other
    // corruption, including a stripped PNG signature, still decodes to `None`.
    let good = png_bytes("images/png_short_palette/short_plte_8bit.png");
    let no_sig = &good[8..];
    assert!(
        decode_image(no_sig).is_none(),
        "a signature-less stream must still be refused"
    );
}
