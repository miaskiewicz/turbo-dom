//! Pins the straight-alpha ↔ premultiplied-alpha byte round-trip at the
//! canvas backing boundary byte-for-byte against Chrome 158
//! (turbo-dom#672). Each case is a `putImageData` of a 1x1 straight-alpha
//! input followed by a `getImageData` read, so the only path the fixture
//! exercises is `unpremultiply(premultiply([r, g, b, a]))` — the pure
//! helpers in `turbo_dom_raster::canvas_imagedata`.

use sha2::{Digest, Sha256};
use turbo_dom_raster::canvas_imagedata::{
    premultiply_byte, storage_roundtrip, unpremultiply_byte,
};

#[test]
fn imagedata_premult_round_trip_matches_chrome158() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_imagedata_premult_chrome158.json"
    ))
    .unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/canvas-imagedata-premult-chrome-control.mjs"
            ))
        ),
        fixture["probeSha256"]
    );
    assert_eq!(fixture["browser"], "158.0.8127.88");
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 12);
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let input = pixel(&case["input"]);
        let want = pixel(&case["output"]);
        let stored = premultiply_byte(input);
        let got = unpremultiply_byte(stored);
        assert_eq!(got, want, "{id} unpremultiply(premultiply)");
        assert_eq!(storage_roundtrip(input), want, "{id} storage_roundtrip");
    }
}

fn pixel(v: &serde_json::Value) -> [u8; 4] {
    let arr = v.as_array().unwrap();
    [byte(arr, 0), byte(arr, 1), byte(arr, 2), byte(arr, 3)]
}

fn byte(v: &[serde_json::Value], i: usize) -> u8 {
    u8::try_from(v[i].as_u64().unwrap()).unwrap()
}
