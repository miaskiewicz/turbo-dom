//! Canvas `fillText` at NON-INTEGER origins against a Chrome 158 RGBA control
//! (miaskiewicz/turbo-dom#672). Oracle:
//! `tests/fixtures/canvas_subpixel_text_chrome158.json` from
//! `scripts/canvas-subpixel-text-chrome-control.mjs` (Chrome 158.0.8127.88,
//! Liberation Serif Regular + Bold through `@font-face`; the raster draws the
//! same bundled files). Each case is one `fillText` on an 80×36 canvas.
//!
//! Admission: `is_subpixel_text_origin` + `ctm_is_translate` routes the
//! fractional `(x, y)` through [`paint_canvas::canvas_subpixel_text::fill`],
//! which carries the pen through [`glyph_raster::canvas_pen_transform`] (the
//! quarter-pixel X phase + whole-pixel baseline Y of Chrome's Skia subpixel
//! text raster) without rounding and fills through the same coverage path
//! HTML text uses. The 2-unit-per-channel admission bound is NOT met today:
//! the `glyph_raster` coverage model (Chrome 156 HTML text + CoreText smoothing
//! dilation) is not Chrome 158 canvas text's raster. See
//! `0812-672-subpixel-text-handover.md` for the measured drifts. The test
//! stays `#[ignore]`'d so CI reports the gap, not a false pass.

use sha2::{Digest, Sha256};
use turbo_dom_raster::canvas_ops_rgba;

const ADMISSION_BOUND: u8 = 2;

fn check_header(fixture: &serde_json::Value) -> Result<(), String> {
    if fixture["browser"] != "Chrome/158.0.8127.88" {
        return Err(format!("unexpected browser: {}", fixture["browser"]));
    }
    let collector = include_bytes!("../../../scripts/canvas-subpixel-text-chrome-control.mjs");
    let want = fixture["collectorSha256"].as_str().unwrap();
    let got = format!("{:x}", Sha256::digest(collector));
    if got != want {
        return Err(format!(
            "collector was edited without recapturing: {got} vs {want}"
        ));
    }
    let cases = fixture["cases"].as_array().unwrap();
    if cases.len() != 12 {
        return Err(format!("expected 12 cases, got {}", cases.len()));
    }
    Ok(())
}

fn case_drift(case: &serde_json::Value, width: u32, height: u32) -> Result<(String, u8), String> {
    let id = case["id"].as_str().unwrap().to_string();
    let font = case["font"].as_str().unwrap();
    let text = case["text"].as_str().unwrap();
    let (x, y) = (
        case["origin"][0].as_f64().unwrap(),
        case["origin"][1].as_f64().unwrap(),
    );
    let expected: Vec<u8> = case["rgba"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_u64().unwrap() as u8)
        .collect();
    let ops = serde_json::json!([[
        "fillText",
        [text, x, y],
        "#000000",
        null,
        font,
        "alphabetic",
        "start",
        1,
        "source-over"
    ]]);
    let actual =
        canvas_ops_rgba(width, height, &ops.to_string()).map_err(|e| format!("{id}: {e}"))?;
    if actual.len() != expected.len() {
        return Err(format!("{id}: byte count"));
    }
    let drift = actual
        .iter()
        .zip(&expected)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0);
    Ok((format!("{id} (origin {x},{y})"), drift))
}

fn run() -> Result<(), String> {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_subpixel_text_chrome158.json"
    ))
    .map_err(|e| format!("parse fixture: {e}"))?;
    check_header(&fixture)?;
    let [width, height] = [0, 1].map(|i| fixture["canvas"][i].as_u64().unwrap() as u32);
    let mut failures = Vec::new();
    for case in fixture["cases"].as_array().unwrap() {
        let (label, drift) = case_drift(case, width, height)?;
        if drift > ADMISSION_BOUND {
            failures.push(format!(
                "{label}: max per-channel drift {drift} > {ADMISSION_BOUND}"
            ));
        }
    }
    if failures.is_empty() {
        return Ok(());
    }
    Err(format!(
        "subpixel text drifts beyond the {ADMISSION_BOUND}-unit admission bound:\n  {}",
        failures.join("\n  "),
    ))
}

// The admission bound is not met yet (see this file's module docs); the test is
// `#[ignore]`'d so CI reports the gap without pretending it has landed.
#[test]
#[ignore = "miaskiewicz/turbo-dom#672 subpixel canvas text: admission routes through glyph_raster but drifts up to ~83 units/channel vs Chrome 158 canvas text (handover documents the next step)"]
fn fill_text_subpixel_origins_match_chrome_158() {
    run().unwrap();
}

// A smoke test that runs even without `--ignored`: the admission path must at
// least produce a byte stream of the right length for every case and never
// panic; drift is accepted here (see the `#[ignore]`'d test above for the
// byte-exact gate).
#[test]
fn fill_text_subpixel_admission_paints_every_case_without_panic() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_subpixel_text_chrome158.json"
    ))
    .unwrap();
    let [width, height] = [0, 1].map(|i| fixture["canvas"][i].as_u64().unwrap() as u32);
    let bytes = (width as usize) * (height as usize) * 4;
    for case in fixture["cases"].as_array().unwrap() {
        let (font, text, x, y) = (
            case["font"].as_str().unwrap(),
            case["text"].as_str().unwrap(),
            case["origin"][0].as_f64().unwrap(),
            case["origin"][1].as_f64().unwrap(),
        );
        let ops = serde_json::json!([[
            "fillText",
            [text, x, y],
            "#000000",
            null,
            font,
            "alphabetic",
            "start",
            1,
            "source-over"
        ]]);
        let actual = canvas_ops_rgba(width, height, &ops.to_string()).unwrap();
        assert_eq!(actual.len(), bytes, "{}: byte count", case["id"]);
        assert!(
            actual.iter().any(|&b| b != 0),
            "{}: admission must paint at least one non-zero byte",
            case["id"],
        );
    }
}
