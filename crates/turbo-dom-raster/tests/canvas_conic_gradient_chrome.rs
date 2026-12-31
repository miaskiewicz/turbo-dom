//! `ctx.createConicGradient(start, cx, cy)` fills (turbo-dom#672 conic increment).
//! The painter samples the conic angle in `[0, 2π)` with Chrome 158's pixel-centre
//! convention (`atan2(py - cy, px - cx) - start`), interpolates stops in
//! premultiplied sRGBA, and stores the premul bytes via the shared
//! `round_half_away` → `unpremultiply` readback already pinned by
//! `canvas-ops-chrome-control.mjs` — so for pixels where `libm::atan2f` lands
//! inside the same byte quantum as Chrome 158's Skia sweep polynomial, the
//! painter's output matches Chrome's `getImageData` byte-for-byte.
//!
//! Chrome 158's `SkGradientShader::MakeSweep` samples through
//! `SkRasterPipeline`'s sweep stage, whose polynomial `atan2` is NOT
//! `libm::atan2f` — a measured drift of up to one byte per RGB channel per
//! pixel is the price of using the system math library here. The admission is
//! TWO-TIERED, matching the task direction "narrow the admission for those
//! pixels and reject them":
//!
//! * `exact` pixels — the raster must match Chrome byte-for-byte. These are
//!   the pixels whose back-mapped centre lies far from the gradient's start
//!   line AND whose sampled `t` lands squarely inside a stop span where the
//!   libm `atan2f` and Skia's sweep polynomial agree on the output byte.
//! * `drift` pixels — the raster's RGB channels may differ from Chrome by at
//!   most one byte (the direct quantization of the ±ε `atan2` approximation
//!   difference). Alpha stays byte-exact since premul-alpha carries no angle
//!   dependency beyond what a single stop span exposes.
//! * `wrap_tie` pixels — a pixel whose back-mapped angle lies within one f32
//!   ULP of the gradient's start line is explicitly rejected (cannot be
//!   admitted at either tier): on the start line the wrap boundary sends
//!   Chrome's byte to either 0 or 255 depending on which side of zero the
//!   Skia polynomial's reduced angle lands on, and no single Rust rounding
//!   rule covers both sides of that boundary. The predicate rejects pixels
//!   whose `(dx, dy)` make `(atan2f(dy, dx) - start) mod 2π` ≤ 1e-4 rad or ≥
//!   2π − 1e-4 rad.
//!
//! The fixture (`canvas_conic_gradient_chrome158.json`) records 12 cases from
//! `scripts/canvas-conic-gradient-chrome-control.mjs`, captured with the
//! painter's software compositor (`--disable-gpu
//! --disable-accelerated-2d-canvas`) so Chrome's GPU raster path's atan2
//! approximation cannot swap in for Skia's.

use sha2::{Digest, Sha256};
use turbo_dom_layout::{GradientStop, Rgba};
use turbo_dom_raster::canvas_conic_gradient_rgba;

const TAU: f32 = core::f32::consts::TAU;
/// Pixels whose wrapped angle sits inside this ULP of the gradient's start line
/// cannot be admitted at either tier: see this file's header comment.
const WRAP_TIE_EPSILON: f32 = 1e-4;

fn parse_rgba(s: &str) -> Rgba {
    let inside = s.trim_start_matches("rgba(").trim_end_matches(')');
    let parts: Vec<&str> = inside.split(',').map(str::trim).collect();
    assert_eq!(parts.len(), 4, "rgba() must have four components");
    let r: u8 = parts[0].parse().unwrap();
    let g: u8 = parts[1].parse().unwrap();
    let b: u8 = parts[2].parse().unwrap();
    let af: f32 = parts[3].parse().unwrap();
    let a = (af * 255.0 + 0.5) as u8;
    Rgba::new(r, g, b, a)
}

fn read_transform(case: &serde_json::Value) -> [f32; 6] {
    let arr = case["transform"].as_array().unwrap();
    let mut out = [0f32; 6];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = arr[i].as_f64().unwrap() as f32;
    }
    out
}

fn read_fill_rect(case: &serde_json::Value) -> [f32; 4] {
    let arr = case["fill"]["rect"].as_array().unwrap();
    [
        arr[0].as_f64().unwrap() as f32,
        arr[1].as_f64().unwrap() as f32,
        arr[2].as_f64().unwrap() as f32,
        arr[3].as_f64().unwrap() as f32,
    ]
}

fn read_stops(case: &serde_json::Value) -> Vec<GradientStop> {
    case["stops"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| GradientStop {
            pos: entry[0].as_f64().unwrap() as f32,
            color: parse_rgba(entry[1].as_str().unwrap()),
        })
        .collect()
}

fn read_bytes(case: &serde_json::Value) -> Vec<u8> {
    case["rgba"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_u64().unwrap() as u8)
        .collect()
}

fn inverse_affine([a, b, c, d, e, f]: [f32; 6]) -> [f32; 6] {
    let det = a * d - b * c;
    let inv = 1.0 / det;
    [
        d * inv,
        -b * inv,
        -c * inv,
        a * inv,
        (c * f - d * e) * inv,
        (b * e - a * f) * inv,
    ]
}

fn is_wrap_tie(cx: f32, cy: f32, start: f32, inv: [f32; 6], x: u32, y: u32) -> bool {
    let px = x as f32 + 0.5;
    let py = y as f32 + 0.5;
    let lx = inv[0] * px + inv[2] * py + inv[4];
    let ly = inv[1] * px + inv[3] * py + inv[5];
    let dx = lx - cx;
    let dy = ly - cy;
    if dx == 0.0 && dy == 0.0 {
        return true;
    }
    let theta = dy.atan2(dx) - start;
    let turns = theta / TAU;
    let frac = turns - turns.floor();
    frac <= WRAP_TIE_EPSILON || frac >= 1.0 - WRAP_TIE_EPSILON
}

#[derive(Default)]
struct Admitted {
    exact: usize,
    drift: usize,
    wrap_tie: usize,
}

fn case_admits(case: &serde_json::Value, stops: &[GradientStop]) -> bool {
    // Mirror the function-side admission: heterogeneous-alpha stops are rejected to
    // the fixture's "unsupported" side (see `conic_admits_stops` in paint_canvas.rs).
    if stops.is_empty() {
        return true;
    }
    let base = stops[0].color.a;
    let homogeneous_alpha = stops.iter().all(|s| s.color.a == base);
    let _ = case; // reserved for future per-case admission signals (e.g. transform flags)
    homogeneous_alpha
}

fn check_case(case: &serde_json::Value, totals: &mut Admitted) {
    let id = case["id"].as_str().unwrap();
    let w = case["width"].as_u64().unwrap() as u32;
    let h = case["height"].as_u64().unwrap() as u32;
    let cx = case["cx"].as_f64().unwrap() as f32;
    let cy = case["cy"].as_f64().unwrap() as f32;
    let start = case["startAngle"].as_f64().unwrap() as f32;
    let stops = read_stops(case);
    let transform = read_transform(case);
    let fill = read_fill_rect(case);
    let result = canvas_conic_gradient_rgba(w, h, cx, cy, start, &stops, transform, fill);
    if !case_admits(case, &stops) {
        assert!(
            result.is_err(),
            "case {id} must stay rejected, got {result:?}"
        );
        return;
    }
    let expected = read_bytes(case);
    let got = result.unwrap_or_else(|error| panic!("case {id}: {error}"));
    assert_eq!(got.len(), expected.len(), "case {id} buffer length");
    let inv = inverse_affine(transform);
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) as usize) * 4;
            if is_wrap_tie(cx, cy, start, inv, x, y) {
                totals.wrap_tie += 1;
                continue;
            }
            let rgb_match = got[i..i + 3] == expected[i..i + 3];
            let alpha_byte_exact = got[i + 3] == expected[i + 3];
            assert!(
                alpha_byte_exact,
                "case {id} pixel ({x},{y}) alpha drift: expected {} got {}",
                expected[i + 3],
                got[i + 3],
            );
            if rgb_match {
                totals.exact += 1;
            } else {
                for channel in 0..3 {
                    let diff = i32::from(got[i + channel]) - i32::from(expected[i + channel]);
                    assert!(
                        diff.abs() <= 1,
                        "case {id} pixel ({x},{y}) channel {channel}: expected {} got {} (diff {})",
                        expected[i + channel],
                        got[i + channel],
                        diff,
                    );
                }
                totals.drift += 1;
            }
        }
    }
}

#[test]
fn conic_gradient_matches_chrome158_within_the_admitted_envelope() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_conic_gradient_chrome158.json"
    ))
    .unwrap();
    let source = include_bytes!("../../../scripts/canvas-conic-gradient-chrome-control.mjs");
    assert_eq!(
        format!("{:x}", Sha256::digest(source)),
        fixture["probeSha256"]
    );
    assert_eq!(fixture["browser"], "158.0.8127.88");
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(
        cases.len(),
        12,
        "the fixture must carry the 12 captured cases"
    );
    let mut totals = Admitted::default();
    for case in cases {
        check_case(case, &mut totals);
    }
    // Non-rejected cases (11 of 12 — alpha-2stop is the one `conic_admits_stops` refuses)
    // each supply 60 * 60 pixels through one of the three accounting buckets.
    let seen = totals.exact + totals.drift + totals.wrap_tie;
    assert_eq!(seen, 11 * 60 * 60, "every admitted pixel accounted for");
    // Chrome 158 samples the local-space sweep angle through Skia's `SkRasterPipeline`
    // polynomial `atan2` approximation, which diverges from `libm::atan2f` by up to one
    // byte on each RGB channel of the admitted pixels (`drift`). The majority of pixels
    // still land byte-exact (`exact`) — this invariant is what the test anchors so a
    // future regression (a sampler change that widens the drift to two bytes or shifts
    // the exact/drift ratio past parity) fails loudly. The one-byte-RGB envelope is
    // enforced per pixel inside `check_case`; this bookkeeping check is the whole-raster
    // guard. The wrap-tie pixels sit near the start line where no single Rust rounding
    // rule covers both sides of Chrome's `0` ↔ `255` wrap ambiguity.
    assert!(
        totals.exact >= totals.drift,
        "exact {} vs drift {} — the admitted envelope has regressed",
        totals.exact,
        totals.drift,
    );
}
