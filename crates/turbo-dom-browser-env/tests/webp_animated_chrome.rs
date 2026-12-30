//! Chrome 158 parity for animated WebP container decode (turbo-dom#673,
//! animated WebP slice).
//!
//! The oracle `tests/fixtures/webp_animated_chrome158.json` is captured
//! straight from Chrome 158 by `scripts/webp-animated-chrome-control.mjs`
//! and pins, per frame:
//!   - the canvas size,
//!   - the `repetitionCount` (derived from WebP `loop_count`),
//!   - the `durationMs` (ANMF duration field, ms on the wire — Chrome
//!     reports it as `VideoFrame.duration / 1000`),
//!   - every composited RGBA byte Chrome's `ImageDecoder` emits (straight
//!     alpha, via WebGL2 no-premul readback).
//!
//! The Rust side goes through `decode_animated_webp`, which parses RIFF /
//! VP8X / ANIM / ANMF, hands each ANMF sub-image's bytes to the `image`
//! crate's WebP codec (same single-frame path a still WebP would take),
//! and composites with libwebp's integer blend reciprocal + the spec's
//! disposal rule. No V8 required.
use std::path::Path;
use turbo_dom_browser_env::image_webp_anim::{
    decode_animated_webp, AnimatedWebpFrames, WebpBlend, WebpDispose,
};

#[test]
fn every_animated_webp_decodes_to_the_chrome_158_frames() {
    let control: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/webp_animated_chrome158.json"
    ))
    .unwrap();
    assert_eq!(control["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    let cases = control["cases"].as_array().expect("cases");
    assert!(cases.len() >= 8, "slice requires >=8 Chrome cases");

    // The fixture WebPs live beside the Chrome JSON under tests/fixtures/.
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures");

    let mut case_count = 0usize;
    for case in cases {
        let id = case["id"].as_str().expect("id");
        let file = case["file"].as_str().expect("file");
        let bytes = std::fs::read(fixture_root.join(file))
            .unwrap_or_else(|_| panic!("{id}: fixture bytes"));
        let expected_sha = case["sha256"].as_str().expect("sha256");
        let actual_sha = sha256_hex(&bytes);
        assert_eq!(expected_sha, actual_sha, "{id} sha256 drifted from the probe");

        let decoded: AnimatedWebpFrames =
            decode_animated_webp(&bytes).unwrap_or_else(|e| panic!("{id}: decode: {e:?}"));

        let expected_w = case["canvasWidth"].as_u64().unwrap() as u32;
        let expected_h = case["canvasHeight"].as_u64().unwrap() as u32;
        assert_eq!(decoded.canvas_width, expected_w, "{id} canvas w");
        assert_eq!(decoded.canvas_height, expected_h, "{id} canvas h");

        let frames = case["frames"].as_array().expect("frames");
        assert_eq!(
            decoded.frames.len(),
            frames.len(),
            "{id} frame count"
        );
        assert_eq!(
            case["frameCount"].as_u64().unwrap() as usize,
            decoded.frames.len(),
            "{id} frameCount agrees with frames.len()"
        );

        // repetitionCount contract: WebP `loop_count` 0 → infinite (Chrome:
        // Infinity, serialised as -1 here); otherwise one play plus
        // `loop_count - 1` repetitions.
        let expected_rep = case["repetitionCount"]
            .as_i64()
            .expect("repetitionCount");
        let computed_rep = if decoded.loop_count == 0 {
            -1i64
        } else {
            i64::from(decoded.loop_count) - 1
        };
        assert_eq!(expected_rep, computed_rep, "{id} repetitionCount");

        for (idx, (frame, expected)) in decoded.frames.iter().zip(frames.iter()).enumerate() {
            let fw = expected["width"].as_u64().unwrap() as u32;
            let fh = expected["height"].as_u64().unwrap() as u32;
            // Chrome's `displayWidth`/`displayHeight` on the decoded VideoFrame is
            // the full canvas size, so compare against decoded.canvas_* here.
            assert_eq!(fw, decoded.canvas_width, "{id} frame {idx} width");
            assert_eq!(fh, decoded.canvas_height, "{id} frame {idx} height");

            let expected_dur = expected["durationMs"].as_f64().unwrap() as u32;
            assert_eq!(
                frame.duration_ms, expected_dur,
                "{id} frame {idx} durationMs"
            );

            let expected_rgba: Vec<u8> = expected["rgba"]
                .as_array()
                .expect("rgba")
                .iter()
                .map(|v| v.as_u64().expect("u8") as u8)
                .collect();
            assert_eq!(
                frame.rgba.len(),
                expected_rgba.len(),
                "{id} frame {idx} rgba byte count"
            );
            assert_eq!(frame.rgba, expected_rgba, "{id} frame {idx} rgba");
        }

        // blend / disposal are container knobs; the Chrome probe has already
        // exercised them by composite output above. Here we also assert that
        // the module exposes both enums in a well-formed way for every frame.
        for frame in &decoded.frames {
            assert!(matches!(frame.blend, WebpBlend::AlphaBlend | WebpBlend::NoBlend));
            assert!(matches!(
                frame.disposal,
                WebpDispose::None | WebpDispose::DisposeToBackground
            ));
        }

        case_count += 1;
    }

    // Exact match to the slice's stated 8 cases — more is fine, fewer is not.
    assert!(case_count >= 8, "{case_count} cases decoded; need >=8");
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}
