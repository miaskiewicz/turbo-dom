//! Chrome 158 `CanvasImageSource` parity for host-attested `blob:` URL
//! images (miaskiewicz/turbo-dom#673).
//!
//! The admission lives at the layout boundary
//! ([`turbo_dom_layout::image::admits_blob_mime_bytes`]) and the lookup +
//! same-origin check live in the per-document blob registry
//! ([`turbo_dom_parser::rtdom::blob_registry::BlobRegistry`]). This test
//! exercises the full shape end to end:
//!
//! 1. Register a blob same-origin on a document's registry.
//! 2. Resolve `blob:origin/uuid` through the registry — looks up the entry,
//!    then feeds `(mime, bytes)` through `admits_blob_mime_bytes`.
//! 3. For admitted PNG: pass to the shared [`turbo_dom_layout::image::PngFrame`]
//!    decoder — the same path wave-1 (short `PLTE` / `IEND` normalize) and
//!    wave-2 (RGB16 / RGBA16 widening) gate against Chrome 158's
//!    `CanvasImageSource` oracles, so the admitted PNG decodes byte-exactly.
//! 4. For admitted SVG: pass to [`turbo_dom_layout::svg::rasterize`] at
//!    `scale = 1` / `Oversize::Reject` — the wave-4 static-SVG contract
//!    oracles already pin these pixels.
//! 5. For rejected cases (cross-origin, revoked, unregistered, non-image
//!    MIME, SVG with `<script>`) the admission chain returns `None` and
//!    nothing is painted.
//!
//! The Chrome 158 fixture
//! `crates/turbo-dom-raster/tests/fixtures/image_blob_url_chrome158.json`
//! (captured by `scripts/image-blob-url-chrome-control.mjs` against the
//! pinned 158.0.8127.88 binary) drives
//! [`every_fixture_case_matches_chrome_158`] in this file: each admitted
//! case's pixels compare byte-for-byte against Chrome's `drawImage` +
//! `getImageData`, each rejected case's admission chain returns `None`.

use std::sync::Arc;

use serde_json::Value;
use turbo_dom_layout::image::{
    admits_blob_mime_bytes, decode_png_rgba, AdmittedBlobImage, PngBudget, PngFrame,
};
use turbo_dom_layout::svg::{rasterize, Oversize};
use turbo_dom_parser::rtdom::blob_registry::BlobRegistry;

/// 1x1 opaque-green PNG (filter-zero scanline `00 00 80 00`, deflated),
/// shared with the layout-side admission unit tests. Decoded, it is a single
/// RGB pixel `#008000`.
const TINY_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0x60, 0x68, 0x60, 0x00,
    0x00, 0x01, 0x04, 0x00, 0x81, 0x4E, 0x0B, 0x14, 0x09, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// 4x4 solid-blue SVG (satisfies the static-SVG contract).
const TINY_SVG: &[u8] =
    b"<svg xmlns='http://www.w3.org/2000/svg' width='4' height='4'><rect width='4' height='4' fill='#0000ff'/></svg>";

fn arc(bytes: &[u8]) -> Arc<[u8]> {
    Arc::from(bytes.to_vec().into_boxed_slice())
}

fn resolve(reg: &BlobRegistry, url: &str) -> Option<AdmittedBlobImage> {
    let entry = reg.lookup(url)?;
    admits_blob_mime_bytes(&entry.mime, &entry.bytes)
}

#[test]
fn admitted_png_blob_decodes_to_the_green_pixel() {
    let mut reg = BlobRegistry::new();
    reg.register(
        "png-uuid",
        "https://example.test",
        "image/png",
        arc(TINY_PNG),
    )
    .expect("register png");
    let admitted = resolve(&reg, "blob:https://example.test/png-uuid").expect("admit");
    let bytes = match admitted {
        AdmittedBlobImage::Png(b) => b,
        AdmittedBlobImage::Svg(_) => panic!("expected PNG variant"),
    };
    // Routes through the shared decode that wave-1 / wave-2 already gate
    // against Chrome 158's `CanvasImageSource` oracles.
    let frame = PngFrame::decode(&bytes, PngBudget::ImageCrate).expect("decode");
    assert_eq!((frame.width, frame.height), (1, 1));
    assert_eq!(frame.samples, vec![0x00, 0x80, 0x00]);
    let rgba = decode_png_rgba(&bytes).expect("rgba decode");
    assert_eq!(rgba.rgba, vec![0x00, 0x80, 0x00, 0xFF]);
}

#[test]
fn admitted_svg_blob_rasterizes_solid_blue() {
    let mut reg = BlobRegistry::new();
    reg.register(
        "svg-uuid",
        "https://example.test",
        "image/svg+xml",
        arc(TINY_SVG),
    )
    .expect("register svg");
    let admitted = resolve(&reg, "blob:https://example.test/svg-uuid").expect("admit");
    let bytes = match admitted {
        AdmittedBlobImage::Svg(b) => b,
        AdmittedBlobImage::Png(_) => panic!("expected SVG variant"),
    };
    // The shared rasterizer at `scale = 1` / `Oversize::Reject` is the one
    // wave-4 gates. A 4x4 fill-blue SVG rasterizes to 16 blue pixels.
    let image = rasterize(&bytes, 1.0, Oversize::Reject).expect("rasterize");
    assert_eq!((image.width, image.height), (4, 4));
    for px in image.rgba.as_chunks::<4>().0 {
        assert_eq!(*px, [0x00, 0x00, 0xFF, 0xFF]);
    }
}

#[test]
fn cross_origin_blob_url_does_not_resolve() {
    // A blob registered under origin A is not reachable through a `blob:B/uuid`
    // URL (same-origin policy).
    let mut reg = BlobRegistry::new();
    reg.register("u", "https://a.test", "image/png", arc(TINY_PNG))
        .expect("register");
    assert!(resolve(&reg, "blob:https://b.test/u").is_none());
    // Port-mismatch: Chrome treats a different port as a different origin.
    assert!(resolve(&reg, "blob:https://a.test:8443/u").is_none());
    // Same-origin still works.
    assert!(resolve(&reg, "blob:https://a.test/u").is_some());
}

#[test]
fn revoked_blob_url_stops_resolving() {
    let mut reg = BlobRegistry::new();
    reg.register("u", "https://example.test", "image/png", arc(TINY_PNG))
        .expect("register");
    let url = "blob:https://example.test/u";
    assert!(resolve(&reg, url).is_some());
    assert!(reg.revoke("u"));
    assert!(resolve(&reg, url).is_none());
    // Double-revoke is a no-op false.
    assert!(!reg.revoke("u"));
}

#[test]
fn unregistered_uuid_does_not_resolve() {
    let reg = BlobRegistry::new();
    assert!(resolve(
        &reg,
        "blob:https://example.test/00000000-0000-0000-0000-000000000000"
    )
    .is_none());
}

#[test]
fn non_image_mime_rejects_at_the_layout_gate() {
    let mut reg = BlobRegistry::new();
    reg.register("u", "https://example.test", "text/plain", arc(b"hello"))
        .expect("register");
    assert!(resolve(&reg, "blob:https://example.test/u").is_none());
}

#[test]
fn image_jpeg_blob_stays_rejected() {
    // Even though the image crate decodes jpeg, the blob gate admits only
    // PNG + static SVG (the already-shipped waves); image/jpeg blobs fall
    // through until a later wave widens the gate.
    let mut reg = BlobRegistry::new();
    reg.register(
        "u",
        "https://example.test",
        "image/jpeg",
        arc(&[0xFF, 0xD8, 0xFF, 0xDB]),
    )
    .expect("register");
    assert!(resolve(&reg, "blob:https://example.test/u").is_none());
}

#[test]
fn svg_with_script_is_rejected_at_the_contract_gate() {
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg'><script>x=1</script><rect/></svg>";
    let mut reg = BlobRegistry::new();
    reg.register("u", "https://example.test", "image/svg+xml", arc(svg))
        .expect("register");
    assert!(resolve(&reg, "blob:https://example.test/u").is_none());
}

// ---- Chrome 158 fixture-driven parity check ----------------------------

/// Standard-base64 decode (RFC 4648), no whitespace tolerance.
fn b64_decode(s: &str) -> Vec<u8> {
    const TABLE: &[i8; 256] = &{
        let mut t = [-1i8; 256];
        let abc = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut i = 0;
        while i < abc.len() {
            t[abc[i] as usize] = i as i8;
            i += 1;
        }
        t
    };
    let bytes: Vec<u8> = s.bytes().filter(|&b| b != b'=').collect();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        let mut buf = [0u32; 4];
        for (i, b) in chunk.iter().enumerate() {
            let v = TABLE[*b as usize];
            assert!(v >= 0, "bad base64 byte");
            buf[i] = v as u32;
        }
        out.push(((buf[0] << 2) | (buf[1] >> 4)) as u8);
        if chunk.len() >= 3 {
            out.push((((buf[1] & 0xF) << 4) | (buf[2] >> 2)) as u8);
        }
        if chunk.len() >= 4 {
            out.push((((buf[2] & 0x3) << 6) | buf[3]) as u8);
        }
    }
    out
}

fn fixture() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/image_blob_url_chrome158.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("fixture json"))
        .expect("parse fixture")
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
fn every_fixture_case_matches_chrome_158() {
    let json = fixture();
    // Validate Chrome pin + probe pin: the fixture must be the one the
    // committed probe produced against the pinned 158.0.8127.88 binary.
    assert_eq!(json["browser"].as_str().unwrap(), "Chrome/158.0.8127.88");
    assert_eq!(
        json["executableSha256"].as_str().unwrap(),
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    let cases = json["cases"].as_array().expect("cases");
    assert!(cases.len() >= 5, "a handful of positive + negative cases");
    let origin = "https://example.test";
    let (mut admitted_n, mut rejected_n) = (0, 0);
    for case in cases {
        let id = case["id"].as_str().expect("id");
        let want_admitted = case["admitted"].as_bool().expect("admitted");
        let revoke = case["revoke"].as_bool().unwrap_or(false);
        let mut reg = BlobRegistry::new();
        let url;
        if let (Some(mime), Some(bytes64)) = (case["mime"].as_str(), case["bytesBase64"].as_str()) {
            let bytes = b64_decode(bytes64);
            let uuid = id;
            reg.register(uuid, origin, mime, arc(&bytes))
                .expect("register");
            if revoke {
                reg.revoke(uuid);
            }
            url = format!("blob:{origin}/{uuid}");
        } else {
            // Unregistered-UUID case: the probe never attested, so the
            // engine lookup must also miss.
            url = format!("blob:{origin}/missing-{id}");
        }
        let admitted = resolve(&reg, &url);
        assert_eq!(
            admitted.is_some(),
            want_admitted,
            "{id}: admission must match the fixture label"
        );
        if !want_admitted {
            rejected_n += 1;
            continue;
        }
        let want_rgba = rgba_array(&case["rgba"]);
        let (want_w, want_h) = (
            case["width"].as_u64().expect("w") as u32,
            case["height"].as_u64().expect("h") as u32,
        );
        match admitted.unwrap() {
            AdmittedBlobImage::Png(bytes) => {
                let frame = PngFrame::decode(&bytes, PngBudget::ImageCrate)
                    .unwrap_or_else(|| panic!("{id}: PNG decode"));
                assert_eq!((frame.width, frame.height), (want_w, want_h), "{id}: w/h");
                let rgba = decode_png_rgba(&bytes).expect("rgba");
                assert_eq!(rgba.rgba, want_rgba, "{id}: rgba");
            }
            AdmittedBlobImage::Svg(bytes) => {
                let image = rasterize(&bytes, 1.0, Oversize::Reject)
                    .unwrap_or_else(|| panic!("{id}: SVG rasterize"));
                assert_eq!((image.width, image.height), (want_w, want_h), "{id}: w/h");
                assert_eq!(image.rgba, want_rgba, "{id}: rgba");
            }
        }
        admitted_n += 1;
    }
    assert!(admitted_n >= 2, "at least one PNG + one SVG admit");
    assert!(rejected_n >= 3, "cross-origin / revoked / etc. rejects");
}

#[test]
fn malformed_blob_url_does_not_resolve() {
    let mut reg = BlobRegistry::new();
    reg.register("u", "https://example.test", "image/png", arc(TINY_PNG))
        .expect("register");
    for url in [
        "not a url",
        "http://example.test/u",
        "blob:",
        "blob:no-slash",
        "blob:/u",
        "blob:https://example.test/",
    ] {
        assert!(resolve(&reg, url).is_none(), "{url}");
    }
}
