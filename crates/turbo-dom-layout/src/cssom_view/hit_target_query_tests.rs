use super::{hit, metrics, scroll::SourceStyles};
use crate::layout_snapshot::{GeometryKind, LayoutSnapshot, SourceId};
use crate::live::testing;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const PROBE: &str = include_str!("../../../../scripts/hit-target-query-chrome-control.mjs");
const CONTROL: &str = include_str!("../../tests/fixtures/hit-target-query-chrome158.json");
const EXTENDED_PROBE: &str =
    include_str!("../../../../scripts/hit-target-query-extended-chrome-control.mjs");
const EXTENDED_CONTROL: &str =
    include_str!("../../tests/fixtures/hit-target-query-extended-chrome158-r2.json");

fn control(source: &str, probe: &str, count: usize) -> Value {
    let data: Value = serde_json::from_str(source).unwrap();
    assert_eq!(data["browser"], "158.0.8127.88");
    assert_eq!(
        data["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(data["cases"].as_array().unwrap().len(), count);
    assert!(data["deniedRequests"].as_array().unwrap().is_empty());
    data
}

fn capture(html: &str) -> (turbo_dom::Tree, LayoutSnapshot, SourceStyles) {
    let css = html
        .split_once("<style>")
        .unwrap()
        .1
        .split_once("</style>")
        .unwrap()
        .0;
    testing::layout_with_fonts(
        html,
        css,
        (400.0, 300.0),
        Some(1.0),
        |_| {},
        &crate::test_support::fixture_fonts(),
    )
}

fn xy(sample: &Value) -> [f64; 2] {
    [
        sample["point"][0].as_f64().unwrap(),
        sample["point"][1].as_f64().unwrap(),
    ]
}

fn expected(sample: &Value) -> bool {
    sample["ids"]
        .as_array()
        .unwrap()
        .iter()
        .any(|id| id == "target")
}

#[test]
fn target_query_case26_matches_chrome_without_changing_point_contains() {
    let data = control(CONTROL, PROBE, 48);
    let case = data["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == "nested-case26-2d")
        .unwrap();
    let (tree, snapshot, styles) = capture(case["html"].as_str().unwrap());
    let id = testing::id(&tree, "#target");
    let rect = metrics::element_geometry(&snapshot, id).unwrap().bounds;
    assert_eq!(
        [rect.x, rect.y, rect.width, rect.height],
        [71.0, 90.0, 48.0, 92.0]
    );
    let border = snapshot
        .fragments()
        .iter()
        .find(|fragment| fragment.source_id == Some(id) && fragment.kind == GeometryKind::BorderBox)
        .unwrap();
    assert!(!hit::contains(
        border.rect,
        snapshot.native_hit_transform(border.index).unwrap(),
        [0.0; 2],
        [70.5, 90.5]
    ));
    for sample in case["points"].as_array().unwrap() {
        let hits =
            hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), xy(sample)).unwrap();
        assert_eq!(hits.contains(&id), expected(sample), "{sample}");
    }
}

fn raw_case(case: &Value, rows: &mut Vec<Value>) {
    let (tree, snapshot, styles) = capture(case["html"].as_str().unwrap());
    let target = testing::id(&tree, "#target");
    for sample in case["points"].as_array().unwrap() {
        let result = hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), xy(sample));
        let actual = result.as_ref().map(|hits| hits.contains(&target));
        rows.push(json!({"case":case["name"],"dpr":case["dpr"],"point":xy(sample),"chrome":expected(sample),"actual":actual,"native":format!("{result:?}")}));
    }
}

fn target_only(row: &Value) -> bool {
    let name = row["case"].as_str().unwrap();
    !name.starts_with("clip-") && !name.starts_with("common-") && !name.starts_with("viewport")
}

#[test]
fn target_query_controls_match_and_clip_viewport_profiles_retain_raw_status() {
    let mut rows = Vec::new();
    for data in [
        control(CONTROL, PROBE, 48),
        control(EXTENDED_CONTROL, EXTENDED_PROBE, 90),
    ] {
        for case in data["cases"].as_array().unwrap() {
            raw_case(case, &mut rows);
        }
    }
    assert_eq!(rows.len(), 11684);
    println!("TARGET_QUERY_RAW={}", serde_json::to_string(&rows).unwrap());
    // Clip and viewport rows are diagnostics, not silently counted as Chrome passes.
    for row in rows.iter().filter(|row| target_only(row)) {
        assert_eq!(row["actual"]["Ok"], row["chrome"], "{row}");
    }
}

fn native_border(
    snapshot: &LayoutSnapshot,
    id: SourceId,
) -> &crate::layout_snapshot::SnapshotFragment {
    snapshot
        .fragments()
        .iter()
        .find(|fragment| fragment.source_id == Some(id) && fragment.kind == GeometryKind::BorderBox)
        .unwrap()
}

#[test]
fn near_singular_hit_keeps_native_double_matrix_and_saturates_local_bounds() {
    let html = "<!doctype html><style>body{margin:0}#target{position:absolute;left:150px;top:100px;width:1px;height:30px;transform:matrix(1,1,1,1.000000000001,0,0);transform-origin:0 0}</style><div id=target></div>";
    let (tree, snapshot, styles) = capture(html);
    let id = testing::id(&tree, "#target");
    let border = native_border(&snapshot, id);
    let matrix = snapshot.native_hit_transform(border.index).unwrap();
    assert!(matrix[3] > 1.0);
    assert!(((matrix[0] * matrix[3] - matrix[1] * matrix[2]) as f32).is_normal());
    assert_eq!(border.world_transform[3], 1.0);
    assert_eq!(
        border.world_transform[0] * border.world_transform[3]
            - border.world_transform[1] * border.world_transform[2],
        0.0
    );
    println!(
        "TARGET_MATRIX_NATIVE={matrix:?} LEGACY={:?}",
        border.world_transform
    );
    assert!(
        !hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), [165.0, 115.0])
            .unwrap()
            .contains(&id)
    );
}

#[test]
fn target_query_rejects_empty_and_float_non_normal_public_frames() {
    for (width, height, transform) in [
        (0, 30, "none"),
        (20, 0, "none"),
        (20, 30, "scale(0)"),
        (20, 30, "scale(1e-20)"),
    ] {
        let html = format!("<!doctype html><style>body{{margin:0}}#target{{position:absolute;left:150px;top:100px;width:{width}px;height:{height}px;transform:{transform};transform-origin:0 0}}</style><div id=target></div>");
        let (tree, snapshot, styles) = capture(&html);
        let id = testing::id(&tree, "#target");
        assert!(
            !hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), [150.0, 100.0])
                .unwrap()
                .contains(&id),
            "{transform}/{width}/{height}"
        );
    }
}

#[test]
fn target_query_extreme_public_affine_maps_clamp_float_coordinates() {
    for (transform, point, expected) in [
        ("scale(1e20)", [0.0, 0.0], false),
        ("scale(1e200)", [0.0, 0.0], false),
        ("scale(1e-35,1)", [0.0, 0.0], true),
        ("scale(-1e-35,1)", [0.0, 0.0], false),
        (
            "matrix(1e-308,1e-308,1e308,1.0000000000000002e308,0,0)",
            [1.0, 1.0],
            false,
        ),
    ] {
        let html = format!("<!doctype html><style>body{{margin:0}}#target{{position:absolute;left:0;top:0;width:1px;height:1px;transform:{transform};transform-origin:0 0}}</style><div id=target></div>");
        let css = html
            .split_once("<style>")
            .unwrap()
            .1
            .split_once("</style>")
            .unwrap()
            .0;
        // The generic public snapshot admits extreme affine math. The live text
        // path rejects unrepresentable paint geometry before hit testing it.
        let (tree, snapshot, styles) = testing::layout_with_fonts(
            &html,
            css,
            (400.0, 300.0),
            None,
            |_| {},
            &crate::test_support::fixture_fonts(),
        );
        let id = testing::id(&tree, "#target");
        let border = native_border(&snapshot, id);
        let matrix = snapshot.native_hit_transform(border.index).unwrap();
        println!("TARGET_EXTREME={transform} MATRIX={matrix:?}");
        assert_eq!(
            hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), point)
                .unwrap()
                .contains(&id),
            expected,
            "{transform}"
        );
    }
}

#[test]
fn unrepresentable_live_affine_frame_is_rejected_before_target_hit() {
    use crate::live::{LiveOptions, LiveStyle, LiveTree, OriginRules};
    let html = "<!doctype html><body style='margin:0'><div id=target style='position:absolute;width:20px;height:30px;transform:scale(1e200);transform-origin:0 0'></div>";
    let tree = turbo_dom::Tree::parse(html);
    let children = testing::light_children(&tree);
    let captured = testing::capture_light(&tree, &children);
    let matched = testing::prematch(&tree, "", 400.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |node| children.get(&node).map_or(&[][..], Vec::as_slice);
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
    let images = crate::ImageCtx {
        resolver: &crate::NoImages,
        body_height: None,
    };
    let inputs = crate::layout_snapshot::SnapshotInputs {
        width: 400.0,
        height: 300.0,
        fonts: &fonts,
        images: &images,
    };
    let result = crate::live::snapshot(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        |_| Ok(()),
        &inputs,
        &mut crate::Diagnostics::default(),
    );
    assert!(matches!(
        result,
        Err(crate::live::LiveError::Snapshot(
            crate::layout_snapshot::SvgSnapshotError::Text(
                crate::layout_snapshot::TextSnapshotError::NonFiniteGeometry
            )
        ))
    ));
}
