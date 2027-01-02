//! `ctx.filter` on 2D canvas (HTML WHATWG canvas spec §Filters; CSS Filter
//! Effects 1). Chrome 158 resolves each filter function to a Skia primitive and
//! composes them in authored order; this crate's [`canvas_filter_chain`]
//! matches the admitted surface byte-for-byte within f32 precision.
//!
//! Three filter families are admitted (see [`CanvasFilter`]):
//!
//! * `SkColorMatrix`: `grayscale`, `saturate`, `hue-rotate`. Per-pixel f32
//!   matrix multiply on straight-alpha sRGB (gamma-encoded) 0..1, clamp to
//!   `[0, 1]`, store each byte via Skia's `to_unorm` — round-half-up
//!   `trunc(v * 255 + 0.5)`.
//! * Component-transfer: `brightness` (slope only) and `contrast`
//!   (slope + intercept). Per-channel `clamp01(slope*C + intercept)`, stored
//!   via `(uint8)(v * 255)` (floor) matching Chrome's LUT quantization.
//! * `opacity`: `alpha_u8 = (uint8)(amount * 255)` (truncation) into
//!   `saveLayerAlpha`. Source premul is scaled with `SkDiv255Round` and the
//!   canvas readback unpremuls with `round((premul * 255 + alpha/2) / alpha)`.
//!
//! The parser rejects `blur()` and `drop-shadow()` outright — those map to
//! `SkBlurImageFilter` with a sigma → box-filter approximation whose kernel
//! size depends on Chrome's build-time tuning. `invert()` and `sepia()` also
//! route through `SkColorMatrix` in Chrome 158, but the pipeline carries per-byte
//! f32 drift at specific bytes (e.g. `invert(1.0)` on 220 produces 34, not
//! `255 - 220 = 35`) that makes byte-exact admission unreliable, so they are
//! rejected too. The fixture (`canvas_filter_chain_chrome158.json`) records
//! Chrome 158's output for each admitted filter plus three rejected rows, from
//! `scripts/canvas-filter-chain-chrome-control.mjs` captured with the software
//! raster (`--disable-gpu --disable-accelerated-2d-canvas
//! --disable-skia-runtime-opts`).

use turbo_dom_raster::{canvas_filter_chain, parse_canvas_filter_chain, Rgba8Buffer};

const FIXTURE: &str = include_str!("fixtures/canvas_filter_chain_chrome158.json");

fn read_u8_array(value: &serde_json::Value) -> Vec<u8> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| u8::try_from(v.as_u64().unwrap()).unwrap())
        .collect()
}

#[test]
fn every_admitted_case_matches_chrome_byte_for_byte() {
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
    assert_eq!(fixture["browser"].as_str().unwrap(), "158.0.8127.88");
    let cases = fixture["cases"].as_array().unwrap();
    let mut saw_admitted = 0;
    for case in cases {
        if !case["admit"].as_bool().unwrap() {
            continue;
        }
        let id = case["id"].as_str().unwrap();
        let filter_str = case["filter"].as_str().unwrap();
        let width = u32::try_from(case["width"].as_u64().unwrap()).unwrap();
        let height = u32::try_from(case["height"].as_u64().unwrap()).unwrap();
        let source = read_u8_array(&case["source"]);
        let expected = read_u8_array(&case["output"]);
        let filters = parse_canvas_filter_chain(filter_str).unwrap_or_else(|| {
            panic!("case `{id}`: parser rejected admitted filter `{filter_str}`")
        });
        let input = Rgba8Buffer {
            width,
            height,
            data: source,
        };
        let got = canvas_filter_chain(&input, &filters);
        assert_eq!(got.width, width);
        assert_eq!(got.height, height);
        assert_eq!(
            got.data, expected,
            "case `{id}` (filter `{filter_str}`) diverged from Chrome 158"
        );
        saw_admitted += 1;
    }
    // Lock the admitted surface: the fixture carries nine admitted rows.
    assert_eq!(saw_admitted, 9, "fixture must carry nine admitted rows");
}

#[test]
fn every_rejected_case_is_refused_by_the_parser() {
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let mut saw_rejected = 0;
    for case in cases {
        if case["admit"].as_bool().unwrap() {
            continue;
        }
        let id = case["id"].as_str().unwrap();
        let filter_str = case["filter"].as_str().unwrap();
        assert!(
            parse_canvas_filter_chain(filter_str).is_none(),
            "case `{id}` (filter `{filter_str}`) was admitted but must be rejected"
        );
        saw_rejected += 1;
    }
    assert_eq!(saw_rejected, 3, "fixture must carry three rejected rows");
}

#[test]
fn an_empty_filter_string_or_none_parses_as_an_empty_chain() {
    // Per the WHATWG canvas spec, `ctx.filter = "none"` clears the filter;
    // the empty string is also parsed as the identity chain so a caller can
    // feed `ctx.filter` through without an extra special case.
    for input in ["", " ", "none", "  none  "] {
        let parsed = parse_canvas_filter_chain(input).unwrap();
        assert!(
            parsed.is_empty(),
            "`{input:?}` must parse as the empty chain"
        );
    }
    // The empty chain leaves the source unchanged.
    let src = Rgba8Buffer {
        width: 2,
        height: 1,
        data: vec![255, 0, 0, 255, 0, 255, 0, 255],
    };
    let out = canvas_filter_chain(&src, &[]);
    assert_eq!(out.data, src.data);
}

#[test]
fn a_rad_angle_on_hue_rotate_parses_to_the_same_matrix_as_its_degree_form() {
    // CSS Angle: `hue-rotate(90deg)` and `hue-rotate(1.5707963rad)` are the
    // same rotation. The chain output must therefore agree byte-for-byte.
    let src = Rgba8Buffer {
        width: 4,
        height: 1,
        data: vec![
            255, 128, 64, 255, 32, 200, 100, 255, 10, 20, 30, 255, 240, 80, 160, 255,
        ],
    };
    let deg = parse_canvas_filter_chain("hue-rotate(90deg)").unwrap();
    let rad = parse_canvas_filter_chain("hue-rotate(1.5707963rad)").unwrap();
    assert_eq!(
        canvas_filter_chain(&src, &deg).data,
        canvas_filter_chain(&src, &rad).data
    );
}
