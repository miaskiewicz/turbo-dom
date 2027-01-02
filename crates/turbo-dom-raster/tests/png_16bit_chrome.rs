//! Chrome 158 `CanvasImageSource` parity for 16-bit PNGs (turbo-dom#673 batch 2).
//!
//! Scope:
//! - Gray16 opaque (`color type 0` without `tRNS`, wave 4 widening), RGB16
//!   opaque (`color type 2` without `tRNS`), grey-alpha 16 (`color type 4`,
//!   partial alpha) and RGBA16 (`color type 6`) ADMIT, with each sample
//!   truncated to its high byte (`png::Transformations::STRIP_16`, matching
//!   Blink's PNG pipeline).
//! - RGB16 carrying a `tRNS` chromakey REJECTs (this layer does not model
//!   Chrome's per-pixel `tRNS` key compare yet). The raster entry still lays
//!   the box out at the image's intrinsic size; the pixel payload is empty.
//!
//! The oracle `tests/fixtures/png_16bit_chrome158.json` is captured straight
//! from Chrome 158 by `scripts/png-16bit-chrome-control.mjs` and pins both
//! halves: positive cases compare every RGBA byte, negative cases pin that the
//! Chrome pixels are intentionally NOT produced here (empty payload).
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
    let path = raster_fixtures().join("png_16bit_chrome158.json");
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

/// Which 16-bit PNGs this layer admits (Gray16 opaque, RGB16 opaque, GA16,
/// RGBA16): must stay aligned with `turbo_dom_layout::image::admits_sixteen_bit`.
fn admits(id: &str) -> bool {
    matches!(
        id,
        "gray16_small" | "rgb16_small" | "rgb16_wide" | "rgba16_small" | "rgba16_gradient"
    )
}

#[test]
fn every_admitted_sixteen_bit_png_decodes_to_the_chrome_158_pixels() {
    let json = fixture();
    let cases = json["cases"].as_array().expect("cases");
    assert_eq!(cases.len(), 6, "5 admit + 1 reject");
    let mut admitted = 0;
    let mut rejected = 0;
    for case in cases {
        let id = case["id"].as_str().expect("id");
        let bytes = png_bytes(case["file"].as_str().expect("file"));
        assert!(
            case["loaded"].as_bool().expect("loaded"),
            "Chrome loaded {id}"
        );
        let image = decode_image(&bytes).unwrap_or_else(|| panic!("{id}: no decode"));
        assert!(!image.placeholder, "{id}: must not be a placeholder");
        if admits(id) {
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
            admitted += 1;
        } else {
            assert!(
                image.rgba.is_empty(),
                "{id}: pixel payload must be empty (admission rejected)"
            );
            rejected += 1;
        }
    }
    assert_eq!((admitted, rejected), (5, 1));
}
