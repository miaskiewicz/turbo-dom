//! Chrome 158 parity probe for the pure `creates_fixed_cb_via_perspective`
//! helper. The helper is a per-task strict `<length> > 0` predicate: Chrome
//! 158 happens to also promote `perspective: 0` to a containing block for
//! fixed descendants, but spec and task semantics reject it. The predicate
//! adoption into `fixed_containing.rs` is a follow-up slice; this test only
//! pins the pure helper's behavior and the 2D invariance of the owner rect
//! under perspective.
//!
//! Fixture: `scripts/perspective-containing-chrome-control.mjs` captured on
//! Chrome 158.0.8127.88.

use sha2::{Digest, Sha256};
use turbo_dom_layout::layout_snapshot::perspective::creates_fixed_cb_via_perspective;
use turbo_dom_layout::style::ComputedStyle;

fn parse_declarations(decls: &str) -> Vec<(String, String)> {
    decls
        .split(';')
        .filter_map(|decl| {
            let (name, value) = decl.split_once(':')?;
            Some((name.trim().to_string(), value.trim().to_string()))
        })
        .collect()
}

#[test]
fn chrome158_perspective_matches_pure_helper() {
    let raw = include_str!("fixtures/fixed-perspective-chrome158.json");
    let fixture: serde_json::Value = serde_json::from_str(raw).unwrap();
    assert_eq!(
        fixture["browser"].as_str().unwrap(),
        "158.0.8127.88",
        "fixture must come from Chrome 158.0.8127.88"
    );
    let probe_hash = fixture["probeSha256"].as_str().unwrap();
    let probe_bytes = include_str!("../../../scripts/perspective-containing-chrome-control.mjs");
    assert_eq!(
        probe_hash,
        &format!("{:x}", Sha256::digest(probe_bytes.as_bytes())),
        "probe source must match recorded SHA-256"
    );

    // The owner rect without perspective is the baseline. It is unaffected by
    // the perspective value itself (depth has no 2D layout effect) and shifts
    // only when a `transform` is also declared on the owner.
    let baseline_owner = [40.0_f64, 30.0, 100.0, 80.0];
    let translated_owner = [50.0_f64, 50.0, 100.0, 80.0];
    let eps = 1.0_f64 / 64.0;

    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 16, "fixture must hold 16 cases");

    let mut promoted_count = 0;
    let mut rejected_count = 0;
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let extra = case["extra"].as_str().unwrap();
        let expect_promote = case["expectPromote"].as_bool().unwrap();
        let owner = case["owner"].as_array().unwrap();
        let owner_rect = [
            owner[0].as_f64().unwrap(),
            owner[1].as_f64().unwrap(),
            owner[2].as_f64().unwrap(),
            owner[3].as_f64().unwrap(),
        ];

        let style = ComputedStyle::from_pairs(parse_declarations(extra));
        let got = creates_fixed_cb_via_perspective(&style);
        assert_eq!(
            got, expect_promote,
            "{id}: helper returned {got}, fixture expects {expect_promote}"
        );

        // Owner rect stays on the no-perspective baseline (or on the baseline
        // shifted by the owner's own transform), within 1/64 px.
        let expected_owner = if extra.contains("transform:translate(10px,20px)") {
            translated_owner
        } else {
            baseline_owner
        };
        for (axis, (got_v, exp_v)) in owner_rect.iter().zip(expected_owner.iter()).enumerate() {
            assert!(
                (got_v - exp_v).abs() <= eps,
                "{id}: owner[{axis}] = {got_v}, expected {exp_v} (± {eps})"
            );
        }

        if expect_promote {
            promoted_count += 1;
        } else {
            rejected_count += 1;
        }
    }
    assert_eq!(promoted_count, 13, "13 promoted cases");
    assert_eq!(rejected_count, 3, "3 rejected cases (none, 0, -10px)");
}
