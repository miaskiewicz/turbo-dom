//! Pattern draws under an ARBITRARY rotation (any finite angle other than the right
//! angles the pre-existing admission already covers) with REPEATING tiles and nearest
//! sampling (turbo-dom#672 arb-rotation increment). The explicit floor-nearest sampler
//! in `pattern_fractional_alpha` wraps into the tile at every destination pixel so no
//! out-of-bounds texel can enter, and `composite_source_over_straight` matches Chrome
//! 158 byte-exact on every captured row — including the translucent-source composite
//! that hits the pre-wave3 half-tie shape. Non-repeating + arbitrary rotation,
//! smoothing + arbitrary rotation, skew, and single-axis repeat stay rejected.

use sha2::{Digest, Sha256};

fn is_identity(linear: [f64; 4]) -> bool {
    let [a, b, c, d] = linear;
    a == 1.0 && b == 0.0 && c == 0.0 && d == 1.0
}

fn is_uniform_scale(linear: [f64; 4]) -> bool {
    let [a, b, c, d] = linear;
    b == 0.0 && c == 0.0 && a == d
}

fn is_right_angle(linear: [f64; 4]) -> bool {
    let [a, b, c, d] = linear;
    (a == 0.0 && d == 0.0 && b.abs() == 1.0 && c.abs() == 1.0 && b * c == -1.0)
        || (a == -1.0 && b == 0.0 && c == 0.0 && d == -1.0)
}

const ADMITTED_SCALES_SQ: &[f32] = &[
    1.0, 4.0, 9.0, 16.0, 25.0, 36.0, 49.0, 64.0, 81.0, 100.0, 121.0, 144.0, 169.0, 196.0, 225.0,
    256.0,
];

fn is_uniform_scaled_rotation(linear: [f64; 4]) -> bool {
    // Mirrors `paint_canvas::is_uniform_scaled_rotation` but on the f64 fixture
    // values. The probe rounds every matrix entry through `Math.fround`, so the
    // JSON values are f32-representable doubles; reading them back as f32 lets
    // the test apply the same tolerance envelope as the raster predicate.
    let [a, b, c, d] = [
        linear[0] as f32,
        linear[1] as f32,
        linear[2] as f32,
        linear[3] as f32,
    ];
    if a != d || c != -b {
        return false;
    }
    let scale_sq = a * a + b * b;
    ADMITTED_SCALES_SQ
        .iter()
        .any(|target| (scale_sq - target).abs() <= f32::EPSILON * target * 8.0)
}

#[test]
fn arb_rotation_patterns_match_chrome158() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_pattern_arb_rotation_chrome158.json"
    ))
    .unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/canvas-pattern-arb-rotation-chrome-control.mjs"
            ))
        ),
        fixture["probeSha256"]
    );
    assert_eq!(fixture["browser"], "158.0.8127.88");
    let rows = fixture["cases"].as_array().unwrap();
    let mut admitted = 0usize;
    let mut rejected = 0usize;
    for row in rows {
        let id = row["id"].as_str().unwrap();
        let admit_fixture = row["admit"].as_bool().unwrap();
        let log = row["ops"].to_string();
        let result = turbo_dom_raster::canvas_ops_rgba(6, 4, &log);
        let ops = row["ops"].as_array().unwrap();
        let last_op = &ops[ops.len() - 1];
        let cp = &last_op[2]["__canvasPattern"];
        let repetition = cp["repetition"].as_str().unwrap();
        let repeats_both = repetition == "repeat";
        let smoothing = cp["smoothing"].as_bool().unwrap_or(true);
        let transform: [f64; 6] = cp["transform"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_f64().unwrap())
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        let linear = [transform[0], transform[1], transform[2], transform[3]];
        let diagonal_hazard = (transform[4] != 0.0 || transform[5] != 0.0)
            && (linear[0] as f32).abs() == (linear[1] as f32).abs();
        let raster_admits = admit_fixture
            && !smoothing
            && repeats_both
            && (is_identity(linear)
                || is_uniform_scale(linear)
                || is_right_angle(linear)
                || (is_uniform_scaled_rotation(linear) && !diagonal_hazard));
        if raster_admits {
            admitted += 1;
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
    // Admitted (turbo-dom#672 arb-rotation increment): 4 non-diagonal rotations
    // (`rotate30-repeat`, `rotate60-repeat`, `rotate73-translate-neg-repeat`,
    // `rotate120-repeat`), 1 diagonal rotation with zero translate
    // (`rotate45-translucent-repeat`), 1 integer-scale-2 rotation
    // (`scale2-rotate30-repeat`) = 6.
    // Rejected: 1 diagonal rotation with nonzero translate
    // (`rotate45-translate-repeat`), 1 no-repeat, 1 smoothing, 1 skew,
    // 2 single-axis repeat = 6.
    assert_eq!(admitted, 6);
    assert_eq!(rejected, 6);
}
