//! Byte-exact match for the gray16-opaque and indexed-tRNS PNG admission
//! against Chrome 158's `CanvasImageSource` -> `getImageData` pipeline
//! (turbo-dom#673 wave 4). The fixture is captured by
//! `scripts/png-gray16-indexed-trns-chrome-control.mjs` and pins the probe
//! source, the executable and the browser version so reruns are reviewable.

#![cfg(feature = "test-support")]

use sha2::{Digest, Sha256};
use turbo_dom_browser_env::test_support::decode_png_data_url;

const CONTROL: &str = include_str!("fixtures/png_gray16_indexed_chrome158.json");
const PROBE: &[u8] =
    include_bytes!("../../../scripts/png-gray16-indexed-trns-chrome-control.mjs");

#[test]
fn gray16_and_indexed_trns_decode_byte_for_byte_with_chrome158() {
    let control: serde_json::Value = serde_json::from_str(CONTROL).unwrap();
    assert_eq!(control["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", Sha256::digest(PROBE)),
        "the probe source must match the reviewed hash"
    );
    let cases = control["cases"].as_array().unwrap();
    assert!(cases.len() >= 8, "wave 4 probe covers >= 8 cases");
    let fixtures_dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/",
    );
    for case in cases {
        let id = case["id"].as_str().unwrap();
        assert!(
            case["loaded"].as_bool().unwrap(),
            "{id}: Chrome 158 loaded the fixture, so the binding must too",
        );
        let file = case["file"].as_str().unwrap();
        let path = format!("{fixtures_dir}{file}");
        let bytes = std::fs::read(&path).expect("fixture file");
        // The probe pinned the binary content; a drift here means the
        // generator was rerun without recapturing the control.
        let sha = format!("{:x}", Sha256::digest(&bytes));
        assert_eq!(sha, case["sha256"].as_str().unwrap(), "{id}: sha drift");

        // The binding takes a bounded percent-encoded `data:image/png,...`
        // URL; feed the exact bytes to it to mirror the host path.
        let src = percent_encoded_png_data_url(&bytes);
        let (width, height, rgba) =
            decode_png_data_url(&src).unwrap_or_else(|err| panic!("{id}: {err}"));
        assert_eq!(
            u64::from(width),
            case["width"].as_u64().unwrap(),
            "{id}: width"
        );
        assert_eq!(
            u64::from(height),
            case["height"].as_u64().unwrap(),
            "{id}: height"
        );
        let expected: Vec<u8> = case["rgba"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| u8::try_from(v.as_u64().unwrap()).unwrap())
            .collect();
        assert_eq!(rgba.len(), expected.len(), "{id}: rgba length");
        assert_eq!(rgba, expected, "{id}: byte-exact rgba vs Chrome 158");
    }
}

/// Encode the PNG bytes as the binding's inline PNG source format: every byte
/// as `%HH`, after `data:image/png,`. No base64, no header options.
fn percent_encoded_png_data_url(bytes: &[u8]) -> String {
    let mut url = String::with_capacity("data:image/png,".len() + bytes.len() * 3);
    url.push_str("data:image/png,");
    use std::fmt::Write;
    for byte in bytes {
        write!(&mut url, "%{byte:02X}").unwrap();
    }
    url
}
