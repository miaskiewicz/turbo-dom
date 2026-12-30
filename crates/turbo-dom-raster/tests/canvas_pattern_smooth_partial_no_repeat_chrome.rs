//! turbo-dom#672 partial no-repeat follow-up: smoothing on a non-repeating
//! pattern is widened to uniform integer scale 4..=16 + integer translate and
//! right-angle rotation + integer translate. Those shapes composite byte-exact
//! against Chrome 158 under the released `round_half_down` store, so no
//! composite math changes alongside this admission widening. Scale 2 + no-
//! repeat, fractional translate + no-repeat and translucent scale 2 + no-
//! repeat stay rejected — they all land on an exact `.5` tie that Chrome's
//! `SkRasterPipeline` resolves inconsistently across pixels within the same
//! captured row (the wave-4 handover pins the five-byte proof). Arbitrary
//! rotation stays rejected like every other non-right-angle transform shape.
use sha2::{Digest, Sha256};

#[test]
fn smooth_partial_no_repeat_patterns_match_chrome158() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_pattern_smooth_partial_no_repeat_chrome158.json"
    ))
    .unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/canvas-pattern-smooth-partial-no-repeat-chrome-control.mjs"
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
        let admit = row["admit"].as_bool().unwrap();
        let log = row["ops"].to_string();
        let result = turbo_dom_raster::canvas_ops_rgba(6, 4, &log);
        if admit {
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
    // Admits: scale 4 / 8 / 16 no-repeat opaque (3), rotate 90 / 180 / 270 no-
    // repeat opaque (3). Rejects: scale 2 no-repeat, fractional translate no-
    // repeat, translucent scale 2 no-repeat, 45-degree rotation.
    assert_eq!(admitted, 6);
    assert_eq!(rejected, 4);
}
