//! Pattern draws with `imageSmoothingEnabled = true` on v0.8.11-plus-wave-3's
//! supported shapes (turbo-dom#672 wave 4). The bilinear sampler interpolates
//! four premultiplied texels in `pattern_fractional_alpha`'s bilinear branch
//! and composites in premultiplied space with `round_half_down` at the byte
//! store, matching Chrome 158 byte-exact on every captured REPEATING-tile row
//! including the translucent-source and globalAlpha-0.5 captures. Smoothing on
//! a NON-repeating pattern surfaces the five-byte Chrome half-tie readback
//! problem for the scale-2, fractional-translate and translucent-scale shapes
//! (`src_premul + dst * inv_a` lands on an exact `.5` that Chrome's internal
//! `SkRasterPipeline` rounding resolves differently from every `.ceil()`,
//! `round_half_away`, `round_half_to_even` and `SkMulDiv255Round` chain), so
//! the admission gate keeps those combinations rejected. Smoothing on the
//! identity-plus-INTEGER-translate (`normal`) shape stays admitted regardless
//! of repeat mode — its sample position is pixel-aligned, so bilinear reduces
//! to the single nearest texel and has no composite `.5` tie to resolve.
//! turbo-dom#672 partial no-repeat follow-up also widens smoothing + no-repeat
//! to uniform integer scale 4..=16 and right-angle rotation when the pattern
//! is translated by an integer vector; those shapes composite byte-exact with
//! `round_half_down` and are gated additionally by the
//! `canvas_pattern_smooth_partial_no_repeat_chrome158` fixture. Fractional
//! scale, arbitrary rotation and skew stay rejected under smoothing exactly
//! as under nearest sampling.
use sha2::{Digest, Sha256};

fn is_identity_linear(transform: &[f64; 6]) -> bool {
    let [a, b, c, d, ..] = *transform;
    a == 1.0 && b == 0.0 && c == 0.0 && d == 1.0
}

fn is_uniform_integer_scale(transform: &[f64; 6]) -> bool {
    let [a, b, c, d, ..] = *transform;
    b == 0.0 && c == 0.0 && d == a && (2.0..=16.0).contains(&a) && a.fract() == 0.0
}

fn is_uniform_integer_scale_at_least_four(transform: &[f64; 6]) -> bool {
    let [a, ..] = *transform;
    is_uniform_integer_scale(transform) && a >= 4.0
}

fn is_quarter_turn(transform: &[f64; 6]) -> bool {
    let [a, b, c, d, ..] = *transform;
    a == 0.0 && d == 0.0 && b.abs() == 1.0 && c.abs() == 1.0 && b * c == -1.0
}

fn is_half_turn(transform: &[f64; 6]) -> bool {
    let [a, b, c, d, ..] = *transform;
    a == -1.0 && b == 0.0 && c == 0.0 && d == -1.0
}

fn is_scale_or_rotation(transform: &[f64; 6]) -> bool {
    is_uniform_integer_scale(transform) || is_quarter_turn(transform) || is_half_turn(transform)
}

// turbo-dom#672 partial no-repeat follow-up: smoothing + no-repeat is
// admitted on identity + integer translate, uniform integer scale 4..=16
// + integer translate, and right-angle rotation + integer translate.
fn wide_no_repeat(transform: &[f64; 6], shape: &str) -> bool {
    let integer_translate = transform[4].fract() == 0.0 && transform[5].fract() == 0.0;
    if !integer_translate {
        return false;
    }
    shape == "normal-integer-translate"
        || is_uniform_integer_scale_at_least_four(transform)
        || is_quarter_turn(transform)
        || is_half_turn(transform)
}

fn transform_shape(transform: &[f64; 6]) -> &'static str {
    if is_identity_linear(transform) {
        let [.., e, f] = *transform;
        if e.fract() == 0.0 && f.fract() == 0.0 {
            "normal-integer-translate"
        } else {
            "normal-fractional-translate"
        }
    } else if is_scale_or_rotation(transform) {
        "scale-or-rotation"
    } else {
        "unsupported"
    }
}

#[test]
fn smoothing_patterns_match_chrome158() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_pattern_smoothing_chrome158.json"
    ))
    .unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/canvas-pattern-smoothing-chrome-control.mjs"
            ))
        ),
        fixture["probeSha256"]
    );
    assert_eq!(fixture["browser"], "158.0.8127.88");
    let rows = fixture["cases"].as_array().unwrap();
    let mut admitted_match = 0usize;
    let mut rejected = 0usize;
    for row in rows {
        let id = row["id"].as_str().unwrap();
        let admit_fixture = row["admit"].as_bool().unwrap();
        let log = row["ops"].to_string();
        let result = turbo_dom_raster::canvas_ops_rgba(6, 4, &log);
        // Rebuild the raster's admission predicate from the fixture row: smoothing on a
        // non-repeating pattern is only admitted under the `normal` (identity + translate)
        // shape; scale / rotation stay rejected without a repeating tile under smoothing.
        let repeats_both = {
            let pattern_op = &row["ops"][row["ops"].as_array().unwrap().len() - 1];
            let cp = &pattern_op[2]["__canvasPattern"];
            cp["repetition"].as_str().unwrap() == "repeat"
        };
        let transform: [f64; 6] = {
            let pattern_op = &row["ops"][row["ops"].as_array().unwrap().len() - 1];
            let cp = &pattern_op[2]["__canvasPattern"];
            cp["transform"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap())
                .collect::<Vec<_>>()
                .try_into()
                .unwrap()
        };
        let shape = transform_shape(&transform);
        let raster_admits = admit_fixture
            && shape != "unsupported"
            && (repeats_both || wide_no_repeat(&transform, shape));
        if raster_admits {
            admitted_match += 1;
            let actual = result.unwrap_or_else(|error| panic!("case {id}: {error}"));
            let expected: Vec<u8> = row["rgba"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_u64().unwrap() as u8)
                .collect();
            assert_eq!(actual, expected, "case {id}");
        } else {
            rejected += 1;
            assert!(
                result.is_err(),
                "case {id} must stay rejected, got {result:?}"
            );
        }
    }
    // Admitted (turbo-dom#672 partial no-repeat follow-up): every integer-translate
    // normal row (both repeat modes, 2), fractional-translate repeat (1), every
    // repeating scale / rotation row (6), scale-4 / scale-8 no-repeat (2), rotate
    // 90 / 180 / 270 no-repeat (3), globalAlpha-0.5 (both repeat modes, 2),
    // translucent repeat (1) = 17. Rejected: scale-2 no-repeat (1),
    // fractional-translate no-repeat (1), translucent no-repeat scale 2 (1),
    // plus the three transform-unsupported negatives (fractional scale, arbitrary
    // rotation, skew) = 6.
    assert_eq!(admitted_match, 17);
    assert_eq!(rejected, 6);
}
