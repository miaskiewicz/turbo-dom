//! Chrome 158 control for `grid-template-rows: auto` and
//! `grid-template-rows: minmax(Npx, auto)` intrinsic row sizing, in
//! isolation.
//!
//! Twelve cases cover Chrome's resolved row sizes under the intrinsic
//! grammar: pure `auto` rows with one child, with uneven child heights,
//! with an `<img>` child, with a nested grid child; `minmax(Npx, auto)`
//! with the min, the content, and both equal; rows mixing `auto`, `Npx`,
//! and `minmax(Npx, auto)`; two children in the same row (max wins); and
//! a non-zero `row-gap` (gaps shift positions, not sizes). Each case's
//! `resolvedRows` is read back from `getComputedStyle(grid).gridTemplateRows`
//! so the fixture already carries Chrome's byte-exact answer.

use serde_json::Value;
use sha2::{Digest, Sha256};
use turbo_dom_layout::layout_snapshot::grid_auto_height::{
    resolve_auto_rows, GridChild, RowTrack,
};

#[test]
fn resolve_auto_rows_matches_chrome_158() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/grid_auto_height_chrome158.json")).unwrap();
    assert_eq!(fixture["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        fixture["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/grid-auto-height-chrome-control.mjs"
            ))
        )
    );
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 12);
    let mut failures = Vec::new();
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let tracks: Vec<RowTrack> = case["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| parse_row_track(v.as_str().unwrap()))
            .collect();
        let children: Vec<GridChild> = case["children"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| GridChild {
                row: v["row"].as_u64().unwrap() as usize,
                intrinsic_height: v["height"].as_f64().unwrap() as f32,
            })
            .collect();
        let gap = case["gap"].as_f64().unwrap() as f32;
        let got = resolve_auto_rows(&tracks, &children, gap);
        let want: Vec<f32> = case["resolvedRows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap() as f32)
            .collect();
        if got.len() != want.len() {
            failures.push(format!(
                "{id}: native {} rows, Chrome {} rows",
                got.len(),
                want.len()
            ));
            continue;
        }
        for (i, (g, w)) in got.iter().zip(want.iter()).enumerate() {
            if (g - w).abs() > 0.001 {
                failures.push(format!("{id}/row[{i}]: native {g}, Chrome {w}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn parse_row_track(raw: &str) -> RowTrack {
    if raw == "auto" {
        return RowTrack::Auto;
    }
    if let Some(inner) = raw
        .strip_prefix("minmax(")
        .and_then(|s| s.strip_suffix(")"))
    {
        let mut parts = inner.split(',').map(str::trim);
        let min = parts.next().unwrap();
        let max = parts.next().unwrap();
        assert_eq!(max, "auto", "unsupported minmax max: {max}");
        let min_px = min.strip_suffix("px").unwrap().parse::<f32>().unwrap();
        return RowTrack::MinmaxPxAuto(min_px);
    }
    if let Some(num) = raw.strip_suffix("px") {
        return RowTrack::Px(num.parse::<f32>().unwrap());
    }
    panic!("unsupported row track token: {raw}");
}
