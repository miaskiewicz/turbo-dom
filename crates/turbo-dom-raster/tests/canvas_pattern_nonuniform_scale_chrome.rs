//! Pattern draws under NON-UNIFORM integer scale (`[sx, 0, 0, sy, e, f]`,
//! `sx != sy`, both integer in 2..=16) with REPEATING tiles and nearest
//! sampling (turbo-dom#672 non-uniform-scale increment). The two axes decouple
//! so `floor((pixel - translate) / scale)` is byte-exact with Chrome 158's
//! Skia pipeline; a repeating tile wraps every pixel into the tile so no OOB
//! texel can land the composite on a half-tie. Smoothing + non-uniform scale,
//! rotation + non-uniform scale, skew, fractional-axis non-uniform scale, and
//! single-axis repeat stay rejected.

use sha2::{Digest, Sha256};

fn is_integer_scale_axis(v: f64) -> bool {
    (2.0..=16.0).contains(&v) && v.fract() == 0.0
}

fn case_transform(cp: &serde_json::Value) -> [f64; 6] {
    cp["transform"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_f64().unwrap())
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
}

fn shape_admits_nonuniform_scale(transform: [f64; 6]) -> bool {
    let [a, b, c, d, _e, _f] = transform;
    b == 0.0 && c == 0.0 && is_integer_scale_axis(a) && is_integer_scale_axis(d) && a != d
}

fn raster_admits_case(admit_fixture: bool, cp: &serde_json::Value) -> bool {
    let repeats_both = cp["repetition"].as_str().unwrap() == "repeat";
    let smoothing = cp["smoothing"].as_bool().unwrap_or(true);
    admit_fixture && !smoothing && repeats_both && shape_admits_nonuniform_scale(case_transform(cp))
}

fn expected_rgba(row: &serde_json::Value) -> Vec<u8> {
    row["rgba"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_u64().unwrap() as u8)
        .collect()
}

fn check_case(row: &serde_json::Value, counts: &mut (usize, usize)) {
    let id = row["id"].as_str().unwrap();
    let admit_fixture = row["admit"].as_bool().unwrap();
    let log = row["ops"].to_string();
    let result = turbo_dom_raster::canvas_ops_rgba(6, 4, &log);
    let ops = row["ops"].as_array().unwrap();
    let cp = &ops[ops.len() - 1][2]["__canvasPattern"];
    if raster_admits_case(admit_fixture, cp) {
        counts.0 += 1;
        let actual = result.unwrap_or_else(|error| panic!("case {id}: {error}"));
        assert_eq!(actual, expected_rgba(row), "case {id}");
    } else {
        counts.1 += 1;
        assert!(
            result.is_err(),
            "case {id} must stay rejected, got {result:?}"
        );
    }
}

#[test]
fn nonuniform_scale_patterns_match_chrome158() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_pattern_nonuniform_scale_chrome158.json"
    ))
    .unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/canvas-pattern-nonuniform-scale-chrome-control.mjs"
            ))
        ),
        fixture["probeSha256"]
    );
    assert_eq!(fixture["browser"], "158.0.8127.88");
    let mut counts = (0usize, 0usize);
    for row in fixture["cases"].as_array().unwrap() {
        check_case(row, &mut counts);
    }
    let (admitted, rejected) = counts;
    // Admitted: 5 non-uniform integer scales (2x3, 3x2, 4x8, 16x2, 5x7).
    // Rejected: 1 no-repeat, 1 repeat-x, 1 repeat-y, 1 smoothing, 1 rotation
    // combined, 1 skew combined, 1 fractional-axis (2.5x3) = 7.
    assert_eq!(admitted, 5);
    assert_eq!(rejected, 7);
}
