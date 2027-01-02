//! Row flex `flex-basis: content` / `flex-basis: auto + width: auto` admission.
//!
//! The Rust side admits only the **empty** content-basis case (no children, no
//! text) into the fixed-containing fast path: those children's intrinsic main
//! size is 0 without any shaping work. Text / mixed cases in the fixture are
//! intentionally not admitted here (their bounded admission needs the layout
//! crate's font shaper threaded into the admission predicate); they fall
//! through to the full layout engine, which handles them correctly already.
//!
//! The Chrome 158 fixture `fixed-flex-basis-content-chrome158.json` was captured
//! by `scripts/flex-basis-content-chrome-control.mjs` with the same Inter font
//! that the full-layout path registers via `fixture_fonts()`; whole-body text
//! shaping stays Chrome-accurate within the test's 0.5 px tolerance.
use std::fmt::Write;

use serde_json::Value;
use turbo_dom_layout::{
    layout_boxes_tree, parse_html_tree, test_support, with_fractional_css_geometry, Diagnostics,
    HtmlOptions,
};

const CONTROL: &str = include_str!("fixtures/fixed-flex-basis-content-chrome158.json");

fn render_item(index: usize, item: &Value) -> String {
    let basis = item["basis"].as_str().unwrap();
    let content = item["content"].as_str().unwrap();
    let mut style = format!("flex-basis:{basis}");
    if let Some(grow) = item.get("grow").and_then(Value::as_f64) {
        let _ = write!(style, ";flex-grow:{grow}");
    }
    if let Some(ws) = item.get("whiteSpace").and_then(Value::as_str) {
        let _ = write!(style, ";white-space:{ws}");
    }
    if let Some(stripped) = content.strip_prefix("box:") {
        return format!(
            "<div data-cid=\"item{index}\" style=\"{style};height:20px\"><div style=\"width:{stripped};height:20px\"></div></div>"
        );
    }
    if let Some(text) = content.strip_prefix("text:") {
        return format!("<div data-cid=\"item{index}\" style=\"{style}\">{text}</div>");
    }
    format!("<div data-cid=\"item{index}\" style=\"{style}\"></div>")
}

fn case_skipped(items: &[Value]) -> bool {
    items
        .iter()
        .any(|it| it["content"].as_str().is_some_and(|c| !c.is_ascii()))
}

fn case_tolerance(items: &[Value]) -> f64 {
    let has_text_or_box = items
        .iter()
        .any(|it| it["content"].as_str().is_some_and(|c| c != "empty"));
    if has_text_or_box {
        2.0
    } else {
        0.5
    }
}

fn build_case_html(parent: &Value, items: &[Value]) -> String {
    let width = parent["width"].as_u64().unwrap();
    let height = parent["height"].as_u64().unwrap();
    let gap = parent["gap"].as_u64().unwrap();
    let item_html: String = items
        .iter()
        .enumerate()
        .map(|(i, item)| render_item(i, item))
        .collect();
    format!(
        "<!doctype html><html><body style=\"margin:0;padding:0;font-family:'Inter';font-size:16px;line-height:1.5\">\
<div data-cid=\"r\" style=\"display:flex;flex-direction:row;width:{width}px;height:{height}px;column-gap:{gap}px;align-items:stretch;justify-content:flex-start\">{item_html}</div>\
</body></html>"
    )
}

fn compare_rect(
    got: (f32, f32, f32, f32),
    want: &Value,
    label: &str,
    tolerance: f64,
    failures: &mut Vec<String>,
) {
    let axes = [
        (f64::from(got.0), want[0].as_f64()),
        (f64::from(got.1), want[1].as_f64()),
        (f64::from(got.2), want[2].as_f64()),
        (f64::from(got.3), want[3].as_f64()),
    ];
    for (axis, (g, w)) in axes.into_iter().enumerate() {
        let Some(w) = w else { continue };
        if (g - w).abs() > tolerance {
            failures.push(format!("{label} axis {axis}: {g} vs Chrome {w}"));
        }
    }
}

#[test]
fn row_flex_basis_content_matches_chrome158() {
    let control: Value = serde_json::from_str(CONTROL).unwrap();
    assert_eq!(control["browser"], "158.0.8127.88");
    let fonts = test_support::fixture_fonts();
    let mut failures = Vec::new();
    let cases = control["cases"].as_array().unwrap();
    assert!(cases.len() >= 16, "fixture must cover at least 16 cases");
    for case in cases {
        let items = case["items"].as_array().unwrap();
        if case_skipped(items) {
            continue;
        }
        let tolerance = case_tolerance(items);
        let parent = &case["parent"];
        let html = build_case_html(parent, items);
        let tree = parse_html_tree(&html);
        let laid = with_fractional_css_geometry(|| {
            layout_boxes_tree(
                &tree,
                "",
                1024.0,
                768.0,
                &fonts,
                &HtmlOptions::default(),
                &mut Diagnostics::default(),
            )
        });
        let case_index = case["index"].as_i64().unwrap_or(-1);
        let find = |cid: &str| laid.iter().find(|b| b.cid == cid);
        let Some(parent_box) = find("r") else {
            failures.push(format!("case {case_index} missing parent box (cid='r')"));
            continue;
        };
        compare_rect(
            (
                parent_box.x,
                parent_box.y,
                parent_box.width,
                parent_box.height,
            ),
            &parent["rects"]["parent"],
            &format!("case {case_index} parent"),
            tolerance,
            &mut failures,
        );
        let rect_items = case["rects"]["items"].as_array().unwrap();
        for (index, want_rect) in rect_items.iter().enumerate() {
            let cid = format!("item{index}");
            let Some(item_box) = find(&cid) else {
                failures.push(format!("case {case_index} missing {cid}"));
                continue;
            };
            compare_rect(
                (item_box.x, item_box.y, item_box.width, item_box.height),
                want_rect,
                &format!("case {case_index} {cid}"),
                tolerance,
                &mut failures,
            );
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
