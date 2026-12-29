use super::{hit, metrics};
use crate::live::{source_id, testing};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const PROBE: &str = include_str!("../../../../scripts/hit-query-area-chrome-control.mjs");
const CONTROL: &str = include_str!("../../tests/fixtures/hit-query-area-chrome158.json");
const SCROLL_PROBE: &str = include_str!("../../../../scripts/hit-query-scroll-chrome-control.mjs");
const SCROLL_CONTROL: &str = include_str!("../../tests/fixtures/hit-query-scroll-chrome158.json");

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
