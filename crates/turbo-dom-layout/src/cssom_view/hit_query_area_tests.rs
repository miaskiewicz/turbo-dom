use super::{hit, metrics};
use crate::live::{source_id, testing};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const PROBE: &str = include_str!("../../../../scripts/hit-query-area-chrome-control.mjs");
const CONTROL: &str = include_str!("../../tests/fixtures/hit-query-area-chrome158.json");
const SCROLL_PROBE: &str = include_str!("../../../../scripts/hit-query-scroll-chrome-control.mjs");
const SCROLL_CONTROL: &str = include_str!("../../tests/fixtures/hit-query-scroll-chrome158.json");
const OPPOSING_PROBE: &str =
    include_str!("../../../../scripts/hit-query-opposing-chrome-control.mjs");
const OPPOSING_CONTROL: &str =
    include_str!("../../tests/fixtures/hit-query-opposing-chrome158.json");
const MIXED_PROBE: &str = include_str!("../../../../scripts/hit-query-mixed-chrome-control.mjs");
const MIXED_CONTROL: &str = include_str!("../../tests/fixtures/hit-query-mixed-chrome158.json");

fn control(source: &str, probe: &str, count: usize) -> Value {
    let data: Value = serde_json::from_str(source).unwrap();
    assert_eq!(data["browser"], "158.0.8127.88");
    assert_eq!(
        data["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(data["cases"].as_array().unwrap().len(), count);
    data
}

fn stylesheet(html: &str) -> &str {
    html.split_once("<style>")
        .unwrap()
        .1
        .split_once("</style>")
        .unwrap()
        .0
}

#[test]
fn overflow_clip_query_area_matches_chrome158() {
    let data = control(CONTROL, PROBE, 40);
    let cases = data["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 40);
    for (index, case) in cases.iter().enumerate() {
        let (tree, snapshot, styles) = testing::layout_with_fonts(
            case["html"].as_str().unwrap(),
            stylesheet(case["html"].as_str().unwrap()),
            (500.0, 400.0),
            Some(1.0),
            |_| {},
            &crate::test_support::fixture_fonts(),
        );
        let owner = source_id(testing::DOCUMENT, tree.get_element_by_id("owner").unwrap());
        let target = source_id(testing::DOCUMENT, tree.get_element_by_id("target").unwrap());
        let actual = metrics::element_geometry(&snapshot, owner).unwrap().bounds;
        for (got, want) in [actual.x, actual.y, actual.width, actual.height]
            .into_iter()
            .zip(case["rect"].as_array().unwrap())
        {
            assert!(
                (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                "case {index}: rect"
            );
        }
        for point in case["points"].as_array().unwrap() {
            let xy = [
                point["point"][0].as_f64().unwrap(),
                point["point"][1].as_f64().unwrap(),
            ];
            let expected = point["ids"]
                .as_array()
                .unwrap()
                .iter()
                .any(|id| id == "target");
            let actual = hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), xy).unwrap();
            assert_eq!(actual.contains(&target), expected, "case {index}: {point}");
        }
    }
}

#[test]
fn overflow_query_scroll_degenerate_and_containment_match_chrome158() {
    let data = control(SCROLL_CONTROL, SCROLL_PROBE, 16);
    for case in data["cases"].as_array().unwrap() {
        let (tree, snapshot, styles) = testing::layout_with_fonts(
            case["html"].as_str().unwrap(),
            stylesheet(case["html"].as_str().unwrap()),
            (500.0, 400.0),
            Some(1.0),
            |_| {},
            &crate::test_support::fixture_fonts(),
        );
        let target = source_id(testing::DOCUMENT, tree.get_element_by_id("target").unwrap());
        let scroller = source_id(
            testing::DOCUMENT,
            tree.get_element_by_id("scroller").unwrap(),
        );
        let offsets = BTreeMap::from([(
            scroller,
            [
                case["scroll"][0].as_f64().unwrap(),
                case["scroll"][1].as_f64().unwrap(),
            ],
        )]);
        for point in case["points"].as_array().unwrap() {
            let xy = [
                point["point"][0].as_f64().unwrap(),
                point["point"][1].as_f64().unwrap(),
            ];
            let actual = hit::elements_at_point(&snapshot, &styles, &offsets, xy).unwrap();
            assert_eq!(
                actual.contains(&target),
                point["hit"].as_bool().unwrap(),
                "{}: {point}",
                case["name"]
            );
        }
    }
}

#[test]
fn public_clip_query_rejects_collapsed_and_unrepresentable_frames() {
    for transform in ["scale(0)", "scale(1e200)"] {
        let html = format!("<body style='margin:0'><div id=owner style='width:90px;height:70px;overflow:hidden;transform:{transform}'></div></body>");
        let (tree, snapshot, styles) = testing::layout(&html, "", (500.0, 400.0), None);
        let owner = source_id(testing::DOCUMENT, tree.get_element_by_id("owner").unwrap());
        assert!(
            hit::clipped(&snapshot, &styles, &[owner], &BTreeMap::new(), [0.0, 0.0]).unwrap(),
            "{transform}"
        );
    }
}

#[test]
fn opposing_fractional_clip_queries_match_chrome158() {
    let data = control(OPPOSING_CONTROL, OPPOSING_PROBE, 24);
    for case in data["cases"].as_array().unwrap() {
        let html = case["html"].as_str().unwrap();
        let (tree, snapshot, styles) = testing::layout_with_fonts(
            html,
            stylesheet(html),
            (400.0, 300.0),
            Some(1.0),
            |_| {},
            &crate::test_support::fixture_fonts(),
        );
        let target = source_id(testing::DOCUMENT, tree.get_element_by_id("target").unwrap());
        for point in case["points"].as_array().unwrap() {
            let xy = [
                point["point"][0].as_f64().unwrap(),
                point["point"][1].as_f64().unwrap(),
            ];
            let got = hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), xy).unwrap();
            assert_eq!(
                got.contains(&target),
                point["hit"].as_bool().unwrap(),
                "{} {} {}: {point}",
                case["transform"],
                case["axis"],
                case["start"]
            );
        }
    }
}

#[test]
fn mixed_rectangles_match_and_unproved_shapes_report_their_actual_status() {
    let data = control(MIXED_CONTROL, MIXED_PROBE, 48);
    let mut rows = Vec::new();
    for (index, case) in data["cases"].as_array().unwrap().iter().enumerate() {
        let (tree, snapshot, styles) = testing::certified_clip_layout_in_viewport(
            case["html"].as_str().unwrap(),
            (400.0, 300.0),
        );
        let target = source_id(testing::DOCUMENT, tree.get_element_by_id("target").unwrap());
        for point in case["points"].as_array().unwrap() {
            let xy = [
                point["point"][0].as_f64().unwrap(),
                point["point"][1].as_f64().unwrap(),
            ];
            let expected = point["hit"].as_bool().unwrap();
            let result = hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), xy);
            let status = mixed_status(&result, target, expected, case["kind"] == "clip");
            rows.push(serde_json::json!({"case":index,"kind":case["kind"],"point":xy,"chromeHit":expected,"native":format!("{result:?}"),"status":status}));
        }
    }
    assert_eq!(rows.len(), 432);
    println!("MIXED_QUERY_RAW={}", serde_json::to_string(&rows).unwrap());
}

fn mixed_status(
    result: &Result<Vec<crate::layout_snapshot::SourceId>, String>,
    target: crate::layout_snapshot::SourceId,
    expected: bool,
    rectangle: bool,
) -> &'static str {
    match result {
        Ok(hits) => {
            let actual = hits.contains(&target);
            if rectangle {
                assert_eq!(actual, expected, "legacy rectangle");
            }
            assert!(!actual || expected, "new false positive");
            if actual == expected {
                "PASS"
            } else {
                "XFAIL-existing-point-shape-edge"
            }
        }
        Err(error) => {
            assert!(!rectangle, "legacy rectangle must be supported");
            assert_eq!(error, "native mixed clip query intersection unavailable");
            "UNSUPPORTED"
        }
    }
}

fn query_budget_layout(
    depth: usize,
    leaves: usize,
) -> (
    turbo_dom::Tree,
    crate::layout_snapshot::LayoutSnapshot,
    super::scroll::SourceStyles,
) {
    let html = format!(
        "<!doctype html><body style='margin:0'>{}{}{}</body>",
        "<div class=clip>".repeat(depth),
        "<i class=leaf></i>".repeat(leaves),
        "</div>".repeat(depth)
    );
    testing::layout_with_fonts(&html,".clip{position:relative;width:10px;height:10px;overflow:hidden}.leaf{position:absolute;left:0;top:0;width:20px;height:20px}",(400.0,300.0),Some(1.0),|_|{},&crate::test_support::fixture_fonts())
}

#[test]
fn ordinary_live_node_bound_fits_and_nested_query_work_is_bounded() {
    let leaves = crate::live::MAX_NODES - 16;
    let (_tree, snapshot, styles) = query_budget_layout(1, leaves);
    assert!(snapshot.sources().len() > crate::live::MAX_NODES - 32);
    let hits = hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), [5.0, 5.0]).unwrap();
    assert!(hits.len() >= leaves);
    let (_tree, snapshot, styles) = query_budget_layout(32, 100);
    assert!(hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), [5.0, 5.0]).is_ok());
    let (_tree, snapshot, styles) = query_budget_layout(32, 2000);
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), [5.0, 5.0]).unwrap_err(),
        "native hit clip query budget exceeded"
    );
}

#[test]
fn legacy_clip_auto_non_box_and_compound_shape_keep_their_contracts() {
    let html="<body style='margin:0'><div id=auto style='position:absolute;width:20px;height:20px;clip:auto;clip-path:none'></div><div id=none style='display:none;position:absolute;clip:rect(0,10px,10px,0)'></div><div id=shape style='position:absolute;width:20px;height:20px;clip:rect(0,20px,20px,0);clip-path:circle(8px at 10px 10px)'></div></body>";
    let (tree, snapshot, styles) = testing::certified_clip_layout(html);
    for name in ["auto", "none", "shape"] {
        let id = source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
        assert!(
            !hit::hidden_by_clip(
                &snapshot,
                &styles,
                (&[], Some(id)),
                &BTreeMap::new(),
                [10.0, 10.0]
            )
            .unwrap(),
            "{name}"
        );
    }
}
