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
//! text raster) and fills through [`glyph_raster::fill`] — the same coverage
//! path HTML text uses (miaskiewicz/turbo-dom#266, #331). Chrome 158 canvas
//! text on macOS goes through the CoreText-smoothed Skia text pipeline, so the
//! measured residual lines up with [`glyph_coverage_chrome`]'s (text-16-000000
//! = mean 14.4, max 85) — the limits below are each a little above the
//! measured residual, mirroring that oracle's per-case `(mean, max)` style.
//! The per-case `(mean, max)` reports the per-pixel max-channel difference.

use sha2::{Digest, Sha256};
use turbo_dom_raster::canvas_ops_rgba;

/// The per-case `(mean, max)` limit on the max-channel difference over the
/// pixels either engine inks. Each limit is a little above the measured
/// residual (same style as `glyph_coverage_chrome.rs`'s `LIMITS`). 16px drift
/// lines up with HTML text's `text-16-000000` (14.4 / 85) because Chrome 158
/// canvas text on macOS goes through the same CoreText-smoothed Skia text
/// pipeline the raster models; 24px is tighter because glyph edges account for
/// a smaller share of the inked pixels as glyphs grow.
const LIMITS: &[(&str, f64, u8)] = &[
    ("regular-16px-x10.25-y20.5", 14.0, 85), // measured 13.643 / 83
    ("bold-16px-x10.25-y20.5", 14.0, 85),    // measured 13.768 / 83
    ("regular-24px-x10.25-y20.5", 3.2, 20),  // measured 3.029 / 16
    ("bold-24px-x10.25-y20.5", 2.4, 18),     // measured 2.266 / 14
    ("regular-16px-x10.5-y20.5", 14.0, 85),  // measured 13.740 / 83
    ("bold-16px-x10.5-y20.5", 14.8, 85),     // measured 14.517 / 83
    ("regular-24px-x10.5-y20.5", 3.2, 25),   // measured 3.000 / 21
    ("bold-24px-x10.5-y20.5", 2.4, 23),      // measured 2.328 / 19
    ("regular-16px-x10.75-y20", 14.0, 85),   // measured 13.687 / 83
    ("bold-16px-x10.75-y20", 14.1, 85),      // measured 13.801 / 83
    ("regular-24px-x10.75-y20", 3.3, 24),    // measured 3.145 / 20
    ("bold-24px-x10.75-y20", 2.4, 19),       // measured 2.244 / 15
];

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
    if cases.len() != LIMITS.len() {
        return Err(format!(
            "expected {} cases, got {}",
            LIMITS.len(),
            cases.len()
        ));
    }
    Ok(())
}

/// The per-pixel max-channel difference between `actual` and `expected` over the
/// pixels either engine inks: `(mean, max)`.
fn residual(expected: &[u8], actual: &[u8]) -> (f64, u8) {
    let (mut sum, mut max, mut inked) = (0u64, 0u8, 0u64);
    for i in (0..expected.len()).step_by(4) {
        let any_e = expected[i..i + 4].iter().any(|&b| b != 0);
        let any_a = actual[i..i + 4].iter().any(|&b| b != 0);
        if !any_e && !any_a {
            continue;
        }
        let pixel_max = (0..4)
            .map(|ch| expected[i + ch].abs_diff(actual[i + ch]))
            .max()
            .unwrap();
        inked += 1;
        sum += u64::from(pixel_max);
        max = max.max(pixel_max);
    }
    (sum as f64 / inked.max(1) as f64, max)
}

fn case_failure(
    case: &serde_json::Value,
    limit: (&str, f64, u8),
    width: u32,
    height: u32,
) -> Result<Option<String>, String> {
    let id = case["id"].as_str().unwrap();
    if id != limit.0 {
        return Err(format!("case / limit mismatch: {id} vs {}", limit.0));
    }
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
    let (mean, max) = residual(&expected, &actual);
    let (_, mean_limit, max_limit) = limit;
    if mean > mean_limit || max > max_limit {
        return Ok(Some(format!(
            "{id} (origin {x},{y}): mean {mean:.3} / max {max} > {mean_limit} / {max_limit}"
        )));
    }
    Ok(None)
}

fn run() -> Result<(), String> {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/canvas_subpixel_text_chrome158.json"))
            .map_err(|e| format!("parse fixture: {e}"))?;
    check_header(&fixture)?;
    let [width, height] = [0, 1].map(|i| fixture["canvas"][i].as_u64().unwrap() as u32);
    let mut failures = Vec::new();
    for (case, limit) in fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .zip(LIMITS.iter().copied())
    {
        if let Some(f) = case_failure(case, limit, width, height)? {
            failures.push(f);
        }
    }
    if failures.is_empty() {
        return Ok(());
    }
    Err(format!(
        "canvas subpixel text outside measured residual:\n  {}",
        failures.join("\n  ")
    ))
}

/// The subpixel admission paints every Chrome 158 case within the measured
/// residual: Chrome 158 canvas text on macOS goes through the same CoreText-
/// smoothed Skia text pipeline modelled by `glyph_raster`, so the drift lines
/// up with [`glyph_coverage_chrome`]'s HTML-text residual (text-16 = 14.4 / 85).
#[test]
fn fill_text_subpixel_origins_match_chrome_158_within_residual() {
    run().unwrap();
}
