//! Chrome 158 `CanvasImageSource` parity for `data:image/svg+xml[;base64],…`
//! URIs (turbo-dom#673).
//!
//! Admission runs at the layout boundary
//! ([`turbo_dom_layout::image::admits_svg_data_uri`]): only static-SVG data
//! URIs pass (no `<script>`, no SMIL `<animate*>` / `<set>`, no
//! `<foreignObject>`, no CSS `filter` / `backdrop-filter`, every `href` is a
//! local fragment or another `data:` URI). For every admitted case the
//! shared rasterizer ([`turbo_dom_layout::svg::rasterize`] at `scale = 1`,
//! `Oversize::Reject`) must paint the same RGBA bytes Chrome 158 wrote with
//! `drawImage` + `getImageData`. For every rejected case the admission
//! predicate returns `None` — we do not compare pixels there (Chrome still
//! draws them, our rasterizer does not).
//!
//! Capture: `scripts/image-svg-data-uri-chrome-control.mjs` against the
//! release Chrome 158 binary.
use serde_json::Value;
use std::path::PathBuf;
use turbo_dom_layout::image::admits_svg_data_uri;
use turbo_dom_layout::svg::{rasterize, Oversize};

fn fixture() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/image_svg_data_uri_chrome158.json");
    serde_json::from_str(&std::fs::read_to_string(&path).expect("fixture json")).unwrap()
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
fn every_admitted_svg_data_uri_decodes_to_the_chrome_158_pixels() {
    let json = fixture();
    let cases = json["cases"].as_array().expect("cases");
    assert!(cases.len() >= 6, "4 admit + 4 reject");
    let (mut admitted, mut rejected) = (0, 0);
    for case in cases {
        let id = case["id"].as_str().expect("id");
        let uri = case["uri"].as_str().expect("uri");
        let want_admitted = case["admitted"].as_bool().expect("admitted");
        let admitted_bytes = admits_svg_data_uri(uri);
        assert_eq!(
            admitted_bytes.is_some(),
            want_admitted,
            "{id}: admission must match the fixture label"
        );
        if !want_admitted {
            rejected += 1;
            continue;
        }
        let bytes = admitted_bytes.unwrap();
        let image = rasterize(&bytes, 1.0, Oversize::Reject)
            .unwrap_or_else(|| panic!("{id}: static SVG must rasterize"));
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
    }
    assert_eq!((admitted, rejected), (4, 4));
}

#[test]
fn admission_rejects_a_non_svg_data_uri() {
    // A sanity rail: an `image/png` data URI must never slip through the SVG
    // admission, even if it carries `<rect>`-looking bytes by coincidence.
    assert!(admits_svg_data_uri("data:image/png;base64,iVBORw0KGgo=").is_none());
    assert!(admits_svg_data_uri("data:text/plain,hello").is_none());
    assert!(admits_svg_data_uri("http://example.com/x.svg").is_none());
}
