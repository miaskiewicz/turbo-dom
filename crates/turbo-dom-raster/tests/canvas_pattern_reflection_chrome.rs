//! Pattern draws under AXIS REFLECTION — a diagonal matrix
//! `[sx, 0, 0, sy, e, f]` where `|sx|` and `|sy|` are integer in 1..=16 and AT
//! LEAST ONE of `sx` / `sy` is negative (turbo-dom#672 axis-reflection
//! increment) — with REPEATING tiles and nearest sampling. The explicit
//! floor-nearest sampler negates the back-mapped pattern coord on the
//! reflected axis before the `rem_euclid(size)` tile wrap, so the texel index
//! lands byte-exact on Chrome 158's Skia pipeline. Smoothing + reflection,
//! rotation + reflection, skew, fractional-axis reflection, single-axis
//! repeat and half-tie translate stay rejected.

use sha2::{Digest, Sha256};

fn is_signed_integer_scale_axis(v: f64) -> bool {
    let abs = v.abs();
    (1.0..=16.0).contains(&abs) && abs.fract() == 0.0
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

fn shape_admits_reflection(transform: [f64; 6]) -> bool {
    let [a, b, c, d, e, f] = transform;
    let half_tie = |x: f64| (x.fract().abs() - 0.5).abs() < f64::EPSILON;
    b == 0.0
        && c == 0.0
        && is_signed_integer_scale_axis(a)
        && is_signed_integer_scale_axis(d)
        && (a < 0.0 || d < 0.0)
        && !half_tie(e)
        && !half_tie(f)
}

fn raster_admits_case(admit_fixture: bool, cp: &serde_json::Value) -> bool {
    let repeats_both = cp["repetition"].as_str().unwrap() == "repeat";
    let smoothing = cp["smoothing"].as_bool().unwrap_or(true);
    admit_fixture && !smoothing && repeats_both && shape_admits_reflection(case_transform(cp))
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
fn reflection_patterns_match_chrome158() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_pattern_reflection_chrome158.json"
    ))
    .unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/canvas-pattern-reflection-chrome-control.mjs"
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
    // Admitted (12): pure x-reflect, pure y-reflect, both-axis reflect,
    // reflect + 2x/3x scale on each axis, reflect + translate (two cases),
    // reflect combined with non-uniform scale (three cases, one translucent),
    // and reflect + scale-16 on one axis.
    assert_eq!(admitted, 12);
    // Rejected (8): no-repeat, repeat-x only, repeat-y only, smoothing,
    // rotate + reflect, skew + reflect, fractional-axis reflect, half-tie
    // translate under reflect.
    assert_eq!(rejected, 8);
}
