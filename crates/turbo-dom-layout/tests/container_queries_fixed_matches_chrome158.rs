//! Chrome 158 parity probe for the pure `container_type_creates_fixed_cb`
//! helper. Per CSS Containment 3 §4, `container-type` alone does not
//! promote an element to a containing block for `position: fixed`
//! descendants — the promotion belongs to `contain: layout | paint |
//! strict` and to transform-family properties. Transform / will-change on
//! the owner still promote; the predicate pins the fact that the
//! `container-type` property contributes zero to that decision.
//!
//! Fixture: `scripts/container-queries-fixed-chrome-control.mjs` captured
//! on Chrome 158.0.8127.88. The predicate adoption into
//! `fixed_containing.rs` is a follow-up slice; this test only pins the
//! pure helper's behaviour alongside Chrome's observed fixed-child rects.

use sha2::{Digest, Sha256};
use turbo_dom_layout::layout_snapshot::container_queries::container_type_creates_fixed_cb;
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
fn chrome158_container_type_matches_pure_helper() {
    let raw = include_str!("fixtures/fixed-container-queries-chrome158.json");
    let fixture: serde_json::Value = serde_json::from_str(raw).unwrap();
    assert_eq!(
        fixture["browser"].as_str().unwrap(),
        "158.0.8127.88",
        "fixture must come from Chrome 158.0.8127.88"
    );
    let probe_hash = fixture["probeSha256"].as_str().unwrap();
    let probe_bytes = include_str!("../../../scripts/container-queries-fixed-chrome-control.mjs");
    assert_eq!(
        probe_hash,
        &format!("{:x}", Sha256::digest(probe_bytes.as_bytes())),
        "probe source must match recorded SHA-256"
    );

    // Owner rect baselines. Without a transform the owner sits at
    // (40, 30, 100, 80); `transform: translate(10px,20px)` shifts it to
    // (50, 50, 100, 80). container-type alone never changes layout
    // geometry here.
    let baseline_owner = [40.0_f64, 30.0, 100.0, 80.0];
    let translated_owner = [50.0_f64, 50.0, 100.0, 80.0];
    let not_promoted_child = [5.0_f64, 7.0, 20.0, 10.0];
    let promoted_child = [45.0_f64, 37.0, 20.0, 10.0];
    let promoted_with_translate_child = [55.0_f64, 57.0, 20.0, 10.0];
    let eps = 1.0_f64 / 64.0;

    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 12, "fixture must hold 12 cases");

    let mut rejected_container_type_cases = 0;
    let mut promoted_by_other_cases = 0;
    let mut no_container_type_cases = 0;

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
        let child = case["child"].as_array().unwrap();
        let child_rect = [
            child[0].as_f64().unwrap(),
            child[1].as_f64().unwrap(),
            child[2].as_f64().unwrap(),
            child[3].as_f64().unwrap(),
        ];

        // The pure helper always returns false: container-type alone never
        // creates a fixed CB, no matter what else the style declares.
        let style = ComputedStyle::from_pairs(parse_declarations(extra));
        assert!(
            !container_type_creates_fixed_cb(&style),
            "{id}: helper must report container-type's own contribution as false"
        );

        // Owner rect follows the transform-or-not baseline.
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

        // Child rect: when expectPromote the child is fixed-positioned
        // relative to the owner (shifted further by any owner transform);
        // otherwise it falls back to viewport-origin.
        let expected_child = if expect_promote {
            if extra.contains("transform:translate(10px,20px)") {
                promoted_with_translate_child
            } else {
                promoted_child
            }
        } else {
            not_promoted_child
        };
        for (axis, (got_v, exp_v)) in child_rect.iter().zip(expected_child.iter()).enumerate() {
            assert!(
                (got_v - exp_v).abs() <= eps,
                "{id}: child[{axis}] = {got_v}, expected {exp_v} (± {eps})"
            );
        }

        if extra.is_empty() {
            no_container_type_cases += 1;
        } else if expect_promote {
            promoted_by_other_cases += 1;
        } else {
            rejected_container_type_cases += 1;
        }
    }

    // container-type alone (and the uppercase / whitespace / normal / with-name
    // / shorthand variants): 7 non-promoting cases.
    assert_eq!(
        rejected_container_type_cases, 7,
        "7 container-type-only cases must not promote"
    );
    // container-type + transform (2) and container-type + will-change (2):
    // 4 cases promoted by the companion property.
    assert_eq!(
        promoted_by_other_cases, 4,
        "4 cases promoted by a companion property"
    );
    // The bare no-declarations baseline.
    assert_eq!(no_container_type_cases, 1, "1 baseline case with no extra");
}
