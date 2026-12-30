//! Chrome 158 control for `repeat(auto-fill|auto-fit, minmax(min, max))`
//! inline-axis track expansion in isolation.
//!
//! Twelve cases cover the natural (pre-collapse) track list a grid starts
//! from: auto-fill when every minmax track fits, auto-fill when one more
//! would overflow, auto-fit (which natural-sizes the same way), mixed fr /
//! fixed maxima, and varying gaps. Each case's single spanning item blocks
//! auto-fit's collapse pass, so Chrome's reported `gridTemplateColumns`
//! reads the natural list straight back.

use serde_json::Value;
use sha2::{Digest, Sha256};
use turbo_dom_layout::layout_snapshot::grid_auto_repeat::{
    repeat_track_list, AutoRepeatKind, Length,
};

#[test]
fn repeat_track_list_matches_chrome_158() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/grid_auto_repeat_chrome158.json")).unwrap();
    assert_eq!(fixture["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        fixture["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/grid-auto-repeat-chrome-control.mjs"
            ))
        )
    );
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 12);
    let mut failures = Vec::new();
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let kind = match case["kind"].as_str().unwrap() {
            "auto-fill" => AutoRepeatKind::AutoFill,
            "auto-fit" => AutoRepeatKind::AutoFit,
            other => panic!("{id}: unknown kind {other}"),
        };
        let min = parse_length(case["min"].as_str().unwrap());
        let max = parse_length(case["max"].as_str().unwrap());
        let gap = case["gap"].as_f64().unwrap() as f32;
        let width = case["width"].as_f64().unwrap() as f32;
        let got = repeat_track_list(kind, min, max, gap, width);
        let want: Vec<f32> = case["tracks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap() as f32)
            .collect();
        if got.len() != want.len() {
            failures.push(format!(
                "{id}: native {} tracks, Chrome {} tracks",
                got.len(),
                want.len()
            ));
            continue;
        }
        for (i, (g, w)) in got.iter().zip(want.iter()).enumerate() {
            if (g - w).abs() > 0.001 {
                failures.push(format!("{id}/track[{i}]: native {g}, Chrome {w}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn parse_length(raw: &str) -> Length {
    if let Some(num) = raw.strip_suffix("fr") {
        return Length::Fr(num.parse::<f32>().unwrap());
    }
    if let Some(num) = raw.strip_suffix("px") {
        return Length::Px(num.parse::<f32>().unwrap());
    }
    panic!("unsupported length token: {raw}")
}
