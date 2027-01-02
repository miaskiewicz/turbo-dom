use super::{hit, metrics, scroll};
use crate::live::{source_id, testing};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const PROBE: &str = include_str!("../../tests/fixtures/hit_clip_ownership_probe.js");
const CONTROL: &str = include_str!("../../tests/fixtures/hit_clip_ownership_chrome159.json");

fn controls() -> Value {
    let data: Value = serde_json::from_str(CONTROL).unwrap();
    assert!(data["browser"].as_str().unwrap().starts_with("159."));
    assert_eq!(
        data["probeSha256"],
        format!("{:x}", Sha256::digest(PROBE.as_bytes()))
    );
    assert_eq!(data["result"].as_array().unwrap().len(), 35);
    data
}

fn verify(case: &Value) {
    let name = case["name"].as_str().unwrap();
    let html = format!("<!doctype html><body>{}", case["body"].as_str().unwrap());
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        &html,
        case["css"].as_str().unwrap(),
        (1280.0, 800.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let control = source_id(
        testing::DOCUMENT,
        tree.get_element_by_id("control").unwrap(),
    );
    let body = source_id(testing::DOCUMENT, tree.query_selector("body").unwrap());
    let scroll = case["read"]["bodyScroll"].as_f64().unwrap();
    let offsets = BTreeMap::from([(body, [0.0, scroll])]);
    let point = [
        case["point"][0].as_f64().unwrap(),
        case["point"][1].as_f64().unwrap(),
    ];
    if case["read"]["controlHit"] == true {
        let rect = metrics::element_geometry(&snapshot, control)
            .unwrap()
            .bounds;
        let shift = scroll::scroll_translation(&snapshot, &styles, control, &offsets).unwrap();
        let got = [
            rect.x - shift[0],
            rect.y - shift[1],
            rect.width,
            rect.height,
        ];
        let want = ["x", "y", "width", "height"]
            .map(|key| case["read"]["rect"][key].as_f64().unwrap() as f32);
        assert_eq!(got, want, "{name}: public geometry");
    }
    let hits = hit::elements_at_point(&snapshot, &styles, &offsets, point).unwrap();
    assert_eq!(
        hits.first() == Some(&control),
        case["read"]["controlHit"].as_bool().unwrap(),
        "{name}: public hit"
    );
}

#[test]
fn propagated_body_does_not_clip_public_hit() {
    let data = controls();
    verify(&data["result"][0]);
}
#[test]
fn fixed_descendant_escapes_ordinary_overflow_for_public_hit() {
    let data = controls();
    verify(&data["result"][4]);
}
#[test]
fn clip_ownership_matches_supported_chrome159_controls() {
    let data = controls();
    let cases = data["result"].as_array().unwrap();
    assert_eq!(
        cases
            .iter()
            .filter(|case| case["unsupported"] == true)
            .count(),
        1
    );
    for case in cases.iter().filter(|case| case["unsupported"] != true) {
        verify(case);
    }
}

#[test]
fn viewport_overflow_uses_the_viewport_instead_of_the_root_border_box() {
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        "<!doctype html><body style='height:40px;overflow:hidden'></body>",
        "",
        (400.0, 300.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let body = source_id(testing::DOCUMENT, tree.query_selector("body").unwrap());
    let root = styles[&body].parent.unwrap();
    let offsets = BTreeMap::new();
    for ancestor in [root, body] {
        assert!(!hit::clipped(&snapshot, &styles, &[ancestor], &offsets, [100.0, 200.0]).unwrap());
        assert!(hit::clipped(&snapshot, &styles, &[ancestor], &offsets, [-1.0, 200.0]).unwrap());
        assert!(hit::clipped(&snapshot, &styles, &[ancestor], &offsets, [400.0, 200.0]).unwrap());
    }
}

#[test]
fn stale_foreign_containment_provenance_is_an_error() {
    let (tree, snapshot, mut styles) = testing::layout_with_fonts(
        "<!doctype html><body></body>",
        "",
        (400.0, 300.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let root = source_id(testing::DOCUMENT, tree.query_selector("html").unwrap());
    let foreign = crate::layout_snapshot::SourceId(u64::MAX - 7);
    styles.insert(
        foreign,
        scroll::SourceStyle {
            style: crate::ComputedStyle::from_pairs([
                ("display", "inline"),
                ("contain", "paint"),
                ("overflow", "clip"),
            ]),
            parent: Some(root),
            tag: "span".into(),
            zoom: 1.0,
        },
    );
    assert_eq!(
        hit::clipped(
            &snapshot,
            &styles,
            &[foreign],
            &BTreeMap::new(),
            [100.0, 200.0]
        )
        .unwrap_err(),
        "native hit containment source missing"
    );
}

#[test]
fn transformed_fixed_descendant_scrolls_and_is_clipped() {
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        "<!doctype html><body style='margin:0'><div id='owner' style='position:absolute;top:60px;width:50px;height:50px;overflow:hidden;transform:translate(0px,0px)'><div id='target' style='position:fixed;left:40px;top:7px;width:20px;height:10px'></div></div></body>",
        "",
        (400.0, 300.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let target = source_id(testing::DOCUMENT, tree.get_element_by_id("target").unwrap());
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]);
    assert_eq!(
        scroll::scroll_translation(&snapshot, &styles, target, &offsets).unwrap(),
        [0.0, 20.0]
    );
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &offsets, [45.0, 50.0])
            .unwrap()
            .first(),
        Some(&target)
    );
    assert_ne!(
        hit::elements_at_point(&snapshot, &styles, &offsets, [55.0, 50.0])
            .unwrap()
            .first(),
        Some(&target)
    );
    let owner = source_id(testing::DOCUMENT, tree.get_element_by_id("owner").unwrap());
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (owner, [0.0, 3.0])]);
    assert_eq!(
        scroll::scroll_translation(&snapshot, &styles, target, &offsets).unwrap(),
        [0.0, 23.0]
    );
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &offsets, [45.0, 45.0])
            .unwrap()
            .first(),
        Some(&target)
    );
}

#[test]
fn fullscreen_boundary_resets_fixed_scroll_ownership() {
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        "<!doctype html><body style='margin:0'><div style='height:100px;transform:translate(1px,0px)'><div id='modal'><div id='inside' style='height:100px;overflow:hidden'><div id='target' style='position:fixed;top:10px;width:20px;height:20px'></div></div></div></div></body>",
        "",
        (400.0, 300.0),
        Some(1.0),
        |tree| {
            let modal = tree.get_element_by_id("modal").unwrap();
            assert!(tree.set_fullscreen_stack(&[modal]));
        },
        &crate::test_support::fixture_fonts(),
    );
    let target = source_id(testing::DOCUMENT, tree.get_element_by_id("target").unwrap());
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]);
    assert_eq!(
        scroll::scroll_translation(&snapshot, &styles, target, &offsets).unwrap(),
        [0.0, 0.0]
    );
}

#[test]
fn transform_inside_fullscreen_establishes_new_fixed_scope() {
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        "<!doctype html><body style='margin:0'><div style='height:100px;transform:translate(1px,0px)'><div id='modal'><div id='inside' style='height:100px;overflow:hidden;transform:translate(1px,0px)'><div id='target' style='position:fixed;top:10px;width:20px;height:20px'></div></div></div></div></body>",
        "",
        (400.0, 300.0),
        Some(1.0),
        |tree| {
            let modal = tree.get_element_by_id("modal").unwrap();
            assert!(tree.set_fullscreen_stack(&[modal]));
        },
        &crate::test_support::fixture_fonts(),
    );
    let target = source_id(testing::DOCUMENT, tree.get_element_by_id("target").unwrap());
    let inside = source_id(testing::DOCUMENT, tree.get_element_by_id("inside").unwrap());
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (inside, [0.0, 3.0])]);
    assert_eq!(
        scroll::scroll_translation(&snapshot, &styles, target, &offsets).unwrap(),
        [0.0, 3.0]
    );
}

#[test]
fn fullscreen_clears_unsupported_outer_fixed_owners() {
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        "<!doctype html><body style='margin:0'><div style='height:100px;filter:blur(0px)'><div id='modal'><div id='target' style='position:fixed;top:10px;width:20px;height:20px'></div></div></div></body>",
        "",
        (400.0, 300.0),
        Some(1.0),
        |tree| {
            let modal = tree.get_element_by_id("modal").unwrap();
            assert!(tree.set_fullscreen_stack(&[modal]));
        },
        &crate::test_support::fixture_fonts(),
    );
    let target = source_id(testing::DOCUMENT, tree.get_element_by_id("target").unwrap());
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]);
    assert_eq!(
        scroll::scroll_translation(&snapshot, &styles, target, &offsets).unwrap(),
        [0.0, 0.0]
    );
}

#[test]
fn containment_scroll_moves_fixed_and_absolute_siblings_together() {
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        "<!doctype html><body style='margin:0'><div style='position:absolute;left:40px;top:30px'><div id='owner' style='width:100px;height:80px;overflow:hidden;contain:paint'><div id='fixed' style='position:fixed;left:5px;top:7px;width:20px;height:10px'></div><div id='absolute' style='position:absolute;left:5px;top:7px;width:20px;height:10px'></div></div></div></body>",
        "",
        (400.0, 300.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let owner = source_id(testing::DOCUMENT, tree.get_element_by_id("owner").unwrap());
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (owner, [0.0, 10.0])]);
    for id in ["fixed", "absolute"] {
        let source = source_id(testing::DOCUMENT, tree.get_element_by_id(id).unwrap());
        assert_eq!(
            scroll::scroll_translation(&snapshot, &styles, source, &offsets).unwrap(),
            [0.0, 30.0],
            "{id}"
        );
    }
}

#[test]
fn redundant_will_change_keeps_fixed_geometry_scroll_hit_and_clip() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-will-change-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-will-change-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["initialHits"], serde_json::json!(["f", ""]));
    assert_eq!(oracle["scrolledHits"], serde_json::json!(["f", ""]));
    assert_eq!(oracle["scroll"], serde_json::json!([20, 10]));
    let html = "<style>body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;will-change:transform;transform:translate(10px,20px)}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}</style><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div></div></div>";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        "body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;will-change:transform;transform:translate(10px,20px)}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}",
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let owner = id("p");
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (owner, [0.0, 10.0])]);
    for (index, name) in ["p", "f", "a"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
        let initial = [rect.x, rect.y, rect.width, rect.height];
        let shift = scroll::scroll_translation(&snapshot, &styles, source, &offsets).unwrap();
        let scrolled = [
            rect.x - shift[0],
            rect.y - shift[1],
            rect.width,
            rect.height,
        ];
        for (actual, key) in [(initial, "initial"), (scrolled, "scrolled")] {
            let expected: Vec<f32> = oracle[key][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    for (offsets, y) in [(BTreeMap::new(), 82.0), (offsets, 52.0)] {
        let inside = hit::elements_at_point(&snapshot, &styles, &offsets, [145.0, y]).unwrap();
        let outside = hit::elements_at_point(&snapshot, &styles, &offsets, [155.0, y]).unwrap();
        assert_eq!(inside.first(), Some(&id("f")));
        assert!(!outside.contains(&id("f")));
    }
}

#[test]
fn standalone_will_change_owner_matches_chrome_geometry_scroll_hit_and_clip() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/will-change-owner-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/will-change-owner-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["initialHits"], serde_json::json!(["f", ""]));
    assert_eq!(oracle["scrolledHits"], serde_json::json!(["f", ""]));
    assert_eq!(oracle["scroll"], serde_json::json!([20, 10]));
    let html = "<style>body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;will-change:transform}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}</style><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div></div>";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        "body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;will-change:transform}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}",
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let owner = id("p");
    let extent = scroll::scroll_metrics(&snapshot, &styles, owner).unwrap();
    assert_eq!([extent.width, extent.height], [110, 260]);
    assert_eq!(oracle["scrollExtent"], serde_json::json!([110, 260]));
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (owner, [0.0, 10.0])]);
    for (index, name) in ["p", "f", "a"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
        let initial = [rect.x, rect.y, rect.width, rect.height];
        let shift = scroll::scroll_translation(&snapshot, &styles, source, &offsets).unwrap();
        let scrolled = [
            rect.x - shift[0],
            rect.y - shift[1],
            rect.width,
            rect.height,
        ];
        for (actual, key) in [(initial, "initial"), (scrolled, "scrolled")] {
            let expected: Vec<f32> = oracle[key][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    for (offsets, y) in [(BTreeMap::new(), 62.0), (offsets, 32.0)] {
        let inside = hit::elements_at_point(&snapshot, &styles, &offsets, [135.0, y]).unwrap();
        let outside = hit::elements_at_point(&snapshot, &styles, &offsets, [145.0, y]).unwrap();
        assert_eq!(inside.first(), Some(&id("f")));
        assert!(!outside.contains(&id("f")));
    }
}

#[test]
fn standalone_will_change_rejects_stale_or_missing_source_styles() {
    let html =
        "<body><div id=p><div id=owner><div id=f></div></div></div><div id=other></div></body>";
    let css = "body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:100px}#owner{display:block;width:100px;height:80px;will-change:transform}#f{position:fixed;left:5px;top:7px;width:20px;height:10px}#other{display:block;width:99px;height:80px}";
    let (tree, snapshot, mut styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let owner = id("owner");
    let fixed = id("f");
    let root = source_id(testing::DOCUMENT, tree.query_selector("html").unwrap());
    let check = |styles: &scroll::SourceStyles| {
        assert!(scroll::scroll_translation(&snapshot, styles, fixed, &BTreeMap::new()).is_err());
        assert!(scroll::scroll_metrics(&snapshot, styles, owner).is_err());
        assert!(scroll::viewport_metrics(&snapshot, styles, root, [200.0, 200.0]).is_err());
        assert!(hit::elements_at_point(&snapshot, styles, &BTreeMap::new(), [50.0, 40.0]).is_err());
    };
    let old_style = styles.get(&owner).unwrap().style.clone();
    let replacement = styles.get(&id("other")).unwrap().style.clone();
    styles.get_mut(&owner).unwrap().style = replacement;
    check(&styles);
    styles.get_mut(&owner).unwrap().style = old_style.clone();
    styles
        .get_mut(&owner)
        .unwrap()
        .style
        .set("width", "99px".into());
    check(&styles);
    styles.get_mut(&owner).unwrap().style = old_style;
    let old_parent = styles.get(&owner).unwrap().parent;
    styles.get_mut(&owner).unwrap().parent = None;
    check(&styles);
    styles.get_mut(&owner).unwrap().parent = old_parent;
    let saved = styles.remove(&owner).unwrap();
    check(&styles);
    styles.insert(owner, saved);
    let saved = styles.remove(&id("p")).unwrap();
    check(&styles);
    styles.insert(id("p"), saved);
}

#[test]
fn standalone_will_change_under_transformed_ancestor_matches_chrome() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/will-change-owner-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/will-change-owner-chrome-control.mjs"
            ))
        )
    );
    let html = "<body><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div></div></body>";
    let css = "body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px;width:100px;height:80px;transform:translate(5px,7px)}#p{width:100px;height:80px;overflow:hidden;will-change:transform}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let extent = scroll::scroll_metrics(&snapshot, &styles, id("p")).unwrap();
    assert_eq!([extent.width, extent.height], [110, 260]);
    assert_eq!(
        oracle["nested"]["scrollExtent"],
        serde_json::json!([110, 260])
    );
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("p"), [0.0, 10.0])]);
    for (index, name) in ["w", "p", "f", "a"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
        let shift = scroll::scroll_translation(&snapshot, &styles, source, &offsets).unwrap();
        for (actual, key) in [
            ([rect.x, rect.y, rect.width, rect.height], "initial"),
            (
                [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ],
                "scrolled",
            ),
        ] {
            let expected: Vec<f32> = oracle["nested"][key][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    for (offsets, y) in [(BTreeMap::new(), 69.0), (offsets, 39.0)] {
        assert_eq!(
            hit::elements_at_point(&snapshot, &styles, &offsets, [140.0, y])
                .unwrap()
                .first(),
            Some(&id("f"))
        );
        assert!(
            !hit::elements_at_point(&snapshot, &styles, &offsets, [150.0, y])
                .unwrap()
                .contains(&id("f"))
        );
    }
    assert_eq!(
        oracle["nested"]["initialHits"],
        serde_json::json!(["f", ""])
    );
    assert_eq!(
        oracle["nested"]["scrolledHits"],
        serde_json::json!(["f", ""])
    );
}

#[test]
fn standalone_will_change_under_fixed_ancestor_preserves_legacy_absolute_owner() {
    let html =
        "<body><div id=p><div id=spacer></div><div id=owner><div id=a></div></div></div></body>";
    let css = "body{margin:0}#p{position:fixed;left:40px;top:30px;width:100px;height:100px}#spacer{height:20px}#owner{width:100px;height:80px;overflow:hidden;will-change:transform}#a{position:absolute;left:5px;top:7px;width:20px;height:10px}";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let rect = metrics::element_geometry(&snapshot, id("a"))
        .unwrap()
        .bounds;
    assert_eq!(
        [rect.x, rect.y, rect.width, rect.height],
        [45.0, 37.0, 20.0, 10.0]
    );
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("owner"), [0.0, 10.0])]);
    assert_eq!(
        scroll::scroll_translation(&snapshot, &styles, id("a"), &offsets).unwrap(),
        [0.0, 0.0]
    );
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &offsets, [50.0, 40.0])
            .unwrap()
            .first(),
        Some(&id("a"))
    );
}

#[test]
fn standalone_will_change_anchors_absolute_child_without_fixed_sibling() {
    let html = "<body><div id=w><div id=p><div id=fill></div><div id=a></div></div></div></body>";
    let css = "body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;will-change:transform}#fill{height:200px}#a{position:absolute;left:5px;top:27px;width:20px;height:10px}";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let target = id("a");
    let rect = metrics::element_geometry(&snapshot, target).unwrap().bounds;
    assert_eq!(
        [rect.x, rect.y, rect.width, rect.height],
        [45.0, 57.0, 20.0, 10.0]
    );
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("p"), [0.0, 10.0])]);
    assert_eq!(
        scroll::scroll_translation(&snapshot, &styles, target, &offsets).unwrap(),
        [0.0, 30.0]
    );
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &offsets, [50.0, 32.0])
            .unwrap()
            .first(),
        Some(&target)
    );
}

#[test]
fn composed_transform_fixed_descendant_hits_and_clips_at_used_frame() {
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        "<!doctype html><body style='margin:0'><div style='position:absolute;left:40px;top:30px;width:30px;height:30px;overflow:hidden;transform:translate(1px,2px) translate(3px,4px)'><div id='target' style='position:fixed;left:25px;top:7px;width:20px;height:10px'></div></div></body>",
        "",
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let target = source_id(testing::DOCUMENT, tree.get_element_by_id("target").unwrap());
    let offsets = BTreeMap::new();
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &offsets, [71.0, 45.0])
            .unwrap()
            .first(),
        Some(&target)
    );
    assert_ne!(
        hit::elements_at_point(&snapshot, &styles, &offsets, [76.0, 45.0])
            .unwrap()
            .first(),
        Some(&target)
    );
}

#[test]
fn planar_3d_preserve_depth_does_not_guess_hit_order() {
    use crate::live::{LiveOptions, LiveStyle, LiveTree, OriginRules};
    use crate::{Diagnostics, FontRegistry, ImageCtx, NoImages};
    use turbo_dom::{Handle, Tree};
    let control: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-planar-depth-chrome158.json"
    ))
    .unwrap();
    assert_eq!(control["browser"], "158.0.8127.88");
    assert_eq!(control["hit"], "front");
    assert_eq!(
        control["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-planar-depth-chrome-control.mjs"
            ))
        )
    );
    // Chrome 158 hits `front`; flattened paint would incorrectly hit `back`.
    let cases = [
        "<!doctype html><body style='margin:0'><div style='position:absolute;left:40px;top:30px;width:100px;height:80px;transform:rotateZ(0deg);transform-style:preserve-3d'><div id='front' style='position:fixed;left:0;top:0;width:20px;height:20px;transform:translateZ(100px)'></div><div id='back' style='position:fixed;left:0;top:0;width:20px;height:20px;transform:translateZ(0px)'></div></div></body>",
        "<!doctype html><body style='transform-style:preserve-3d'><div style='width:100px;height:80px;transform:rotateZ(0deg)'><div style='position:fixed;width:20px;height:20px'></div></div></body>",
        "<!doctype html><body><div style='width:100px;height:80px;transform:rotateZ(0deg)'><div style='position:fixed;width:20px;height:20px;transform:translateZ(100px)'></div></div></body>",
        "<!doctype html><body><div style='width:100px;height:80px;transform:rotateZ(0deg)'><div style='transform-style:preserve-3d'><div style='position:fixed;width:20px;height:20px'></div></div></div></body>",
    ];
    let mut outcomes = Vec::new();
    for (index, html) in cases.into_iter().enumerate() {
        let tree = Tree::parse(html);
        let children = testing::light_children(&tree);
        let capture = testing::capture_light(&tree, &children);
        let matched = testing::prematch(&tree, "", 200.0);
        let origins: Vec<_> = matched
            .iter()
            .map(|(origin, rules)| OriginRules {
                origin: *origin,
                rules: rules.iter().map(Some).collect(),
            })
            .collect();
        let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
        let style = LiveStyle {
            tree: LiveTree {
                tree: &tree,
                document: testing::DOCUMENT,
                children: &provider,
            },
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(crate::style::parse_declarations(text)),
        };
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        let inputs = crate::layout_snapshot::SnapshotInputs {
            width: 200.0,
            height: 200.0,
            fonts: &fonts,
            images: &images,
        };
        let result = crate::live::snapshot(
            &style,
            &capture,
            &LiveOptions { layout_scale: 1.0 },
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default(),
        );
        let actual = match &result {
            Ok(_) => "Ok(snapshot)".to_owned(),
            Err(error) => format!("Err({error:?})"),
        };
        let expected = if index == 2 {
            // Flat single-depth case: exact Chrome proof, no preserve-3d group.
            const RAW: &[u8] =
                include_bytes!("../../tests/fixtures/flat3d-old-depth-cases-chrome158.json");
            assert_eq!(
                format!("{:x}", Sha256::digest(RAW)),
                "0e97d34444465fafb7b8b36cb4eae0a6f9706164f9041bf4b80b39d653e70854"
            );
            let measured: Value = serde_json::from_slice(RAW).unwrap();
            assert_eq!(measured["cases"][2]["html"], html);
            let (snapshot, ()) = result
                .as_ref()
                .expect("proved flat-depth case remains supported");
            let target = tree.query_selector("body > div > div").unwrap();
            let rect = metrics::element_geometry(snapshot, source_id(testing::DOCUMENT, target))
                .unwrap()
                .bounds;
            let expected_rect = measured["cases"][2]["fixedChildren"][0]["rect"]
                .as_array()
                .unwrap();
            assert_eq!(expected_rect.len(), 4);
            assert_eq!(
                [rect.x, rect.y, rect.width, rect.height].map(f64::from),
                std::array::from_fn::<_, 4, _>(|i| expected_rect[i].as_f64().unwrap())
            );
            true
        } else {
            matches!(
                result,
                Err(crate::live::LiveError::Snapshot(
                    crate::layout_snapshot::SvgSnapshotError::Text(
                        crate::layout_snapshot::TextSnapshotError::Snapshot(
                            crate::layout_snapshot::SnapshotError::UnsupportedFixedContainingBlock
                        )
                    )
                ))
            )
        };
        outcomes.push((index, expected, actual));
    }
    println!(
        "PRESERVE_DEPTH_ROWS={}",
        serde_json::to_string(&outcomes).unwrap()
    );
    for (index, expected, actual) in outcomes {
        assert!(expected, "case {index}: {actual}");
    }
}

#[test]
fn inline_block_fixed_descendant_scrolls_and_is_clipped() {
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        "<!doctype html><body style='margin:0;line-height:0;height:1000px'><span style='display:inline-block;width:100px;height:80px;margin-left:40px;margin-top:30px;vertical-align:top;overflow:hidden;transform:translate(10px,20px)'><span id='target' style='position:fixed;left:90px;top:7px;width:20px;height:10px'></span></span></body>",
        "",
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let target = source_id(testing::DOCUMENT, tree.get_element_by_id("target").unwrap());
    let offsets = BTreeMap::new();
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &offsets, [145.0, 60.0])
            .unwrap()
            .first(),
        Some(&target)
    );
    assert_ne!(
        hit::elements_at_point(&snapshot, &styles, &offsets, [155.0, 60.0])
            .unwrap()
            .first(),
        Some(&target)
    );
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]);
    assert_eq!(
        scroll::scroll_translation(&snapshot, &styles, target, &offsets).unwrap(),
        [0.0, 20.0]
    );
}

#[test]
fn relative_inline_block_fixed_descendant_scrolls_and_is_clipped() {
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        "<!doctype html><body style='margin:0;line-height:0;height:1000px'><span style='display:inline-block;position:relative;left:8px;top:6px;width:100px;height:80px;margin-left:40px;margin-top:30px;vertical-align:top;overflow:hidden;transform:translate(10px,20px)'><span id='target' style='position:fixed;left:90px;top:7px;width:20px;height:10px'></span></span></body>",
        "",
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let target = source_id(testing::DOCUMENT, tree.get_element_by_id("target").unwrap());
    let offsets = BTreeMap::new();
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &offsets, [153.0, 66.0])
            .unwrap()
            .first(),
        Some(&target)
    );
    assert_ne!(
        hit::elements_at_point(&snapshot, &styles, &offsets, [163.0, 66.0])
            .unwrap()
            .first(),
        Some(&target)
    );
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]);
    assert_eq!(
        scroll::scroll_translation(&snapshot, &styles, target, &offsets).unwrap(),
        [0.0, 20.0]
    );
}

#[test]
fn live_relative_inline_variable_insets_remain_guarded() {
    use crate::live::{LiveOptions, LiveStyle, LiveTree, OriginRules};
    use crate::{Diagnostics, FontRegistry, ImageCtx, NoImages};
    use turbo_dom::{Handle, Tree};
    for (html, css) in [
        (
            "<body><span style='display:inline-block;width:100px;height:80px;vertical-align:top;position:relative;transform:translate(1px,2px);--x:1px\u{a0};left:var(--x)'><span style='position:fixed;width:20px;height:10px'></span></span></body>",
            "",
        ),
        (
            "<body><span id='owner' style='display:inline-block;width:100px;height:80px;vertical-align:top;position:relative;transform:translate(1px,2px)'><span style='position:fixed;width:20px;height:10px'></span></span></body>",
            "#owner { --x:1px\u{a0};left:var(--x) }",
        ),
        (
            "<body style='position:relative;--x:1px\u{a0};left:var(--x)'><span style='display:inline-block;width:100px;height:80px;vertical-align:top;position:relative;left:inherit;transform:translate(1px,2px)'><span style='position:fixed;width:20px;height:10px'></span></span></body>",
            "",
        ),
    ] {
        let tree = Tree::parse(html);
        let children = testing::light_children(&tree);
        let capture = testing::capture_light(&tree, &children);
        let matched = testing::prematch(&tree, css, 200.0);
        let origins: Vec<_> = matched
            .iter()
            .map(|(origin, rules)| OriginRules {
                origin: *origin,
                rules: rules.iter().map(Some).collect(),
            })
            .collect();
        let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
        let style = LiveStyle {
            tree: LiveTree {
                tree: &tree,
                document: testing::DOCUMENT,
                children: &provider,
            },
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(crate::style::parse_declarations(text)),
        };
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        let inputs = crate::layout_snapshot::SnapshotInputs {
            width: 200.0,
            height: 200.0,
            fonts: &fonts,
            images: &images,
        };
        let result = crate::live::snapshot(
            &style,
            &capture,
            &LiveOptions { layout_scale: 1.0 },
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default(),
        );
        assert!(
            matches!(
                result,
                Err(crate::live::LiveError::Snapshot(
                    crate::layout_snapshot::SvgSnapshotError::Text(
                        crate::layout_snapshot::TextSnapshotError::Snapshot(
                            crate::layout_snapshot::SnapshotError::UnsupportedFixedContainingBlock
                        )
                    )
                ))
            ),
            "{html} {css}"
        );
    }
}

#[test]
fn baseline_inline_block_requires_proof_and_matches_chrome() {
    use crate::live::{LiveOptions, LiveStyle, LiveTree, OriginRules};
    use crate::{Diagnostics, ImageCtx, NoImages};
    use turbo_dom::{Handle, Tree};
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-inline-block-chrome158.json"
    ))
    .unwrap();
    let pseudo: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-inline-baseline-pseudo-chrome158.json"
    ))
    .unwrap();
    assert_eq!(pseudo["browser"], "158.0.8127.88");
    assert_eq!(
        pseudo["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-inline-baseline-pseudo-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(pseudo["cases"][0]["rects"][0][1], 240);
    assert_eq!(pseudo["cases"][1]["rects"][0][1], 200);
    for case in oracle["cases"].as_array().unwrap().iter().filter(|case| {
        !case["owner"]
            .as_str()
            .unwrap()
            .contains("vertical-align:top")
    }) {
        let flow = if case["flow"] == true {
            "<span style='display:block;width:40px;height:20px'></span>"
        } else {
            ""
        };
        let absolute = if case["absolute"] == true {
            "<span id='absolute' style='position:absolute;left:5px;top:7px;width:20px;height:10px'></span>"
        } else {
            ""
        };
        let after = if case["after"] == true {
            "<span id='after' style='display:inline-block;width:10px;height:10px;vertical-align:top'></span>"
        } else {
            ""
        };
        let html = format!(
            "<!doctype html><body style='margin:0;line-height:24px;font-family:Inter;font-size:16px'>Hello<span id='owner' style='{}'>{flow}<span id='target' style='{}'></span>{absolute}</span>{after}</body>",
            case["owner"].as_str().unwrap(),
            case["fixed"].as_str().unwrap()
        );
        let tree = Tree::parse(&html);
        let children = testing::light_children(&tree);
        let capture = testing::capture_light(&tree, &children);
        let matched = testing::prematch(&tree, "", 200.0);
        let origins: Vec<_> = matched
            .iter()
            .map(|(origin, rules)| OriginRules {
                origin: *origin,
                rules: rules.iter().map(Some).collect(),
            })
            .collect();
        let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
        let style = LiveStyle {
            tree: LiveTree {
                tree: &tree,
                document: testing::DOCUMENT,
                children: &provider,
            },
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(crate::style::parse_declarations(text)),
        };
        let fonts = crate::test_support::fixture_fonts();
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        let inputs = crate::layout_snapshot::SnapshotInputs {
            width: 200.0,
            height: 200.0,
            fonts: &fonts,
            images: &images,
        };
        let options = LiveOptions { layout_scale: 1.0 };
        assert!(crate::live::snapshot(
            &style,
            &capture,
            &options,
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default()
        )
        .is_err());
        let (snapshot, styles) = crate::live::snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &capture,
            &options,
            &[],
            |styled| Ok(testing::collect(styled)),
            &inputs,
            &mut Diagnostics::default(),
        )
        .unwrap();
        let ids = baseline_case_ids(case);
        for (index, id) in ids.into_iter().enumerate() {
            let source = source_id(testing::DOCUMENT, tree.get_element_by_id(id).unwrap());
            let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
            for (actual, expected) in [rect.x, rect.y, rect.width, rect.height]
                .into_iter()
                .zip(case["rects"][index].as_array().unwrap())
            {
                assert!(
                    (f64::from(actual) - expected.as_f64().unwrap()).abs() < 0.02,
                    "{case}: {id}: {actual} vs {expected}"
                );
            }
        }
        if case["owner"].as_str().unwrap().contains("overflow:hidden") {
            let target = source_id(testing::DOCUMENT, tree.get_element_by_id("target").unwrap());
            let offsets = BTreeMap::new();
            let owner = source_id(testing::DOCUMENT, tree.get_element_by_id("owner").unwrap());
            let owner_rect = metrics::element_geometry(&snapshot, owner).unwrap().bounds;
            let target_rect = metrics::element_geometry(&snapshot, target).unwrap().bounds;
            let inside = [
                f64::from(target_rect.x) + 5.0,
                f64::from(target_rect.y) + 3.0,
            ];
            let outside = [
                f64::from(owner_rect.x + owner_rect.width) + 3.0,
                f64::from(target_rect.y) + 3.0,
            ];
            assert_eq!(
                hit::elements_at_point(&snapshot, &styles, &offsets, inside)
                    .unwrap()
                    .first(),
                Some(&target)
            );
            assert_ne!(
                hit::elements_at_point(&snapshot, &styles, &offsets, outside)
                    .unwrap()
                    .first(),
                Some(&target)
            );
            let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]);
            assert_eq!(
                scroll::scroll_translation(&snapshot, &styles, target, &offsets).unwrap(),
                [0.0, 20.0]
            );
        }
    }
}

fn baseline_case_ids(case: &Value) -> Vec<&'static str> {
    let mut ids = vec!["owner", "target"];
    if case["absolute"] == true {
        ids.push("absolute");
    }
    if case["after"] == true {
        ids.push("after");
    }
    ids
}

#[test]
fn large_baseline_fixed_owner_is_guarded_with_proof() {
    use crate::live::{LiveOptions, LiveStyle, LiveTree, OriginRules};
    use crate::{Diagnostics, FontRegistry, ImageCtx, NoImages};
    use turbo_dom::{Handle, Tree};
    for (has_fixed, position) in [
        (true, ""),
        (false, ""),
        (true, "position:relative;left:8px;"),
        (false, "position:relative;left:8px;"),
    ] {
        let fixed = if has_fixed {
            "<span style='position:fixed;width:20px;height:10px'></span>"
        } else {
            ""
        };
        let html = format!(
            "<body><span style='display:inline-block;width:100px;height:80px;{position}transform:translate(1px,2px)'>{fixed}</span>{}</body>",
            "<div></div>".repeat(256)
        );
        let tree = Tree::parse(&html);
        let children = testing::light_children(&tree);
        let capture = testing::capture_light(&tree, &children);
        let matched = testing::prematch(&tree, "", 200.0);
        let origins: Vec<_> = matched
            .iter()
            .map(|(origin, rules)| OriginRules {
                origin: *origin,
                rules: rules.iter().map(Some).collect(),
            })
            .collect();
        let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
        let style = LiveStyle {
            tree: LiveTree {
                tree: &tree,
                document: testing::DOCUMENT,
                children: &provider,
            },
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(crate::style::parse_declarations(text)),
        };
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        let inputs = crate::layout_snapshot::SnapshotInputs {
            width: 200.0,
            height: 200.0,
            fonts: &fonts,
            images: &images,
        };
        let result = crate::live::snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &capture,
            &LiveOptions { layout_scale: 1.0 },
            &[],
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default(),
        );
        assert_eq!(result.is_err(), has_fixed);
    }
}

#[test]
fn column_flex_fixed_geometry_requires_proof_and_matches_chrome() {
    use crate::live::{LiveOptions, LiveStyle, LiveTree, OriginRules};
    use crate::{Diagnostics, FontRegistry, ImageCtx, NoImages};
    use turbo_dom::{Handle, Tree};
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-column-flex-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-column-flex-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../tests/fixtures/fixed-column-flex-chrome158.json"
            ))
        ),
        "522a5d40f06f98bbd9d00e90241d57b1a5e67ee5859331262914933d0b4544b3"
    );
    let cases = oracle["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 25);
    assert_eq!(
        cases[23],
        serde_json::json!({
            "parent": "display:flex;flex-direction:column;width:150px;height:50px",
            "item": "width:100px;height:80px;flex-grow:-1;transform:translate(1px,0px)",
            "unsupported": true,
            "rects": [[1,0,100,50], [51,25,20,25]]
        })
    );
    assert_eq!(oracle["cases"][0]["rects"][0][3], 50);
    let pseudo = oracle["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["pseudo"] == true)
        .unwrap();
    assert_eq!(pseudo["rects"][0][3], 80);
    for (case_index, case) in cases.iter().enumerate() {
        if case["pseudo"] == true {
            continue;
        }
        let fixed = case["fixed"]
            .as_str()
            .unwrap_or("position:fixed;left:50%;top:50%;width:20%;height:50%");
        let html = format!(
            "<body style='margin:0'><div style='{}'><div id='owner' style='{}'><div id='target' style='{fixed}'></div></div></div></body>",
            case["parent"].as_str().unwrap(),
            case["item"].as_str().unwrap()
        );
        let tree = Tree::parse(&html);
        let children = testing::light_children(&tree);
        let capture = testing::capture_light(&tree, &children);
        let matched = testing::prematch(&tree, "", 200.0);
        let origins: Vec<_> = matched
            .iter()
            .map(|(origin, rules)| OriginRules {
                origin: *origin,
                rules: rules.iter().map(Some).collect(),
            })
            .collect();
        let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
        let style = LiveStyle {
            tree: LiveTree {
                tree: &tree,
                document: testing::DOCUMENT,
                children: &provider,
            },
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(crate::style::parse_declarations(text)),
        };
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        let inputs = crate::layout_snapshot::SnapshotInputs {
            width: 200.0,
            height: 200.0,
            fonts: &fonts,
            images: &images,
        };
        let options = LiveOptions { layout_scale: 1.0 };
        assert!(crate::live::snapshot(
            &style,
            &capture,
            &options,
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default()
        )
        .is_err());
        let result = crate::live::snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &capture,
            &options,
            &[],
            |styled| Ok(testing::collect(styled)),
            &inputs,
            &mut Diagnostics::default(),
        );
        // This exact invalid literal is discarded before winner selection.
        // Every other historical unsupported case keeps its rejection check.
        let discarded_negative_grow = case_index == 23;
        if case["unsupported"] == true && !discarded_negative_grow {
            assert!(result.is_err(), "{case}");
            continue;
        }
        let (snapshot, styles) = result.unwrap();
        if discarded_negative_grow {
            let owner = source_id(testing::DOCUMENT, tree.get_element_by_id("owner").unwrap());
            // Omitted longhand and shorthand select the typed initial grow of zero.
            assert_eq!(styles[&owner].style.get("flex-grow"), None);
            assert_eq!(styles[&owner].style.get("flex"), None);
        }
        for (index, id) in ["owner", "target"].into_iter().enumerate() {
            let source = source_id(testing::DOCUMENT, tree.get_element_by_id(id).unwrap());
            let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
            for (actual, expected) in [rect.x, rect.y, rect.width, rect.height]
                .into_iter()
                .zip(case["rects"][index].as_array().unwrap())
            {
                assert!(
                    (f64::from(actual) - expected.as_f64().unwrap()).abs() < 0.001,
                    "{case}: {id}: {actual} vs {expected}"
                );
            }
        }
        if case["fixed"].is_string() {
            let target = source_id(testing::DOCUMENT, tree.get_element_by_id("target").unwrap());
            let owner = source_id(testing::DOCUMENT, tree.get_element_by_id("owner").unwrap());
            let owner_rect = metrics::element_geometry(&snapshot, owner).unwrap().bounds;
            let target_rect = metrics::element_geometry(&snapshot, target).unwrap().bounds;
            let inside = [
                f64::from(target_rect.x) + 5.0,
                f64::from(target_rect.y) + 3.0,
            ];
            let outside = [
                f64::from(owner_rect.x + owner_rect.width) + 3.0,
                f64::from(target_rect.y) + 3.0,
            ];
            let offsets = BTreeMap::new();
            assert_eq!(
                hit::elements_at_point(&snapshot, &styles, &offsets, inside)
                    .unwrap()
                    .first(),
                Some(&target)
            );
            assert_ne!(
                hit::elements_at_point(&snapshot, &styles, &offsets, outside)
                    .unwrap()
                    .first(),
                Some(&target)
            );
            let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]);
            assert_eq!(
                scroll::scroll_translation(&snapshot, &styles, target, &offsets).unwrap(),
                [0.0, 20.0]
            );
        }
    }
}

#[test]
fn column_proof_does_not_change_item_without_fixed_child() {
    use crate::live::{LiveOptions, LiveStyle, LiveTree, OriginRules};
    use crate::{Diagnostics, FontRegistry, ImageCtx, NoImages};
    use turbo_dom::{Handle, Tree};
    let tree = Tree::parse(
        "<body style='margin:0'><div style='display:flex;flex-direction:column;width:150px;height:50px'><div id='owner' style='width:100px;height:80px;transform:translate(1px,0px)'><div style='position:absolute;width:20px;height:10px'></div></div></div></body>",
    );
    let children = testing::light_children(&tree);
    let capture = testing::capture_light(&tree, &children);
    let matched = testing::prematch(&tree, "", 200.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: LiveTree {
            tree: &tree,
            document: testing::DOCUMENT,
            children: &provider,
        },
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(crate::style::parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = crate::layout_snapshot::SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    let options = LiveOptions { layout_scale: 1.0 };
    let (before, ()) = crate::live::snapshot(
        &style,
        &capture,
        &options,
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let (after, ()) = crate::live::snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &capture,
        &options,
        &[],
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let owner = source_id(testing::DOCUMENT, tree.get_element_by_id("owner").unwrap());
    assert_eq!(
        metrics::element_geometry(&before, owner).unwrap().bounds,
        metrics::element_geometry(&after, owner).unwrap().bounds
    );
}

#[test]
fn column_flex_variable_and_malformed_factors_remain_guarded() {
    use crate::live::{LiveOptions, LiveStyle, LiveTree, OriginRules};
    use crate::{Diagnostics, FontRegistry, ImageCtx, NoImages};
    use turbo_dom::{Handle, Tree};
    for (css, parent_style, item_style) in [
        ("", "", "--x:1\u{a0};flex-grow:var(--x)"),
        ("#owner { --x:1px\u{a0}; flex-basis:var(--x) }", "", ""),
        ("", "--x:1\u{a0};flex-grow:var(--x)", "flex-grow:inherit"),
        ("", "", "flex-grow:var(--missing,1)"),
        ("", "", "flex-grow:1\u{a0}"),
        ("", "", "flex-shrink:1\x0b"),
        ("", "", "flex-basis:auto\u{a0}"),
        ("", "", "flex-grow:1."),
    ] {
        let html = format!(
            "<body style='{parent_style}'><div style='display:flex;flex-direction:column;width:150px;height:50px'><div id='owner' style='width:100px;height:80px;transform:translate(1px,0px);{item_style}'><div style='position:fixed;width:20px;height:10px'></div></div></div></body>"
        );
        let tree = Tree::parse(&html);
        let children = testing::light_children(&tree);
        let capture = testing::capture_light(&tree, &children);
        let matched = testing::prematch(&tree, css, 200.0);
        let origins: Vec<_> = matched
            .iter()
            .map(|(origin, rules)| OriginRules {
                origin: *origin,
                rules: rules.iter().map(Some).collect(),
            })
            .collect();
        let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
        let style = LiveStyle {
            tree: LiveTree {
                tree: &tree,
                document: testing::DOCUMENT,
                children: &provider,
            },
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(crate::style::parse_declarations(text)),
        };
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        let inputs = crate::layout_snapshot::SnapshotInputs {
            width: 200.0,
            height: 200.0,
            fonts: &fonts,
            images: &images,
        };
        let result = crate::live::snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &capture,
            &LiveOptions { layout_scale: 1.0 },
            &[],
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default(),
        );
        assert!(result.is_err(), "{css} {parent_style} {item_style}");
    }
}

#[test]
fn column_flex_nested_in_flex_or_grid_remains_guarded() {
    use crate::live::{LiveOptions, LiveStyle, LiveTree, OriginRules};
    use crate::{Diagnostics, FontRegistry, ImageCtx, NoImages};
    use turbo_dom::{Handle, Tree};
    for outer in ["display:flex;width:80px", "display:grid;width:80px"] {
        let html = format!(
            "<body><div style='{outer}'><div style='display:flex;flex-direction:column;width:150px;height:50px'><div style='width:100px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;left:50%;top:50%;width:20%;height:50%'></div></div></div></div></body>"
        );
        let tree = Tree::parse(&html);
        let children = testing::light_children(&tree);
        let capture = testing::capture_light(&tree, &children);
        let matched = testing::prematch(&tree, "", 200.0);
        let origins: Vec<_> = matched
            .iter()
            .map(|(origin, rules)| OriginRules {
                origin: *origin,
                rules: rules.iter().map(Some).collect(),
            })
            .collect();
        let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
        let style = LiveStyle {
            tree: LiveTree {
                tree: &tree,
                document: testing::DOCUMENT,
                children: &provider,
            },
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(crate::style::parse_declarations(text)),
        };
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        let inputs = crate::layout_snapshot::SnapshotInputs {
            width: 200.0,
            height: 200.0,
            fonts: &fonts,
            images: &images,
        };
        let result = crate::live::snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &capture,
            &LiveOptions { layout_scale: 1.0 },
            &[],
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default(),
        );
        assert!(result.is_err(), "{outer}");
    }
}

#[test]
fn standalone_individual_identity_owner_matches_chrome_geometry_scroll_hit_and_clip() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-identity-owner-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/individual-identity-owner-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["initialHits"], serde_json::json!(["f", ""]));
    assert_eq!(oracle["scrolledHits"], serde_json::json!(["f", ""]));
    assert_eq!(oracle["scroll"], serde_json::json!([20, 10]));
    let html = "<style>body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;translate:0px;rotate:0deg;scale:1}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}</style><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div></div>";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        "body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;translate:0px;rotate:0deg;scale:1}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}",
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let owner = id("p");
    let extent = scroll::scroll_metrics(&snapshot, &styles, owner).unwrap();
    assert_eq!([extent.width, extent.height], [110, 260]);
    assert_eq!(oracle["scrollExtent"], serde_json::json!([110, 260]));
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (owner, [0.0, 10.0])]);
    for (index, name) in ["p", "f", "a"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
        let initial = [rect.x, rect.y, rect.width, rect.height];
        let shift = scroll::scroll_translation(&snapshot, &styles, source, &offsets).unwrap();
        let scrolled = [
            rect.x - shift[0],
            rect.y - shift[1],
            rect.width,
            rect.height,
        ];
        for (actual, key) in [(initial, "initial"), (scrolled, "scrolled")] {
            let expected: Vec<f32> = oracle[key][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    for (offsets, y) in [(BTreeMap::new(), 62.0), (offsets, 32.0)] {
        let inside = hit::elements_at_point(&snapshot, &styles, &offsets, [135.0, y]).unwrap();
        let outside = hit::elements_at_point(&snapshot, &styles, &offsets, [145.0, y]).unwrap();
        assert_eq!(inside.first(), Some(&id("f")));
        assert!(!outside.contains(&id("f")));
    }
}

#[test]
fn standalone_individual_identity_stacking_matches_chrome() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-identity-owner-chrome158.json"
    ))
    .unwrap();
    let css = "body{margin:0}#p{display:block;width:100px;height:80px;translate:0px;rotate:0deg;scale:1}#f{position:fixed;left:5px;top:7px;width:20px;height:10px;z-index:10}#overlay{position:absolute;left:5px;top:7px;width:20px;height:10px;z-index:1}";
    let html = "<body><div id=p><div id=f></div></div><div id=overlay></div></body>";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let overlay = source_id(
        testing::DOCUMENT,
        tree.get_element_by_id("overlay").unwrap(),
    );
    assert_eq!(oracle["stacking"], "overlay");
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), [10.0, 10.0])
            .unwrap()
            .first(),
        Some(&overlay)
    );
}

#[test]
fn standalone_individual_identity_rejects_stale_or_missing_source_styles() {
    let html =
        "<body><div id=p><div id=owner><div id=f></div></div></div><div id=other></div></body>";
    let css = "body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:100px}#owner{display:block;width:100px;height:80px;translate:0px;rotate:0deg;scale:1}#f{position:fixed;left:5px;top:7px;width:20px;height:10px}#other{display:block;width:99px;height:80px}";
    let (tree, snapshot, mut styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let owner = id("owner");
    let fixed = id("f");
    let root = source_id(testing::DOCUMENT, tree.query_selector("html").unwrap());
    let check = |styles: &scroll::SourceStyles| {
        assert!(scroll::scroll_translation(&snapshot, styles, fixed, &BTreeMap::new()).is_err());
        assert!(scroll::scroll_metrics(&snapshot, styles, owner).is_err());
        assert!(scroll::viewport_metrics(&snapshot, styles, root, [200.0, 200.0]).is_err());
        assert!(hit::elements_at_point(&snapshot, styles, &BTreeMap::new(), [50.0, 40.0]).is_err());
    };
    let old_style = styles.get(&owner).unwrap().style.clone();
    let replacement = styles.get(&id("other")).unwrap().style.clone();
    styles.get_mut(&owner).unwrap().style = replacement;
    check(&styles);
    styles.get_mut(&owner).unwrap().style = old_style.clone();
    styles
        .get_mut(&owner)
        .unwrap()
        .style
        .set("width", "99px".into());
    check(&styles);
    styles.get_mut(&owner).unwrap().style = old_style;
    let old_parent = styles.get(&owner).unwrap().parent;
    styles.get_mut(&owner).unwrap().parent = None;
    check(&styles);
    styles.get_mut(&owner).unwrap().parent = old_parent;
    let saved = styles.remove(&owner).unwrap();
    check(&styles);
    styles.insert(owner, saved);
    let saved = styles.remove(&id("p")).unwrap();
    check(&styles);
    styles.insert(id("p"), saved);
}

#[test]
fn standalone_individual_identity_under_transformed_ancestor_matches_chrome() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-identity-owner-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/individual-identity-owner-chrome-control.mjs"
            ))
        )
    );
    let html = "<body><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div></div></body>";
    let css = "body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px;width:100px;height:80px;transform:translate(5px,7px)}#p{width:100px;height:80px;overflow:hidden;translate:0px;rotate:0deg;scale:1}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let extent = scroll::scroll_metrics(&snapshot, &styles, id("p")).unwrap();
    assert_eq!([extent.width, extent.height], [110, 260]);
    assert_eq!(
        oracle["nested"]["scrollExtent"],
        serde_json::json!([110, 260])
    );
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("p"), [0.0, 10.0])]);
    for (index, name) in ["w", "p", "f", "a"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
        let shift = scroll::scroll_translation(&snapshot, &styles, source, &offsets).unwrap();
        for (actual, key) in [
            ([rect.x, rect.y, rect.width, rect.height], "initial"),
            (
                [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ],
                "scrolled",
            ),
        ] {
            let expected: Vec<f32> = oracle["nested"][key][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    for (offsets, y) in [(BTreeMap::new(), 69.0), (offsets, 39.0)] {
        assert_eq!(
            hit::elements_at_point(&snapshot, &styles, &offsets, [140.0, y])
                .unwrap()
                .first(),
            Some(&id("f"))
        );
        assert!(
            !hit::elements_at_point(&snapshot, &styles, &offsets, [150.0, y])
                .unwrap()
                .contains(&id("f"))
        );
    }
    assert_eq!(
        oracle["nested"]["initialHits"],
        serde_json::json!(["f", ""])
    );
    assert_eq!(
        oracle["nested"]["scrolledHits"],
        serde_json::json!(["f", ""])
    );
}

#[test]
fn standalone_individual_translate_owner_matches_chrome_geometry_scroll_hit_and_clip() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-translate-owner-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/individual-translate-owner-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["initialHits"], serde_json::json!(["f", ""]));
    assert_eq!(oracle["scrolledHits"], serde_json::json!(["f", ""]));
    assert_eq!(oracle["scroll"], serde_json::json!([20, 10]));
    let html = "<style>body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;translate:10.5px -5.25px;rotate:0deg;scale:1}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}</style><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div></div>";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        "body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;translate:10.5px -5.25px;rotate:0deg;scale:1}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}",
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let owner = id("p");
    let extent = scroll::scroll_metrics(&snapshot, &styles, owner).unwrap();
    assert_eq!([extent.width, extent.height], [110, 260]);
    assert_eq!(oracle["scrollExtent"], serde_json::json!([110, 260]));
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (owner, [0.0, 10.0])]);
    for (index, name) in ["p", "f", "a"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
        let initial = [rect.x, rect.y, rect.width, rect.height];
        let shift = scroll::scroll_translation(&snapshot, &styles, source, &offsets).unwrap();
        let scrolled = [
            rect.x - shift[0],
            rect.y - shift[1],
            rect.width,
            rect.height,
        ];
        for (actual, key) in [(initial, "initial"), (scrolled, "scrolled")] {
            let expected: Vec<f32> = oracle[key][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    for (offsets, y) in [(BTreeMap::new(), 54.0), (offsets, 24.0)] {
        let inside = hit::elements_at_point(&snapshot, &styles, &offsets, [145.0, y]).unwrap();
        let outside = hit::elements_at_point(&snapshot, &styles, &offsets, [155.0, y]).unwrap();
        assert_eq!(inside.first(), Some(&id("f")));
        assert!(!outside.contains(&id("f")));
    }
}

#[test]
fn standalone_individual_translate_stacking_matches_chrome() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-translate-owner-chrome158.json"
    ))
    .unwrap();
    let css = "body{margin:0}#p{display:block;width:100px;height:80px;translate:10.5px -5.25px;rotate:0deg;scale:1}#f{position:fixed;left:5px;top:7px;width:20px;height:10px;z-index:10}#overlay{position:absolute;left:5px;top:7px;width:20px;height:10px;z-index:1}";
    let html = "<body><div id=p><div id=f></div></div><div id=overlay></div></body>";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let overlay = source_id(
        testing::DOCUMENT,
        tree.get_element_by_id("overlay").unwrap(),
    );
    assert_eq!(oracle["stacking"], "overlay");
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), [20.0, 10.0])
            .unwrap()
            .first(),
        Some(&overlay)
    );
}

#[test]
fn standalone_individual_translate_rejects_stale_or_missing_source_styles() {
    let html =
        "<body><div id=p><div id=owner><div id=f></div></div></div><div id=other></div></body>";
    let css = "body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:100px}#owner{display:block;width:100px;height:80px;translate:10.5px -5.25px;rotate:0deg;scale:1}#f{position:fixed;left:5px;top:7px;width:20px;height:10px}#other{display:block;width:99px;height:80px}";
    let (tree, snapshot, mut styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let owner = id("owner");
    let fixed = id("f");
    let root = source_id(testing::DOCUMENT, tree.query_selector("html").unwrap());
    let check = |styles: &scroll::SourceStyles| {
        assert!(scroll::scroll_translation(&snapshot, styles, fixed, &BTreeMap::new()).is_err());
        assert!(scroll::scroll_metrics(&snapshot, styles, owner).is_err());
        assert!(scroll::viewport_metrics(&snapshot, styles, root, [200.0, 200.0]).is_err());
        assert!(hit::elements_at_point(&snapshot, styles, &BTreeMap::new(), [50.0, 40.0]).is_err());
    };
    let old_style = styles.get(&owner).unwrap().style.clone();
    let replacement = styles.get(&id("other")).unwrap().style.clone();
    styles.get_mut(&owner).unwrap().style = replacement;
    check(&styles);
    styles.get_mut(&owner).unwrap().style = old_style.clone();
    styles
        .get_mut(&owner)
        .unwrap()
        .style
        .set("width", "99px".into());
    check(&styles);
    styles.get_mut(&owner).unwrap().style = old_style;
    let old_parent = styles.get(&owner).unwrap().parent;
    styles.get_mut(&owner).unwrap().parent = None;
    check(&styles);
    styles.get_mut(&owner).unwrap().parent = old_parent;
    let saved = styles.remove(&owner).unwrap();
    check(&styles);
    styles.insert(owner, saved);
    let saved = styles.remove(&id("p")).unwrap();
    check(&styles);
    styles.insert(id("p"), saved);
}

#[test]
fn standalone_individual_translate_under_transformed_ancestor_matches_chrome() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-translate-owner-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/individual-translate-owner-chrome-control.mjs"
            ))
        )
    );
    let html = "<body><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div></div></body>";
    let css = "body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px;width:100px;height:80px;transform:translate(5px,7px)}#p{width:100px;height:80px;overflow:hidden;translate:10.5px -5.25px;rotate:0deg;scale:1}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let extent = scroll::scroll_metrics(&snapshot, &styles, id("p")).unwrap();
    assert_eq!([extent.width, extent.height], [110, 260]);
    assert_eq!(
        oracle["nested"]["scrollExtent"],
        serde_json::json!([110, 260])
    );
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("p"), [0.0, 10.0])]);
    for (index, name) in ["w", "p", "f", "a"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
        let shift = scroll::scroll_translation(&snapshot, &styles, source, &offsets).unwrap();
        for (actual, key) in [
            ([rect.x, rect.y, rect.width, rect.height], "initial"),
            (
                [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ],
                "scrolled",
            ),
        ] {
            let expected: Vec<f32> = oracle["nested"][key][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    for (offsets, y) in [(BTreeMap::new(), 61.0), (offsets, 31.0)] {
        assert_eq!(
            hit::elements_at_point(&snapshot, &styles, &offsets, [150.0, y])
                .unwrap()
                .first(),
            Some(&id("f"))
        );
        assert!(
            !hit::elements_at_point(&snapshot, &styles, &offsets, [160.0, y])
                .unwrap()
                .contains(&id("f"))
        );
    }
    assert_eq!(
        oracle["nested"]["initialHits"],
        serde_json::json!(["f", ""])
    );
    assert_eq!(
        oracle["nested"]["scrolledHits"],
        serde_json::json!(["f", ""])
    );
}

#[test]
fn standalone_individual_translate_anchors_absolute_child_without_fixed_sibling() {
    let html = "<body><div id=w><div id=p><div id=fill></div><div id=a></div></div></div></body>";
    let css = "body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;translate:10.5px -5.25px;rotate:0deg;scale:1}#fill{height:200px}#a{position:absolute;left:5px;top:27px;width:20px;height:10px}";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let target = id("a");
    let rect = metrics::element_geometry(&snapshot, target).unwrap().bounds;
    assert_eq!(
        [rect.x, rect.y, rect.width, rect.height],
        [55.5, 51.75, 20.0, 10.0]
    );
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("p"), [0.0, 10.0])]);
    assert_eq!(
        scroll::scroll_translation(&snapshot, &styles, target, &offsets).unwrap(),
        [0.0, 30.0]
    );
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &offsets, [60.0, 25.0])
            .unwrap()
            .first(),
        Some(&target)
    );
}

#[test]
fn individual_translate_under_unproven_ancestor_preserves_legacy_absolute_owner() {
    let html =
        "<body><div id=p><div id=spacer></div><div id=owner><div id=a></div></div></div></body>";
    let css = "body{margin:0}#p{position:fixed;left:40px;top:30px;width:100px;height:100px}#spacer{height:20px}#owner{width:100px;height:80px;overflow:hidden;translate:10.5px -5.25px;rotate:0deg;scale:1}#a{position:absolute;left:5px;top:7px;width:20px;height:10px}";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let rect = metrics::element_geometry(&snapshot, id("a"))
        .unwrap()
        .bounds;
    assert_eq!(
        [rect.x, rect.y, rect.width, rect.height],
        [45.0, 37.0, 20.0, 10.0]
    );
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("owner"), [0.0, 10.0])]);
    assert_eq!(
        scroll::scroll_translation(&snapshot, &styles, id("a"), &offsets).unwrap(),
        [0.0, 0.0]
    );
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &offsets, [50.0, 40.0])
            .unwrap()
            .first(),
        Some(&id("a"))
    );
}

#[test]
fn standalone_individual_percent_owner_matches_chrome_geometry_scroll_hit_and_clip() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-percent-owner-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/individual-percent-owner-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["initialHits"], serde_json::json!(["f", ""]));
    assert_eq!(oracle["scrolledHits"], serde_json::json!(["f", ""]));
    assert_eq!(oracle["scroll"], serde_json::json!([20, 10]));
    let html = "<style>body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;translate:10.5% -5.25%;rotate:0deg;scale:1}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}</style><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div></div>";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        "body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;translate:10.5% -5.25%;rotate:0deg;scale:1}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}",
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let owner = id("p");
    let extent = scroll::scroll_metrics(&snapshot, &styles, owner).unwrap();
    assert_eq!([extent.width, extent.height], [110, 260]);
    assert_eq!(oracle["scrollExtent"], serde_json::json!([110, 260]));
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (owner, [0.0, 10.0])]);
    for (index, name) in ["p", "f", "a"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
        let initial = [rect.x, rect.y, rect.width, rect.height];
        let shift = scroll::scroll_translation(&snapshot, &styles, source, &offsets).unwrap();
        let scrolled = [
            rect.x - shift[0],
            rect.y - shift[1],
            rect.width,
            rect.height,
        ];
        for (actual, key) in [(initial, "initial"), (scrolled, "scrolled")] {
            let expected: Vec<f32> = oracle[key][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    for (offsets, y) in [(BTreeMap::new(), 54.0), (offsets, 24.0)] {
        let inside = hit::elements_at_point(&snapshot, &styles, &offsets, [145.0, y]).unwrap();
        let outside = hit::elements_at_point(&snapshot, &styles, &offsets, [155.0, y]).unwrap();
        assert_eq!(inside.first(), Some(&id("f")));
        assert!(!outside.contains(&id("f")));
    }
}

#[test]
fn standalone_individual_percent_stacking_matches_chrome() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-percent-owner-chrome158.json"
    ))
    .unwrap();
    let css = "body{margin:0}#p{display:block;width:100px;height:80px;translate:10.5% -5.25%;rotate:0deg;scale:1}#f{position:fixed;left:5px;top:7px;width:20px;height:10px;z-index:10}#overlay{position:absolute;left:5px;top:7px;width:20px;height:10px;z-index:1}";
    let html = "<body><div id=p><div id=f></div></div><div id=overlay></div></body>";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let overlay = source_id(
        testing::DOCUMENT,
        tree.get_element_by_id("overlay").unwrap(),
    );
    assert_eq!(oracle["stacking"], "overlay");
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), [20.0, 10.0])
            .unwrap()
            .first(),
        Some(&overlay)
    );
}

#[test]
fn standalone_individual_percent_rejects_stale_or_missing_source_styles() {
    let html =
        "<body><div id=p><div id=owner><div id=f></div></div></div><div id=other></div></body>";
    let css = "body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:100px}#owner{display:block;width:100px;height:80px;translate:10.5% -5.25%;rotate:0deg;scale:1}#f{position:fixed;left:5px;top:7px;width:20px;height:10px}#other{display:block;width:99px;height:80px}";
    let (tree, snapshot, mut styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let owner = id("owner");
    let fixed = id("f");
    let root = source_id(testing::DOCUMENT, tree.query_selector("html").unwrap());
    let check = |styles: &scroll::SourceStyles| {
        assert!(scroll::scroll_translation(&snapshot, styles, fixed, &BTreeMap::new()).is_err());
        assert!(scroll::scroll_metrics(&snapshot, styles, owner).is_err());
        assert!(scroll::viewport_metrics(&snapshot, styles, root, [200.0, 200.0]).is_err());
        assert!(hit::elements_at_point(&snapshot, styles, &BTreeMap::new(), [50.0, 40.0]).is_err());
    };
    let old_style = styles.get(&owner).unwrap().style.clone();
    let replacement = styles.get(&id("other")).unwrap().style.clone();
    styles.get_mut(&owner).unwrap().style = replacement;
    check(&styles);
    styles.get_mut(&owner).unwrap().style = old_style.clone();
    styles
        .get_mut(&owner)
        .unwrap()
        .style
        .set("width", "99px".into());
    check(&styles);
    styles.get_mut(&owner).unwrap().style = old_style;
    let old_parent = styles.get(&owner).unwrap().parent;
    styles.get_mut(&owner).unwrap().parent = None;
    check(&styles);
    styles.get_mut(&owner).unwrap().parent = old_parent;
    let saved = styles.remove(&owner).unwrap();
    check(&styles);
    styles.insert(owner, saved);
    let saved = styles.remove(&id("p")).unwrap();
    check(&styles);
    styles.insert(id("p"), saved);
}

#[test]
fn standalone_individual_percent_under_transformed_ancestor_matches_chrome() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-percent-owner-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/individual-percent-owner-chrome-control.mjs"
            ))
        )
    );
    let html = "<body><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div></div></body>";
    let css = "body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px;width:100px;height:80px;transform:translate(5px,7px)}#p{width:100px;height:80px;overflow:hidden;translate:10.5% -5.25%;rotate:0deg;scale:1}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let extent = scroll::scroll_metrics(&snapshot, &styles, id("p")).unwrap();
    assert_eq!([extent.width, extent.height], [110, 260]);
    assert_eq!(
        oracle["nested"]["scrollExtent"],
        serde_json::json!([110, 260])
    );
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("p"), [0.0, 10.0])]);
    for (index, name) in ["w", "p", "f", "a"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
        let shift = scroll::scroll_translation(&snapshot, &styles, source, &offsets).unwrap();
        for (actual, key) in [
            ([rect.x, rect.y, rect.width, rect.height], "initial"),
            (
                [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ],
                "scrolled",
            ),
        ] {
            let expected: Vec<f32> = oracle["nested"][key][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap() as f32)
                .collect();
            for (got, want) in actual.into_iter().zip(expected) {
                assert!((got - want).abs() < 0.001, "{name} {key}: {got} vs {want}");
            }
        }
    }
    for (offsets, y) in [(BTreeMap::new(), 61.0), (offsets, 31.0)] {
        assert_eq!(
            hit::elements_at_point(&snapshot, &styles, &offsets, [150.0, y])
                .unwrap()
                .first(),
            Some(&id("f"))
        );
        assert!(
            !hit::elements_at_point(&snapshot, &styles, &offsets, [160.0, y])
                .unwrap()
                .contains(&id("f"))
        );
    }
    assert_eq!(
        oracle["nested"]["initialHits"],
        serde_json::json!(["f", ""])
    );
    assert_eq!(
        oracle["nested"]["scrolledHits"],
        serde_json::json!(["f", ""])
    );
}

#[test]
fn standalone_individual_scale_owner_matches_chrome_geometry_scroll_hit_and_clip() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-scale-owner-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/individual-scale-owner-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["initialHits"], serde_json::json!(["f", ""]));
    assert_eq!(oracle["scrolledHits"], serde_json::json!(["f", ""]));
    assert_eq!(oracle["scroll"], serde_json::json!([20, 10]));
    let html = "<style>body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;translate:0px;rotate:0deg;scale:-1.5 0.5}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}</style><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div></div>";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        "body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;translate:0px;rotate:0deg;scale:-1.5 0.5}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}",
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let owner = id("p");
    let extent = scroll::scroll_metrics(&snapshot, &styles, owner).unwrap();
    assert_eq!([extent.width, extent.height], [110, 260]);
    assert_eq!(oracle["scrollExtent"], serde_json::json!([110, 260]));
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (owner, [0.0, 10.0])]);
    for (index, name) in ["p", "f", "a"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
        let initial = [rect.x, rect.y, rect.width, rect.height];
        let shift = scroll::scroll_translation(&snapshot, &styles, source, &offsets).unwrap();
        let scrolled = [
            rect.x - shift[0],
            rect.y - shift[1],
            rect.width,
            rect.height,
        ];
        for (actual, key) in [(initial, "initial"), (scrolled, "scrolled")] {
            let expected: Vec<f32> = oracle[key][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    for (offsets, y) in [(BTreeMap::new(), 65.0), (offsets, 40.0)] {
        let inside = hit::elements_at_point(&snapshot, &styles, &offsets, [20.0, y]).unwrap();
        let outside = hit::elements_at_point(&snapshot, &styles, &offsets, [5.0, y]).unwrap();
        assert_eq!(inside.first(), Some(&id("f")));
        assert!(!outside.contains(&id("f")));
    }
}

#[test]
fn standalone_individual_scale_rejects_stale_or_missing_source_styles() {
    let html =
        "<body><div id=p><div id=owner><div id=f></div></div></div><div id=other></div></body>";
    let css = "body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:100px}#owner{display:block;width:100px;height:80px;translate:0px;rotate:0deg;scale:-1.5 0.5}#f{position:fixed;left:5px;top:7px;width:20px;height:10px}#other{display:block;width:99px;height:80px}";
    let (tree, snapshot, mut styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let owner = id("owner");
    let fixed = id("f");
    let root = source_id(testing::DOCUMENT, tree.query_selector("html").unwrap());
    let check = |styles: &scroll::SourceStyles| {
        assert!(scroll::scroll_translation(&snapshot, styles, fixed, &BTreeMap::new()).is_err());
        assert!(scroll::scroll_metrics(&snapshot, styles, owner).is_err());
        assert!(scroll::viewport_metrics(&snapshot, styles, root, [200.0, 200.0]).is_err());
        assert!(hit::elements_at_point(&snapshot, styles, &BTreeMap::new(), [50.0, 40.0]).is_err());
    };
    let old_style = styles.get(&owner).unwrap().style.clone();
    let replacement = styles.get(&id("other")).unwrap().style.clone();
    styles.get_mut(&owner).unwrap().style = replacement;
    check(&styles);
    styles.get_mut(&owner).unwrap().style = old_style.clone();
    styles
        .get_mut(&owner)
        .unwrap()
        .style
        .set("width", "99px".into());
    check(&styles);
    styles.get_mut(&owner).unwrap().style = old_style;
    let old_parent = styles.get(&owner).unwrap().parent;
    styles.get_mut(&owner).unwrap().parent = None;
    check(&styles);
    styles.get_mut(&owner).unwrap().parent = old_parent;
    let saved = styles.remove(&owner).unwrap();
    check(&styles);
    styles.insert(owner, saved);
    let saved = styles.remove(&id("p")).unwrap();
    check(&styles);
    styles.insert(id("p"), saved);
}

#[test]
fn standalone_individual_scale_under_transformed_ancestor_matches_chrome() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-scale-owner-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/individual-scale-owner-chrome-control.mjs"
            ))
        )
    );
    let html = "<body><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div></div></body>";
    let css = "body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px;width:100px;height:80px;transform:translate(5px,7px)}#p{width:100px;height:80px;overflow:hidden;translate:0px;rotate:0deg;scale:-1.5 0.5}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let extent = scroll::scroll_metrics(&snapshot, &styles, id("p")).unwrap();
    assert_eq!([extent.width, extent.height], [110, 260]);
    assert_eq!(
        oracle["nested"]["scrollExtent"],
        serde_json::json!([110, 260])
    );
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("p"), [0.0, 10.0])]);
    for (index, name) in ["w", "p", "f", "a"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
        let shift = scroll::scroll_translation(&snapshot, &styles, source, &offsets).unwrap();
        for (actual, key) in [
            ([rect.x, rect.y, rect.width, rect.height], "initial"),
            (
                [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ],
                "scrolled",
            ),
        ] {
            let expected: Vec<f32> = oracle["nested"][key][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    for (offsets, y) in [(BTreeMap::new(), 72.0), (offsets, 47.0)] {
        assert_eq!(
            hit::elements_at_point(&snapshot, &styles, &offsets, [25.0, y])
                .unwrap()
                .first(),
            Some(&id("f"))
        );
        assert!(
            !hit::elements_at_point(&snapshot, &styles, &offsets, [10.0, y])
                .unwrap()
                .contains(&id("f"))
        );
    }
    assert_eq!(
        oracle["nested"]["initialHits"],
        serde_json::json!(["f", ""])
    );
    assert_eq!(
        oracle["nested"]["scrolledHits"],
        serde_json::json!(["f", ""])
    );
}

#[test]
fn standalone_individual_scale_stacking_matches_chrome() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-scale-owner-chrome158.json"
    ))
    .unwrap();
    let css = "body{margin:0}#p{display:block;width:100px;height:80px;translate:0px;rotate:0deg;scale:-1.5 0.5}#f{position:fixed;left:5px;top:7px;width:20px;height:10px;z-index:10}#overlay{position:absolute;left:127.5px;top:53.5px;width:30px;height:5px;z-index:1}";
    let html = "<body><div id=p><div id=f></div></div><div id=overlay></div></body>";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let overlay = source_id(
        testing::DOCUMENT,
        tree.get_element_by_id("overlay").unwrap(),
    );
    assert_eq!(oracle["stacking"], "overlay");
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), [135.0, 55.0])
            .unwrap()
            .first(),
        Some(&overlay)
    );
}

#[test]
fn individual_scale_under_unproven_ancestor_preserves_legacy_absolute_owner() {
    let html =
        "<body><div id=p><div id=spacer></div><div id=owner><div id=a></div></div></div></body>";
    let css = "body{margin:0}#p{position:fixed;left:40px;top:30px;width:100px;height:100px}#spacer{height:20px}#owner{width:100px;height:80px;overflow:hidden;scale:-1.5 0.5}#a{position:absolute;left:5px;top:7px;width:20px;height:10px}";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let rect = metrics::element_geometry(&snapshot, id("a"))
        .unwrap()
        .bounds;
    assert_eq!(
        [rect.x, rect.y, rect.width, rect.height],
        [45.0, 37.0, 20.0, 10.0]
    );
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("owner"), [0.0, 10.0])]);
    assert_eq!(
        scroll::scroll_translation(&snapshot, &styles, id("a"), &offsets).unwrap(),
        [0.0, 0.0]
    );
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &offsets, [50.0, 40.0])
            .unwrap()
            .first(),
        Some(&id("a"))
    );
}

#[test]
fn standalone_individual_rotate_owner_matches_chrome_geometry_scroll_hit_and_clip() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-rotate-owner-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/individual-rotate-owner-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["initialHits"], serde_json::json!(["f", ""]));
    assert_eq!(oracle["scrolledHits"], serde_json::json!(["f", ""]));
    assert_eq!(oracle["scroll"], serde_json::json!([20, 10]));
    let html = "<style>body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;translate:0px;rotate:90deg;scale:1}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}</style><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div></div>";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        "body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;translate:0px;rotate:90deg;scale:1}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}",
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let owner = id("p");
    let extent = scroll::scroll_metrics(&snapshot, &styles, owner).unwrap();
    assert_eq!([extent.width, extent.height], [110, 260]);
    assert_eq!(oracle["scrollExtent"], serde_json::json!([110, 260]));
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (owner, [0.0, 10.0])]);
    for (index, name) in ["p", "f", "a"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
        let initial = [rect.x, rect.y, rect.width, rect.height];
        let shift = scroll::scroll_translation(&snapshot, &styles, source, &offsets).unwrap();
        let scrolled = [
            rect.x - shift[0],
            rect.y - shift[1],
            rect.width,
            rect.height,
        ];
        for (actual, key) in [(initial, "initial"), (scrolled, "scrolled")] {
            let expected: Vec<f32> = oracle[key][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    for (offsets, x, y) in [(BTreeMap::new(), 98.0, 115.0), (offsets, 108.0, 95.0)] {
        let inside = hit::elements_at_point(&snapshot, &styles, &offsets, [x, y]).unwrap();
        let outside = hit::elements_at_point(&snapshot, &styles, &offsets, [x, y + 10.0]).unwrap();
        assert_eq!(inside.first(), Some(&id("f")));
        assert!(!outside.contains(&id("f")));
    }
}

#[test]
fn standalone_individual_rotate_rejects_stale_or_missing_source_styles() {
    let html =
        "<body><div id=p><div id=owner><div id=f></div></div></div><div id=other></div></body>";
    let css = "body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:100px}#owner{display:block;width:100px;height:80px;translate:0px;rotate:90deg;scale:1}#f{position:fixed;left:5px;top:7px;width:20px;height:10px}#other{display:block;width:99px;height:80px}";
    let (tree, snapshot, mut styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let owner = id("owner");
    let fixed = id("f");
    let root = source_id(testing::DOCUMENT, tree.query_selector("html").unwrap());
    let check = |styles: &scroll::SourceStyles| {
        assert!(scroll::scroll_translation(&snapshot, styles, fixed, &BTreeMap::new()).is_err());
        assert!(scroll::scroll_metrics(&snapshot, styles, owner).is_err());
        assert!(scroll::viewport_metrics(&snapshot, styles, root, [200.0, 200.0]).is_err());
        assert!(hit::elements_at_point(&snapshot, styles, &BTreeMap::new(), [50.0, 40.0]).is_err());
    };
    let old_style = styles.get(&owner).unwrap().style.clone();
    let replacement = styles.get(&id("other")).unwrap().style.clone();
    styles.get_mut(&owner).unwrap().style = replacement;
    check(&styles);
    styles.get_mut(&owner).unwrap().style = old_style.clone();
    styles
        .get_mut(&owner)
        .unwrap()
        .style
        .set("width", "99px".into());
    check(&styles);
    styles.get_mut(&owner).unwrap().style = old_style;
    let old_parent = styles.get(&owner).unwrap().parent;
    styles.get_mut(&owner).unwrap().parent = None;
    check(&styles);
    styles.get_mut(&owner).unwrap().parent = old_parent;
    let saved = styles.remove(&owner).unwrap();
    check(&styles);
    styles.insert(owner, saved);
    let saved = styles.remove(&id("p")).unwrap();
    check(&styles);
    styles.insert(id("p"), saved);
}

#[test]
fn standalone_individual_rotate_under_transformed_ancestor_matches_chrome() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-rotate-owner-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/individual-rotate-owner-chrome-control.mjs"
            ))
        )
    );
    let html = "<body><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div></div></body>";
    let css = "body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px;width:100px;height:80px;transform:translate(5px,7px)}#p{width:100px;height:80px;overflow:hidden;translate:0px;rotate:90deg;scale:1}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let extent = scroll::scroll_metrics(&snapshot, &styles, id("p")).unwrap();
    assert_eq!([extent.width, extent.height], [110, 260]);
    assert_eq!(
        oracle["nested"]["scrollExtent"],
        serde_json::json!([110, 260])
    );
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("p"), [0.0, 10.0])]);
    for (index, name) in ["w", "p", "f", "a"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
        let shift = scroll::scroll_translation(&snapshot, &styles, source, &offsets).unwrap();
        for (actual, key) in [
            ([rect.x, rect.y, rect.width, rect.height], "initial"),
            (
                [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ],
                "scrolled",
            ),
        ] {
            let expected: Vec<f32> = oracle["nested"][key][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    for (offsets, x, y) in [(BTreeMap::new(), 103.0, 122.0), (offsets, 113.0, 102.0)] {
        assert_eq!(
            hit::elements_at_point(&snapshot, &styles, &offsets, [x, y])
                .unwrap()
                .first(),
            Some(&id("f"))
        );
        assert!(
            !hit::elements_at_point(&snapshot, &styles, &offsets, [x, y + 10.0])
                .unwrap()
                .contains(&id("f"))
        );
    }
    assert_eq!(
        oracle["nested"]["initialHits"],
        serde_json::json!(["f", ""])
    );
    assert_eq!(
        oracle["nested"]["scrolledHits"],
        serde_json::json!(["f", ""])
    );
}

#[test]
fn standalone_individual_rotate_stacking_matches_chrome() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-rotate-owner-chrome158.json"
    ))
    .unwrap();
    let css = "body{margin:0}#p{display:block;width:100px;height:80px;translate:0px;rotate:90deg;scale:1}#f{position:fixed;left:5px;top:7px;width:20px;height:10px;z-index:10}#overlay{position:absolute;left:93px;top:25px;width:10px;height:20px;z-index:1}";
    let html = "<body><div id=p><div id=f></div></div><div id=overlay></div></body>";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let overlay = source_id(
        testing::DOCUMENT,
        tree.get_element_by_id("overlay").unwrap(),
    );
    assert_eq!(oracle["stacking"], "overlay");
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), [98.0, 30.0])
            .unwrap()
            .first(),
        Some(&overlay)
    );
}

#[test]
fn individual_rotate_large_reference_hit_and_scroll_match_chrome() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-rotate-owner-chrome158.json"
    ))
    .unwrap();
    for case in oracle["largeHitCases"].as_array().unwrap() {
        let angle = case["angle"].as_f64().unwrap();
        if angle % 90.0 != 0.0 {
            continue;
        }
        let offset = case["offset"].as_array().unwrap();
        let x = offset[0].as_f64().unwrap();
        let y = offset[1].as_f64().unwrap();
        let css = format!(
            "body{{margin:0;height:2000000px}}#w{{position:absolute;left:{x}px;top:{y}px}}#p{{display:block;width:4096px;height:4096px;overflow:hidden;rotate:{angle}deg}}#f{{position:fixed;left:5px;top:7px;width:20px;height:10px}}"
        );
        let html = "<body><div id=w><div id=p><div id=f></div></div></div></body>";
        let (tree, snapshot, styles) = testing::layout_with_fonts(
            html,
            &css,
            (200.0, 200.0),
            Some(1.0),
            |_| {},
            &crate::test_support::fixture_fonts(),
        );
        let child = source_id(testing::DOCUMENT, tree.get_element_by_id("f").unwrap());
        let rect = metrics::element_geometry(&snapshot, child).unwrap().bounds;
        for (key, offsets) in [
            ("initial", BTreeMap::new()),
            (
                "scrolled",
                BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
            ),
        ] {
            let shift = scroll::scroll_translation(&snapshot, &styles, child, &offsets).unwrap();
            let actual = [
                rect.x - shift[0],
                rect.y - shift[1],
                rect.width,
                rect.height,
            ];
            for (got, want) in actual
                .into_iter()
                .zip(case[key]["rect"].as_array().unwrap())
            {
                assert!(
                    (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                    "{angle} {key}: {got} vs {want}"
                );
            }
            for (point, want) in case[key]["points"]
                .as_array()
                .unwrap()
                .iter()
                .zip(case[key]["hits"].as_array().unwrap())
            {
                let point = [point[0].as_f64().unwrap(), point[1].as_f64().unwrap()];
                let hits = hit::elements_at_point(&snapshot, &styles, &offsets, point).unwrap();
                assert_eq!(
                    hits.first() == Some(&child),
                    want == "f",
                    "{angle} {key} {point:?}"
                );
            }
        }
    }
}

#[test]
fn individual_rotate_cancelling_ancestor_transforms_match_chrome() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-rotate-owner-chrome158.json"
    ))
    .unwrap();
    for case in oracle["cancelledHitCases"].as_array().unwrap() {
        let angle = case["angle"].as_f64().unwrap();
        if angle % 90.0 != 0.0 {
            continue;
        }
        let offset = case["offset"].as_array().unwrap();
        let x = offset[0].as_f64().unwrap();
        let y = offset[1].as_f64().unwrap();
        let css = format!(
            "body{{margin:0;height:2000000px}}#outer{{position:absolute;left:{x}px;top:{y}px}}#w{{width:4096px;height:4096px;transform:translate(1000000px,1000000px)}}#x{{width:4096px;height:4096px;transform:translate(-1000000px,-1000000px)}}#p{{display:block;width:4096px;height:4096px;overflow:hidden;rotate:{angle}deg}}#f{{position:fixed;left:5px;top:7px;width:20px;height:10px}}"
        );
        let html = "<body><div id=outer><div id=w><div id=x><div id=p><div id=f></div></div></div></div></div></body>";
        let (tree, snapshot, styles) = testing::layout_with_fonts(
            html,
            &css,
            (200.0, 200.0),
            Some(1.0),
            |_| {},
            &crate::test_support::fixture_fonts(),
        );
        let child = source_id(testing::DOCUMENT, tree.get_element_by_id("f").unwrap());
        let rect = metrics::element_geometry(&snapshot, child).unwrap().bounds;
        for (key, offsets) in [
            ("initial", BTreeMap::new()),
            (
                "scrolled",
                BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
            ),
        ] {
            let shift = scroll::scroll_translation(&snapshot, &styles, child, &offsets).unwrap();
            let actual = [
                rect.x - shift[0],
                rect.y - shift[1],
                rect.width,
                rect.height,
            ];
            for (got, want) in actual
                .into_iter()
                .zip(case[key]["rect"].as_array().unwrap())
            {
                assert!(
                    (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                    "{angle} {key}: {got} vs {want}"
                );
            }
            for (point, want) in case[key]["points"]
                .as_array()
                .unwrap()
                .iter()
                .zip(case[key]["hits"].as_array().unwrap())
            {
                let point = [point[0].as_f64().unwrap(), point[1].as_f64().unwrap()];
                let hits = hit::elements_at_point(&snapshot, &styles, &offsets, point).unwrap();
                assert_eq!(
                    hits.first() == Some(&child),
                    want == "f",
                    "{angle} {key} {point:?}"
                );
            }
        }
    }
}

#[test]
fn individual_rotate_far_reference_hit_and_scroll_match_chrome() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/individual-rotate-owner-chrome158.json"
    ))
    .unwrap();
    for case in oracle["farHitCases"].as_array().unwrap() {
        let angle = case["angle"].as_f64().unwrap();
        let css = format!(
            "body{{margin:0;width:2000000px;height:2000000px}}#w{{position:absolute;left:1000000px;top:1000000px}}#p{{display:block;width:4096px;height:4096px;overflow:hidden;rotate:{angle}deg}}#f{{position:fixed;left:5px;top:7px;width:20px;height:10px}}"
        );
        let html = "<body><div id=w><div id=p><div id=f></div></div></div></body>";
        let (tree, snapshot, styles) = testing::layout_with_fonts(
            html,
            &css,
            (200.0, 200.0),
            Some(1.0),
            |_| {},
            &crate::test_support::fixture_fonts(),
        );
        let child = source_id(testing::DOCUMENT, tree.get_element_by_id("f").unwrap());
        let rect = metrics::element_geometry(&snapshot, child).unwrap().bounds;
        let off = case["offset"].as_array().unwrap();
        let offsets = BTreeMap::from([(
            scroll::VIEWPORT,
            [off[0].as_f64().unwrap(), off[1].as_f64().unwrap()],
        )]);
        let shift = scroll::scroll_translation(&snapshot, &styles, child, &offsets).unwrap();
        for (got, want) in [
            rect.x - shift[0],
            rect.y - shift[1],
            rect.width,
            rect.height,
        ]
        .into_iter()
        .zip(case["scrolled"]["rect"].as_array().unwrap())
        {
            assert!(
                (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                "{angle}: {got} vs {want}"
            );
        }
        for (point, want) in case["scrolled"]["points"]
            .as_array()
            .unwrap()
            .iter()
            .zip(case["scrolled"]["hits"].as_array().unwrap())
        {
            let point = [point[0].as_f64().unwrap(), point[1].as_f64().unwrap()];
            let hits = hit::elements_at_point(&snapshot, &styles, &offsets, point).unwrap();
            assert_eq!(
                hits.first() == Some(&child),
                want == "f",
                "{angle} {point:?}"
            );
        }
    }
}

#[test]
fn relative_will_change_owner_matches_chrome_geometry_scroll_hit_and_clip() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/relative-fixed-owner-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/relative-fixed-owner-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["initialHits"], serde_json::json!(["f", ""]));
    assert_eq!(oracle["scrolledHits"], serde_json::json!(["f", ""]));
    assert_eq!(oracle["scroll"], serde_json::json!([20, 10]));
    let html = "<style>body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;will-change:transform;position:relative;left:10px;right:99px;top:15px;bottom:99px}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}#after{width:20px;height:10px}</style><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div><div id=after></div></div>";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        "body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;will-change:transform;position:relative;left:10px;right:99px;top:15px;bottom:99px}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}#after{width:20px;height:10px}",
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let after = metrics::element_geometry(&snapshot, id("after"))
        .unwrap()
        .bounds;
    assert_eq!(
        [after.x, after.y, after.width, after.height],
        [40.0, 110.0, 20.0, 10.0]
    );
    assert_eq!(oracle["flow"], serde_json::json!([40, 110, 20, 10]));
    let owner = id("p");
    let extent = scroll::scroll_metrics(&snapshot, &styles, owner).unwrap();
    assert_eq!([extent.width, extent.height], [110, 260]);
    assert_eq!(oracle["scrollExtent"], serde_json::json!([110, 260]));
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (owner, [0.0, 10.0])]);
    for (index, name) in ["p", "f", "a"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
        let initial = [rect.x, rect.y, rect.width, rect.height];
        let shift = scroll::scroll_translation(&snapshot, &styles, source, &offsets).unwrap();
        let scrolled = [
            rect.x - shift[0],
            rect.y - shift[1],
            rect.width,
            rect.height,
        ];
        for (actual, key) in [(initial, "initial"), (scrolled, "scrolled")] {
            let expected: Vec<f32> = oracle[key][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    for (offsets, y) in [(BTreeMap::new(), 77.0), (offsets, 47.0)] {
        let inside = hit::elements_at_point(&snapshot, &styles, &offsets, [145.0, y]).unwrap();
        let outside = hit::elements_at_point(&snapshot, &styles, &offsets, [155.0, y]).unwrap();
        assert_eq!(inside.first(), Some(&id("f")));
        assert!(!outside.contains(&id("f")));
    }
}

#[test]
fn relative_will_change_rejects_stale_or_missing_source_styles() {
    let html =
        "<body><div id=p><div id=owner><div id=f></div></div></div><div id=other></div></body>";
    let css = "body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:100px}#owner{display:block;width:100px;height:80px;will-change:transform;position:relative;left:10px;right:99px;top:15px;bottom:99px}#f{position:fixed;left:5px;top:7px;width:20px;height:10px}#other{display:block;width:99px;height:80px}";
    let (tree, snapshot, mut styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let owner = id("owner");
    let fixed = id("f");
    let root = source_id(testing::DOCUMENT, tree.query_selector("html").unwrap());
    let check = |styles: &scroll::SourceStyles| {
        assert!(scroll::scroll_translation(&snapshot, styles, fixed, &BTreeMap::new()).is_err());
        assert!(scroll::scroll_metrics(&snapshot, styles, owner).is_err());
        assert!(scroll::viewport_metrics(&snapshot, styles, root, [200.0, 200.0]).is_err());
        assert!(hit::elements_at_point(&snapshot, styles, &BTreeMap::new(), [50.0, 40.0]).is_err());
    };
    let old_style = styles.get(&owner).unwrap().style.clone();
    let replacement = styles.get(&id("other")).unwrap().style.clone();
    styles.get_mut(&owner).unwrap().style = replacement;
    check(&styles);
    styles.get_mut(&owner).unwrap().style = old_style.clone();
    styles
        .get_mut(&owner)
        .unwrap()
        .style
        .set("width", "99px".into());
    check(&styles);
    styles.get_mut(&owner).unwrap().style = old_style;
    let old_parent = styles.get(&owner).unwrap().parent;
    styles.get_mut(&owner).unwrap().parent = None;
    check(&styles);
    styles.get_mut(&owner).unwrap().parent = old_parent;
    let saved = styles.remove(&owner).unwrap();
    check(&styles);
    styles.insert(owner, saved);
    let saved = styles.remove(&id("p")).unwrap();
    check(&styles);
    styles.insert(id("p"), saved);
}

#[test]
fn relative_will_change_under_transformed_ancestor_matches_chrome() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/relative-fixed-owner-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/relative-fixed-owner-chrome-control.mjs"
            ))
        )
    );
    let html = "<body><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div></div></body>";
    let css = "body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px;width:100px;height:80px;transform:translate(5px,7px)}#p{width:100px;height:80px;overflow:hidden;will-change:transform;position:relative;left:10px;right:99px;top:15px;bottom:99px}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}";
    let (tree, snapshot, styles) = testing::layout_with_fonts(
        html,
        css,
        (200.0, 200.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    );
    let id = |name| source_id(testing::DOCUMENT, tree.get_element_by_id(name).unwrap());
    let extent = scroll::scroll_metrics(&snapshot, &styles, id("p")).unwrap();
    assert_eq!([extent.width, extent.height], [110, 260]);
    assert_eq!(
        oracle["nested"]["scrollExtent"],
        serde_json::json!([110, 260])
    );
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("p"), [0.0, 10.0])]);
    for (index, name) in ["w", "p", "f", "a"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
        let shift = scroll::scroll_translation(&snapshot, &styles, source, &offsets).unwrap();
        for (actual, key) in [
            ([rect.x, rect.y, rect.width, rect.height], "initial"),
            (
                [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ],
                "scrolled",
            ),
        ] {
            let expected: Vec<f32> = oracle["nested"][key][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    for (offsets, y) in [(BTreeMap::new(), 84.0), (offsets, 54.0)] {
        assert_eq!(
            hit::elements_at_point(&snapshot, &styles, &offsets, [150.0, y])
                .unwrap()
                .first(),
            Some(&id("f"))
        );
        assert!(
            !hit::elements_at_point(&snapshot, &styles, &offsets, [160.0, y])
                .unwrap()
                .contains(&id("f"))
        );
    }
    assert_eq!(
        oracle["nested"]["initialHits"],
        serde_json::json!(["f", ""])
    );
    assert_eq!(
        oracle["nested"]["scrolledHits"],
        serde_json::json!(["f", ""])
    );
}
