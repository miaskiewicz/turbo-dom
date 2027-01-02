//! Pattern draws with a FRACTIONAL translate component on the combined
//! canvas-and-pattern transform (turbo-dom#672 batch 2). The painter admits
//! any finite `e` / `f` within the magnitude cap EXCEPT the `.5` half-tie
//! where Skia's own nearest sampler has been observed to drift one pixel at
//! tile seams; those cases must stay rejected. Every admitted case matches
//! Chrome 158 byte-exact, at `globalAlpha` 1.0 and 0.5.
use sha2::{Digest, Sha256};

/// A canvas pixel centre maps back to an integer pattern coordinate iff `e`
/// (or `f`) has fractional part `.5`. Keep this classifier in lockstep with
/// the painter's `pattern_translation_half_tie`.
fn half_tie_translate(transform: &[f64; 6]) -> bool {
    let fract_half = |x: f64| {
        let m = x.abs().fract();
        (m - 0.5).abs() < 1e-6
    };
    fract_half(transform[4]) || fract_half(transform[5])
}

#[test]
fn fractional_translate_patterns_match_chrome158() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_pattern_fractional_translate_chrome158.json"
    ))
    .unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/canvas-pattern-fractional-translate-chrome-control.mjs"
            ))
        ),
        fixture["probeSha256"]
    );
    assert_eq!(fixture["browser"], "158.0.8127.88");
    let rows = fixture["cases"].as_array().unwrap();
    assert_eq!(rows.len(), 28);
    let mut admitted = 0usize;
    let mut rejected = 0usize;
    for row in rows {
        let id = row["id"].as_str().unwrap();
        let transform: [f64; 6] = row["ops"][1][2]["__canvasPattern"]["transform"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_f64().unwrap())
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        let log = row["ops"].to_string();
        let result = turbo_dom_raster::canvas_ops_rgba(6, 4, &log);
        if half_tie_translate(&transform) {
            rejected += 1;
            assert!(
                result
                    .as_ref()
                    .is_err_and(|e| e.contains("canvas pattern transform")),
                "case {id} must stay rejected, got {result:?}"
            );
        } else {
            admitted += 1;
            let actual = result.unwrap_or_else(|error| panic!("case {id}: {error}"));
            let expected: Vec<u8> = row["rgba"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_u64().unwrap() as u8)
                .collect();
            assert_eq!(actual, expected, "case {id}");
        }
    }
    // Each shape (3 translate × 2 shapes extra = 7 shapes) × 2 alphas × 2 repetitions
    // = 28 captures; 2 of 7 shapes have no `.5` half-tie (the 0.25 / 0.75 translates
    // under identity and scale 2) → 8 admitted, 20 rejected.
    assert_eq!(admitted, 8);
    assert_eq!(rejected, 20);
}
