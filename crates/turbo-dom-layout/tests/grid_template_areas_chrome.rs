//! Chrome 158 control for `grid-template-areas` + `grid-area: <name>`
//! named-area resolution in isolation.
//!
//! Twelve cases cover the named-area form of explicit placement: a 2x2 grid
//! fully covered by one name, named columns and rows, the holy-grail
//! three-row layout (header / nav / main / foot), repeat-name usage that
//! stays rectangular, empty-cell `"."`, and a non-rectangular L-shape
//! Chrome drops the whole declaration for (the pure helper returns `None`
//! in that case, matching Chrome's `auto` fallback behaviour at the
//! placement layer).

use serde_json::Value;
use sha2::{Digest, Sha256};
use turbo_dom_layout::layout_snapshot::grid_template_areas::{
    resolve_grid_area, GridLines,
};

#[test]
fn resolve_grid_area_matches_chrome_158() {
    let fixture: Value = serde_json::from_str(include_str!(
        "fixtures/grid_template_areas_chrome158.json"
    ))
    .unwrap();
    assert_eq!(fixture["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        fixture["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/grid-template-areas-chrome-control.mjs"
            ))
        )
    );
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 12);
    let mut failures = Vec::new();
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let areas_rows = parse_authored_rows(&case["areas"]);
        let rows: Vec<Vec<&str>> = areas_rows
            .iter()
            .map(|row| row.split_whitespace().collect())
            .collect();
        let areas_grid: Vec<&[&str]> = rows.iter().map(Vec::as_slice).collect();
        let query = case["query"].as_str().unwrap();
        let got = resolve_grid_area(query, &areas_grid);
        let chrome_valid = case["chromeGridTemplateAreasValid"].as_bool().unwrap();
        if !chrome_valid {
            if got.is_some() {
                failures.push(format!(
                    "{id}: Chrome rejected grid-template-areas, helper returned {got:?}"
                ));
            }
            continue;
        }
        let Some(obj) = case["expectedLines"].as_object() else {
            failures.push(format!(
                "{id}: Chrome accepted grid-template-areas but expectedLines is null"
            ));
            continue;
        };
        let expected = GridLines {
            column_start: u32::try_from(obj["columnStart"].as_u64().unwrap()).unwrap(),
            column_end: u32::try_from(obj["columnEnd"].as_u64().unwrap()).unwrap(),
            row_start: u32::try_from(obj["rowStart"].as_u64().unwrap()).unwrap(),
            row_end: u32::try_from(obj["rowEnd"].as_u64().unwrap()).unwrap(),
        };
        if got != Some(expected) {
            failures.push(format!("{id}: native {got:?}, Chrome {expected:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn parse_authored_rows(raw: &Value) -> Vec<String> {
    raw.as_array()
        .unwrap()
        .iter()
        .map(|v| {
            let s = v.as_str().unwrap();
            s.trim_matches('"').to_string()
        })
        .collect()
}
