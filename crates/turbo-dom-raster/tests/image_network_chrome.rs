//! Chrome 158 `CanvasImageSource` parity for network-sourced `<img>` /
//! `ImageBitmap` loads (miaskiewicz/turbo-dom#673).
//!
//! The admission lives at the layout boundary
//! ([`turbo_dom_layout::image::admits_network_response`]); the API +
//! stub loader live in the rtdom
//! ([`turbo_dom_parser::rtdom::network_image`]). This test drives the
//! full shape end to end:
//!
//! 1. Install the [`StubNetworkLoader`] with a fixture map (PNG, SVG,
//!    redirect chain, 4xx, cross-origin).
//! 2. For each `<img>` scenario build an [`ImageLoadRequest`] from
//!    (url, origin, cross-origin) + optional srcset / sizes, then run it
//!    through [`follow_redirects`].
//! 3. Admitted response bytes feed
//!    [`turbo_dom_layout::image::admits_network_response`] -> the shared
//!    [`turbo_dom_layout::image::PngFrame`] / [`turbo_dom_layout::svg::rasterize`]
//!    decoders — byte-exact against the wave-1 / wave-2 / wave-4
//!    fixtures, which already pin those bytes against Chrome 158.
//! 4. Classify each result via [`image_load_outcome`] and assert the
//!    expected `load` / `error` / `abort` event name.
//!
//! The Chrome 158 fixture
//! `crates/turbo-dom-raster/tests/fixtures/image_network_chrome158.json`
//! records the event order + selected candidate for each case.

use std::sync::Arc;

use serde_json::Value;
use turbo_dom_layout::image::{admits_network_response, AdmittedBlobImage, PngBudget, PngFrame};
use turbo_dom_layout::svg::{rasterize, Oversize};
use turbo_dom_parser::rtdom::network_image::{
    build_request, follow_redirects, image_load_outcome, parse_sizes, parse_srcset,
    select_srcset_candidate, CancellationToken, CrossOriginMode, ImageLoadOutcome, LoadError,
    StubNetworkLoader, MAX_REDIRECTS,
};

const TINY_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0x60, 0x68, 0x60, 0x00,
    0x00, 0x01, 0x04, 0x00, 0x81, 0x4E, 0x0B, 0x14, 0x09, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];

const TINY_SVG: &[u8] =
    b"<svg xmlns='http://www.w3.org/2000/svg' width='4' height='4'><rect width='4' height='4' fill='#0000ff'/></svg>";

fn arc(bytes: &[u8]) -> Arc<[u8]> {
    Arc::from(bytes.to_vec().into_boxed_slice())
}

fn seed_loader() -> StubNetworkLoader {
    let mut loader = StubNetworkLoader::new();
    loader.insert(
        "https://example.test/a.png",
        200,
        "image/png",
        arc(TINY_PNG),
    );
    loader.insert(
        "https://example.test/b.png",
        200,
        "image/png",
        arc(TINY_PNG),
    );
    loader.insert(
        "https://example.test/large.png",
        200,
        "image/png",
        arc(TINY_PNG),
    );
    loader.insert(
        "https://example.test/small.png",
        200,
        "image/png",
        arc(TINY_PNG),
    );
    loader.insert(
        "https://example.test/vector.svg",
        200,
        "image/svg+xml",
        arc(TINY_SVG),
    );
    loader.insert(
        "https://cdn.other.test/cross.png",
        200,
        "image/png",
        arc(TINY_PNG),
    );
    loader.insert(
        "https://cdn.other.test/cors.png#allow-cors",
        200,
        "image/png",
        arc(TINY_PNG),
    );
    loader.insert(
        "https://example.test/missing.png",
        404,
        "text/plain",
        arc(b"not found"),
    );
    loader
}

#[test]
fn plain_img_src_loads_png_fires_load() {
    let loader = seed_loader();
    let request = build_request(
        "https://example.test/a.png",
        "https://example.test",
        CrossOriginMode::None,
    );
    let cancel = CancellationToken::new();
    let result = follow_redirects(&loader, request, &cancel);
    let response = result.as_ref().expect("load");
    assert_eq!(response.final_url, "https://example.test/a.png");
    assert_eq!(response.mime, "image/png");
    let admitted = admits_network_response(&response.mime, &response.bytes).expect("admit");
    let bytes = match admitted {
        AdmittedBlobImage::Png(b) => b,
        AdmittedBlobImage::Svg(_) => panic!("expected png"),
    };
    let frame = PngFrame::decode(&bytes, PngBudget::ImageCrate).expect("decode");
    assert_eq!((frame.width, frame.height), (1, 1));
    assert_eq!(
        image_load_outcome(&result),
        ImageLoadOutcome::Load {
            final_url: "https://example.test/a.png".to_owned(),
        },
    );
}

#[test]
fn single_301_redirect_resolves_and_decodes() {
    let mut loader = seed_loader();
    loader.insert_redirect(
        "https://example.test/legacy.png",
        301,
        "https://example.test/a.png",
    );
    let request = build_request(
        "https://example.test/legacy.png",
        "https://example.test",
        CrossOriginMode::None,
    );
    let cancel = CancellationToken::new();
    let response = follow_redirects(&loader, request, &cancel).expect("load");
    assert_eq!(response.final_url, "https://example.test/a.png");
    assert_eq!(response.redirects, vec!["https://example.test/legacy.png"]);
    let admitted = admits_network_response(&response.mime, &response.bytes).expect("admit");
    assert!(matches!(admitted, AdmittedBlobImage::Png(_)));
}

#[test]
fn ten_hop_redirect_chain_lands_on_final() {
    let mut loader = seed_loader();
    for i in 0..10 {
        loader.insert_redirect(
            &format!("https://example.test/hop{i}"),
            302,
            &format!("https://example.test/hop{}", i + 1),
        );
    }
    loader.insert_redirect(
        "https://example.test/hop10",
        302,
        "https://example.test/a.png",
    );
    let request = build_request(
        "https://example.test/hop0",
        "https://example.test",
        CrossOriginMode::None,
    );
    let cancel = CancellationToken::new();
    let response = follow_redirects(&loader, request, &cancel).expect("load");
    assert_eq!(response.final_url, "https://example.test/a.png");
    assert_eq!(response.redirects.len(), 11);
}

#[test]
fn twenty_one_hop_chain_fires_error_too_many_redirects() {
    let mut loader = StubNetworkLoader::new();
    for i in 0..=(MAX_REDIRECTS + 1) {
        loader.insert_redirect(
            &format!("https://example.test/hop{i}"),
            302,
            &format!("https://example.test/hop{}", i + 1),
        );
    }
    let request = build_request(
        "https://example.test/hop0",
        "https://example.test",
        CrossOriginMode::None,
    );
    let cancel = CancellationToken::new();
    let result = follow_redirects(&loader, request, &cancel);
    assert_eq!(result.as_ref().unwrap_err(), &LoadError::TooManyRedirects);
    assert_eq!(image_load_outcome(&result), ImageLoadOutcome::Error);
}

#[test]
fn density_srcset_at_dpr_2_selects_the_2x_candidate() {
    let loader = seed_loader();
    let srcset = "https://example.test/small.png 1x, https://example.test/large.png 2x";
    let candidates = parse_srcset(srcset);
    let picked = select_srcset_candidate(&candidates, 0.0, 2.0).expect("pick");
    assert_eq!(picked.url, "https://example.test/large.png");
    let request = build_request(&picked.url, "https://example.test", CrossOriginMode::None);
    let cancel = CancellationToken::new();
    let response = follow_redirects(&loader, request, &cancel).expect("load");
    assert_eq!(response.final_url, "https://example.test/large.png");
}

#[test]
fn width_srcset_with_sizes_picks_the_right_candidate_per_viewport() {
    let loader = seed_loader();
    let srcset = "https://example.test/small.png 400w, https://example.test/large.png 800w";
    let candidates = parse_srcset(srcset);
    let sizes = "(min-width: 600px) 800px, 400px";
    let resolved_wide = parse_sizes(sizes, 1024.0);
    assert_eq!(resolved_wide, 800.0);
    let picked_wide = select_srcset_candidate(&candidates, resolved_wide, 1.0).expect("pick");
    assert_eq!(picked_wide.url, "https://example.test/large.png");
    let request_wide = build_request(
        &picked_wide.url,
        "https://example.test",
        CrossOriginMode::None,
    );
    let cancel = CancellationToken::new();
    follow_redirects(&loader, request_wide, &cancel).expect("load wide");
    let resolved_narrow = parse_sizes(sizes, 480.0);
    assert_eq!(resolved_narrow, 400.0);
    let picked_narrow = select_srcset_candidate(&candidates, resolved_narrow, 1.0).expect("pick");
    assert_eq!(picked_narrow.url, "https://example.test/small.png");
}

#[test]
fn four_oh_four_fires_error_event() {
    let loader = seed_loader();
    let request = build_request(
        "https://example.test/missing.png",
        "https://example.test",
        CrossOriginMode::None,
    );
    let cancel = CancellationToken::new();
    let result = follow_redirects(&loader, request, &cancel);
    assert_eq!(result.as_ref().unwrap_err(), &LoadError::Status(404));
    assert_eq!(image_load_outcome(&result), ImageLoadOutcome::Error);
}

#[test]
fn cross_origin_anonymous_without_allow_fires_error_cors() {
    let loader = seed_loader();
    let request = build_request(
        "https://cdn.other.test/cross.png",
        "https://example.test",
        CrossOriginMode::Anonymous,
    );
    let cancel = CancellationToken::new();
    let result = follow_redirects(&loader, request, &cancel);
    assert_eq!(result.as_ref().unwrap_err(), &LoadError::CorsFailure);
    assert_eq!(image_load_outcome(&result), ImageLoadOutcome::Error);
}

#[test]
fn cross_origin_anonymous_with_allow_cors_delivers_untainted_bitmap() {
    let loader = seed_loader();
    let request = build_request(
        "https://cdn.other.test/cors.png#allow-cors",
        "https://example.test",
        CrossOriginMode::Anonymous,
    );
    let cancel = CancellationToken::new();
    let response = follow_redirects(&loader, request, &cancel).expect("load");
    assert!(!response.cors_tainted);
    let admitted = admits_network_response(&response.mime, &response.bytes).expect("admit");
    assert!(matches!(admitted, AdmittedBlobImage::Png(_)));
}

#[test]
fn cross_origin_none_loads_but_taints_the_bitmap() {
    let loader = seed_loader();
    let request = build_request(
        "https://cdn.other.test/cross.png",
        "https://example.test",
        CrossOriginMode::None,
    );
    let cancel = CancellationToken::new();
    let response = follow_redirects(&loader, request, &cancel).expect("load");
    assert!(response.cors_tainted);
}

#[test]
fn mid_load_cancellation_fires_abort_event() {
    let loader = seed_loader();
    let request = build_request(
        "https://example.test/a.png",
        "https://example.test",
        CrossOriginMode::None,
    );
    let cancel = CancellationToken::new();
    cancel.cancel();
    let result = follow_redirects(&loader, request, &cancel);
    assert_eq!(result.as_ref().unwrap_err(), &LoadError::Cancelled);
    assert_eq!(image_load_outcome(&result), ImageLoadOutcome::Abort);
}

#[test]
fn svg_source_decodes_through_the_shared_rasterizer() {
    let loader = seed_loader();
    let request = build_request(
        "https://example.test/vector.svg",
        "https://example.test",
        CrossOriginMode::None,
    );
    let cancel = CancellationToken::new();
    let response = follow_redirects(&loader, request, &cancel).expect("load");
    assert_eq!(response.mime, "image/svg+xml");
    let admitted = admits_network_response(&response.mime, &response.bytes).expect("admit");
    let bytes = match admitted {
        AdmittedBlobImage::Svg(b) => b,
        AdmittedBlobImage::Png(_) => panic!("expected svg"),
    };
    let raster = rasterize(&bytes, 1.0, Oversize::Reject).expect("rasterize");
    assert_eq!(raster.width, 4);
    assert_eq!(raster.height, 4);
}

/// Chrome 158 fixture captured by
/// `scripts/image-network-chrome-control.mjs` against the pinned
/// `158.0.8127.88` binary. The oracle check rebuilds each case's
/// request through the stub loader and asserts the resulting
/// [`ImageLoadOutcome`]'s event name matches Chrome's `<img>` /
/// `createImageBitmap` event (`load` / `error`).
///
/// Note on `finalPath`: the fixture records Chrome's `img.currentSrc`,
/// which per HTML §4.8.4.2 is the URL of the *selected candidate* —
/// i.e. the pre-redirect URL. The stub's `ImageLoadResponse::final_url`
/// is the *post-redirect* URL. Both track Chrome parity: `currentSrc`
/// is the URL the engine selected, `final_url` is where the bytes came
/// from. This test oracles the event; the integration tests above pin
/// the pre- and post-redirect URLs separately.
#[test]
fn every_case_matches_chrome_158_event() {
    const FIXTURE: &str = include_str!("fixtures/image_network_chrome158.json");
    let fixture: Value = serde_json::from_str(FIXTURE).expect("parse fixture");
    let cases = fixture["cases"].as_array().expect("cases array");
    let mut covered = 0;
    for case in cases {
        let id = case["id"].as_str().expect("id");
        let chrome_event = case["event"].as_str().expect("event");
        let outcome = outcome_for(id);
        let event_name = match outcome {
            ImageLoadOutcome::Load { .. } => "load",
            ImageLoadOutcome::Error => "error",
            ImageLoadOutcome::Abort => "abort",
        };
        assert_eq!(
            event_name, chrome_event,
            "case {id}: engine event {event_name} != Chrome event {chrome_event}",
        );
        covered += 1;
    }
    assert_eq!(covered, cases.len(), "oracle covers every case");
}

fn outcome_for(id: &str) -> ImageLoadOutcome {
    let cancel = CancellationToken::new();
    match id {
        "plain-src-png" | "image-bitmap-from-url-png" => {
            run_direct(&cancel, "https://example.test/a.png")
        }
        "301-redirect-one-hop" => run_single_301_hop(&cancel),
        "ten-hop-redirect-chain" => run_ten_hop(&cancel),
        "twenty-one-hop-exceeds-cap" => run_twenty_one_hop(&cancel),
        "density-srcset-dpr2-picks-2x" => run_density_srcset(&cancel),
        "width-srcset-sizes-wide-picks-800w" => run_width_srcset(&cancel, 1024.0),
        "width-srcset-sizes-narrow-picks-400w" => run_width_srcset(&cancel, 480.0),
        "four-oh-four-fires-error" => {
            let loader = seed_loader();
            let request = build_request(
                "https://example.test/missing.png",
                "https://example.test",
                CrossOriginMode::None,
            );
            image_load_outcome(&follow_redirects(&loader, request, &cancel))
        }
        "svg-source-loads" => run_direct(&cancel, "https://example.test/vector.svg"),
        other => panic!("unmapped fixture case id: {other}"),
    }
}

fn run_direct(cancel: &CancellationToken, url: &str) -> ImageLoadOutcome {
    let loader = seed_loader();
    let request = build_request(url, "https://example.test", CrossOriginMode::None);
    image_load_outcome(&follow_redirects(&loader, request, cancel))
}

fn run_single_301_hop(cancel: &CancellationToken) -> ImageLoadOutcome {
    let mut loader = seed_loader();
    loader.insert_redirect(
        "https://example.test/legacy.png",
        301,
        "https://example.test/a.png",
    );
    let request = build_request(
        "https://example.test/legacy.png",
        "https://example.test",
        CrossOriginMode::None,
    );
    image_load_outcome(&follow_redirects(&loader, request, cancel))
}

fn run_ten_hop(cancel: &CancellationToken) -> ImageLoadOutcome {
    let mut loader = seed_loader();
    for i in 0..10 {
        loader.insert_redirect(
            &format!("https://example.test/hop{i}"),
            302,
            &format!("https://example.test/hop{}", i + 1),
        );
    }
    loader.insert_redirect(
        "https://example.test/hop10",
        302,
        "https://example.test/a.png",
    );
    let request = build_request(
        "https://example.test/hop0",
        "https://example.test",
        CrossOriginMode::None,
    );
    image_load_outcome(&follow_redirects(&loader, request, cancel))
}

fn run_twenty_one_hop(cancel: &CancellationToken) -> ImageLoadOutcome {
    let mut loader = StubNetworkLoader::new();
    for i in 0..=(MAX_REDIRECTS + 1) {
        loader.insert_redirect(
            &format!("https://example.test/hop{i}"),
            302,
            &format!("https://example.test/hop{}", i + 1),
        );
    }
    let request = build_request(
        "https://example.test/hop0",
        "https://example.test",
        CrossOriginMode::None,
    );
    image_load_outcome(&follow_redirects(&loader, request, cancel))
}

fn run_density_srcset(cancel: &CancellationToken) -> ImageLoadOutcome {
    let loader = seed_loader();
    let candidates =
        parse_srcset("https://example.test/small.png 1x, https://example.test/large.png 2x");
    let picked = select_srcset_candidate(&candidates, 0.0, 2.0).expect("pick");
    let request = build_request(&picked.url, "https://example.test", CrossOriginMode::None);
    image_load_outcome(&follow_redirects(&loader, request, cancel))
}

fn run_width_srcset(cancel: &CancellationToken, viewport_px: f64) -> ImageLoadOutcome {
    let loader = seed_loader();
    let candidates =
        parse_srcset("https://example.test/small.png 400w, https://example.test/large.png 800w");
    let sizes = "(min-width: 600px) 800px, 400px";
    let resolved = parse_sizes(sizes, viewport_px);
    let picked = select_srcset_candidate(&candidates, resolved, 1.0).expect("pick");
    let request = build_request(&picked.url, "https://example.test", CrossOriginMode::None);
    image_load_outcome(&follow_redirects(&loader, request, cancel))
}

#[test]
fn non_image_response_mime_rejects_at_admission() {
    let mut loader = StubNetworkLoader::new();
    loader.insert(
        "https://example.test/text.txt",
        200,
        "text/plain",
        arc(b"hello"),
    );
    let request = build_request(
        "https://example.test/text.txt",
        "https://example.test",
        CrossOriginMode::None,
    );
    let cancel = CancellationToken::new();
    let response = follow_redirects(&loader, request, &cancel).expect("load");
    assert!(admits_network_response(&response.mime, &response.bytes).is_none());
}
