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
//! The Chrome 158 fixture `image_blob_url_chrome158.json` is reserved for a
//! future offline capture with the pinned Chrome 158 binary (see
//! `scripts/image-blob-url-chrome-control.mjs`). Until it lands, byte-exact
//! Chrome parity holds transitively through the wave-1 / wave-2 / wave-4
//! PNG and SVG oracles the admission routes bytes through here.

use std::sync::Arc;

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
    reg.register("png-uuid", "https://example.test", "image/png", arc(TINY_PNG))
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
    reg.register("svg-uuid", "https://example.test", "image/svg+xml", arc(TINY_SVG))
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
    assert!(resolve(&reg, "blob:https://example.test/00000000-0000-0000-0000-000000000000").is_none());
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
