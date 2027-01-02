//! Independent Chrome geometry and public native hit controls for 2D embeddings.
use super::{hit, metrics};
use crate::live::{source_id, testing};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[test]
fn embedded_matrix3d_matches_chrome_geometry_clip_hit_and_unrelated_boxes() {
    let data: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/embedded-matrix3d-chrome158.json"
    ))
    .unwrap();
    assert_eq!(
        data["chromeExecutableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    for case in data["cases"].as_array().unwrap() {
        assert!(case["targetHits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|hit| hit == true));
        assert!(case["targetHits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|hit| hit == false));
    }
    verify_controls(
        &data,
        include_bytes!("../../../../scripts/embedded-matrix3d-chrome-control.mjs"),
    );
}

#[test]
fn embedded_matrix3d_coarse_grid_matches_chrome_geometry_clip_hit_and_unrelated_boxes() {
    let data: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/embedded-matrix3d-coarse-chrome158.json"
    ))
    .unwrap();
    verify_controls(
        &data,
        include_bytes!("../../../../scripts/embedded-matrix3d-coarse-chrome-control.mjs"),
    );
}

fn verify_controls(data: &Value, probe: &[u8]) {
    assert_eq!(data["browser"], "158.0.8127.88");
    assert_eq!(data["probeSha256"], format!("{:x}", Sha256::digest(probe)));
    let cases = data["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 72);
    let mut tuples = std::collections::BTreeSet::new();
    let mut transforms = std::collections::BTreeSet::new();
    let mut positives = 0;
    let mut negatives = 0;
    for (index, case) in cases.iter().enumerate() {
        let transform = case["transform"].as_str().unwrap();
        let origin = case["origin"].as_str().unwrap();
        assert!(matches!(origin, "0 0" | "50% 50%"));
        let nested = case["nested"].as_bool().unwrap();
        let clip = case["clip"].as_bool().unwrap();
        assert!(tuples.insert((transform, origin, nested, clip)));
        transforms.insert(transform);
        let points = case["points"].as_array().unwrap();
        let hits = case["targetHits"].as_array().unwrap();
        assert_eq!(points.len(), 192);
        assert_eq!(hits.len(), 192);
        assert!(hits.iter().all(serde_json::Value::is_boolean));
        positives += hits.iter().filter(|hit| *hit == true).count();
        negatives += hits.iter().filter(|hit| *hit == false).count();
        let rects = case["rects"].as_object().unwrap();
        let expected_keys = if nested {
            vec!["inner", "owner", "target", "unrelated"]
        } else {
            vec!["owner", "target", "unrelated"]
        };
        assert_eq!(
            rects
                .keys()
                .map(String::as_str)
                .collect::<std::collections::BTreeSet<_>>(),
            expected_keys
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>()
        );
        for rect in rects.values() {
            assert_eq!(rect.as_array().unwrap().len(), 4);
        }
        for point in points {
            assert_eq!(point.as_array().unwrap().len(), 2);
        }
        let (tree, snapshot, styles) = testing::layout_with_fonts(
            case["html"].as_str().unwrap(),
            "",
            (320.0, 240.0),
            Some(1.0),
            |_| {},
            &crate::test_support::fixture_fonts(),
        );
        for (name, expected) in case["rects"].as_object().unwrap() {
            let id = source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
            let actual = metrics::element_geometry(&snapshot, id).unwrap().bounds;
            for (actual, expected) in [actual.x, actual.y, actual.width, actual.height]
                .into_iter()
                .zip(expected.as_array().unwrap())
            {
                assert!(
                    (f64::from(actual) - expected.as_f64().unwrap()).abs() < 0.001,
                    "case {index} {name}: {actual} vs {expected}"
                );
            }
        }
        let target = source_id(testing::DOCUMENT, tree.get_element_by_id("target").unwrap());
        for (point, expected) in case["points"]
            .as_array()
            .unwrap()
            .iter()
            .zip(case["targetHits"].as_array().unwrap())
        {
            let point = [point[0].as_f64().unwrap(), point[1].as_f64().unwrap()];
            let actual =
                hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), point).unwrap();
            assert_eq!(
                actual.first() == Some(&target),
                expected.as_bool().unwrap(),
                "case {index} at {point:?}"
            );
        }
    }
    assert!(positives > 0 && negatives > 0);
    assert_eq!(tuples.len(), 72);
    let embedded = "1,0,0,0,0,1,0,0,0,0,1,0,7,9,0,1";
    let mut expected = [
        "1,0,0,0,0,1,0,0,0,0,1,0,3,5,0,1",
        "0,1,0,0,-1,0,0,0,0,0,1,0,3,5,0,1",
        "-1,0,0,0,0,1,0,0,0,0,1,0,3,5,0,1",
        "2,0,0,0,0,1,0,0,0,0,1,0,3,5,0,1",
        "1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1",
    ]
    .map(|matrix| format!("matrix3d({matrix})"))
    .into_iter()
    .collect::<std::collections::BTreeSet<_>>();
    expected.extend([
        format!("translate(10px,20px) matrix3d({embedded})"),
        format!("matrix3d({embedded}) translate(10px,20px)"),
        format!("scale(2) matrix3d({embedded})"),
        format!("matrix3d({embedded}) scale(2)"),
    ]);
    assert_eq!(
        transforms
            .into_iter()
            .map(str::to_owned)
            .collect::<std::collections::BTreeSet<_>>(),
        expected
    );
}
