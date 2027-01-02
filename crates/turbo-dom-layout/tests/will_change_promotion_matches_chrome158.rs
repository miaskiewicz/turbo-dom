//! Chrome 158 fixture gate for the pure `will_change_creates_fixed_cb` predicate.
//!
//! Each fixture case plants `<div id=p>` as an absolutely positioned owner
//! whose `will-change` value is varied, and nests `<div id=c>` as a
//! `position:fixed` probe. Chrome places the probe relative to the owner
//! (rect starts at 45,37) when `will-change` creates a fixed containing
//! block, and relative to the viewport (rect starts at 5,7) when it does
//! not. The predicate must agree with Chrome case by case.

use sha2::{Digest, Sha256};
use turbo_dom_layout::layout_snapshot::will_change_promotion::value_creates_fixed_cb;
use turbo_dom_layout::ComputedStyle;

const OWNER_FIXED_X: f64 = 45.0;
const OWNER_FIXED_Y: f64 = 37.0;
const VIEWPORT_FIXED_X: f64 = 5.0;
const VIEWPORT_FIXED_Y: f64 = 7.0;
const PROBE_W: f64 = 20.0;
const PROBE_H: f64 = 10.0;
const TOLERANCE: f64 = 0.001;

#[test]
fn will_change_promotion_matches_chrome158() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/fixed-will-change-promotion-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/will-change-promotion-chrome-control.mjs"
            ))
        )
    );
    let cases = oracle["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 16, "expected 16 cases, have {}", cases.len());
    for case in cases {
        check_case(case);
    }
}

fn check_case(case: &serde_json::Value) {
    let id = case["id"].as_str().unwrap();
    let value = case["value"].as_str().unwrap();
    let fixed = case["fixedRect"].as_array().unwrap();
    let chrome_promoted = chrome_places_fixed_at_owner(id, fixed);
    let predicted = value_creates_fixed_cb(value);
    assert_eq!(
        predicted, chrome_promoted,
        "{id}: predicate={predicted} vs Chrome={chrome_promoted} for `will-change: {value}`"
    );
    // The style-level API routes through the same parse and must agree too.
    let style = ComputedStyle::from_pairs([("will-change", value)]);
    assert_eq!(
        turbo_dom_layout::layout_snapshot::will_change_promotion::will_change_creates_fixed_cb(
            &style,
        ),
        chrome_promoted,
        "{id}: ComputedStyle entry point must match Chrome"
    );
}

fn chrome_places_fixed_at_owner(id: &str, fixed: &[serde_json::Value]) -> bool {
    let x = fixed[0].as_f64().unwrap();
    let y = fixed[1].as_f64().unwrap();
    let w = fixed[2].as_f64().unwrap();
    let h = fixed[3].as_f64().unwrap();
    assert!(
        (w - PROBE_W).abs() < TOLERANCE && (h - PROBE_H).abs() < TOLERANCE,
        "{id}: probe size drifted — w={w} h={h}"
    );
    let at_owner = (x - OWNER_FIXED_X).abs() < TOLERANCE && (y - OWNER_FIXED_Y).abs() < TOLERANCE;
    let at_viewport =
        (x - VIEWPORT_FIXED_X).abs() < TOLERANCE && (y - VIEWPORT_FIXED_Y).abs() < TOLERANCE;
    assert!(
        at_owner ^ at_viewport,
        "{id}: fixed rect ({x},{y}) is neither owner-relative nor viewport-relative"
    );
    at_owner
}
