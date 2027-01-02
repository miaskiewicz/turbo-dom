//! Real document captures for affine-3D flat boundaries and source freshness.
use super::{hit, metrics, scroll};
use crate::layout_snapshot::{LayoutSnapshot, SnapshotInputs, SourceId};
use crate::live::{self, testing, LiveError, LiveOptions, LiveStyle, LiveTree, OriginRules};
use crate::{Diagnostics, ImageCtx, NoImages};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use turbo_dom::{Handle, Tree};

fn rebase(id: SourceId, document: u32) -> SourceId {
    SourceId((u64::from(document) << 32) | (id.0 & 0xffff_ffff))
}

fn capture(
    html: &str,
    document: u32,
) -> Result<(Tree, LayoutSnapshot, scroll::SourceStyles), LiveError> {
    capture_inspected(html, document, |_| {})
}

fn capture_inspected(
    html: &str,
    document: u32,
    inspect: impl FnOnce(&[crate::StyledNode]),
) -> Result<(Tree, LayoutSnapshot, scroll::SourceStyles), LiveError> {
    let tree = Tree::parse(html);
    let children = testing::light_children(&tree);
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let source = LiveTree {
        tree: &tree,
        document,
        children: &provider,
    };
    let captured = live::capture(&source)?;
    let css = tree
        .get_elements_by_tag_name("style")
        .into_iter()
        .map(|handle| tree.text_content(handle))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!css.is_empty(), "the document supplies real author styles");
    let mut matched = testing::prematch(&tree, &css, 320.0);
    for (_, rules) in &mut matched {
        for rule in rules {
            for target in &mut rule.targets {
                target.source = rebase(target.source, document);
            }
        }
    }
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let style = LiveStyle {
        tree: source,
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
    let inputs = SnapshotInputs {
        width: 320.0,
        height: 240.0,
        fonts: &fonts,
        images: &images,
    };
    let (snapshot, styles) = live::snapshot(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        |styled| {
            inspect(styled);
            Ok(testing::collect(styled)
                .into_iter()
                .map(|(id, mut entry)| {
                    entry.parent = entry.parent.map(|parent| rebase(parent, document));
                    (rebase(id, document), entry)
                })
                .collect())
        },
        &inputs,
        &mut Diagnostics::default(),
    )?;
    Ok((tree, snapshot, styles))
}

fn controls() -> Value {
    let data: Value = serde_json::from_slice(include_bytes!(
        "../../tests/fixtures/flat3d-origin-chrome158-r3.json"
    ))
    .unwrap();
    assert_eq!(data["browser"], "158.0.8127.88");
    assert_eq!(
        data["chromeExecutableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        data["collectorSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/flat3d-origin-v3-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(data["cases"].as_array().unwrap().len(), 140);
    data
}

fn target(tree: &Tree, document: u32) -> SourceId {
    live::source_id(document, tree.get_element_by_id("target").unwrap())
}

fn center(snapshot: &LayoutSnapshot, id: SourceId) -> [f64; 2] {
    let rect = metrics::element_geometry(snapshot, id).unwrap().bounds;
    [
        f64::from(rect.x) + f64::from(rect.width) / 2.0,
        f64::from(rect.y) + f64::from(rect.height) / 2.0,
    ]
}

#[test]
fn affine_flat_3d_geometry_origins_boundaries_and_containing_blocks_match_chrome158() {
    let data = controls();
    let mut seen = BTreeSet::new();
    let mut supported = 0;
    let mut unsupported = 0;
    for (index, case) in data["cases"].as_array().unwrap().iter().enumerate() {
        let preserve = case["preserve"].as_bool().unwrap();
        assert!(seen.insert((
            case["outer"].as_str().unwrap(),
            case["origin"].as_str().unwrap(),
            preserve,
            case["ownList"].as_bool().unwrap()
        )));
        assert_eq!(case["rects"].as_array().unwrap().len(), 2);
        let result = capture(case["html"].as_str().unwrap(), 1);
        if preserve {
            assert!(result
                .err()
                .unwrap()
                .to_string()
                .contains("unsupported containing block"));
            unsupported += 1;
            continue;
        }
        let (tree, snapshot, styles) = result.unwrap();
        supported += 1;
        for (name, expected) in ["owner", "target"]
            .into_iter()
            .zip(case["rects"].as_array().unwrap())
        {
            assert_eq!(expected.as_array().unwrap().len(), 4);
            let id = live::source_id(1, tree.get_element_by_id(name).unwrap());
            let actual = metrics::element_geometry(&snapshot, id).unwrap().bounds;
            for (actual, expected) in [actual.x, actual.y, actual.width, actual.height]
                .into_iter()
                .zip(expected.as_array().unwrap())
            {
                assert!(
                    (f64::from(actual) - expected.as_f64().unwrap()).abs() < 0.001,
                    "case{index} {name}: {actual} vs {expected}"
                );
            }
        }
        assert_eq!(case["hitAtRectCenter"], "target");
        let id = target(&tree, 1);
        assert_eq!(
            hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), center(&snapshot, id))
                .unwrap()
                .first(),
            Some(&id),
            "case{index}"
        );
    }
    assert_eq!((seen.len(), supported, unsupported), (140, 70, 70));
}

fn retained_styles(styles: &scroll::SourceStyles) -> scroll::SourceStyles {
    styles
        .iter()
        .map(|(id, entry)| {
            (
                *id,
                scroll::SourceStyle {
                    style: entry.style.clone(),
                    parent: entry.parent,
                    tag: entry.tag.clone(),
                    zoom: entry.zoom,
                },
            )
        })
        .collect()
}

#[test]
fn affine_flat_3d_hit_rejects_changed_styles_sources_and_parents() {
    let data = controls();
    let html = data["cases"][0]["html"].as_str().unwrap();
    let (tree, snapshot, styles) = capture(html, 1).unwrap();
    let id = target(&tree, 1);
    let point = center(&snapshot, id);
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), point)
            .unwrap()
            .first(),
        Some(&id)
    );
    for (property, value) in [
        ("width", "200px"),
        ("transform", "none"),
        ("perspective", "100px"),
        ("transform-origin", "50% 50% 20px"),
        ("font-size", "20px"),
    ] {
        let mut changed = retained_styles(&styles);
        changed
            .get_mut(&id)
            .unwrap()
            .style
            .set(property, value.into());
        assert!(
            hit::elements_at_point(&snapshot, &changed, &BTreeMap::new(), point).is_err(),
            "{property}"
        );
    }
    let owner = live::source_id(1, tree.get_element_by_id("owner").unwrap());
    let mut retagged = retained_styles(&styles);
    retagged.get_mut(&owner).unwrap().tag = "html".into();
    assert!(retagged[&owner].style.same_storage(&styles[&owner].style));
    assert!(hit::elements_at_point(&snapshot, &retagged, &BTreeMap::new(), point).is_err());
    for zoom in [2.0, 0.0, f32::NAN, f32::INFINITY] {
        let mut rezoomed = retained_styles(&styles);
        rezoomed.get_mut(&owner).unwrap().zoom = zoom;
        assert!(rezoomed[&owner].style.same_storage(&styles[&owner].style));
        assert!(hit::elements_at_point(&snapshot, &rezoomed, &BTreeMap::new(), point).is_err());
    }
    let mut reparented = retained_styles(&styles);
    reparented.get_mut(&id).unwrap().parent = None;
    assert!(hit::elements_at_point(&snapshot, &reparented, &BTreeMap::new(), point).is_err());
    let mut missing = retained_styles(&styles);
    missing.remove(&id);
    assert!(hit::elements_at_point(&snapshot, &missing, &BTreeMap::new(), point).is_err());
    let (fresh_tree, fresh, fresh_styles) = capture(html, 2).unwrap();
    let fresh_id = target(&fresh_tree, 2);
    assert_eq!(
        hit::elements_at_point(
            &fresh,
            &fresh_styles,
            &BTreeMap::new(),
            center(&fresh, fresh_id)
        )
        .unwrap()
        .first(),
        Some(&fresh_id)
    );
    assert!(hit::elements_at_point(&snapshot, &fresh_styles, &BTreeMap::new(), point).is_err());
}

#[test]
fn affine_flat_3d_context_rejects_unproved_effects_and_projective_rows() {
    let data = controls();
    let html = data["cases"][0]["html"].as_str().unwrap();
    for declaration in [
        "perspective:100px",
        "backface-visibility:hidden",
        "transform-box:content-box",
        "zoom:2",
        "writing-mode:vertical-rl",
        "direction:rtl",
        "rotate:1deg",
    ] {
        let changed = html.replace(
            "body{margin:0;background:white}",
            &format!("body{{margin:0;background:white;{declaration}}}"),
        );
        assert!(capture(&changed, 1).is_err(), "{declaration}");
    }
    let edge_on = html.replace("rotateY(60deg)", "rotateX(90deg)");
    assert!(capture(&edge_on, 1).is_err());
    let projective = html.replace(
        "rotateY(60deg)",
        "matrix3d(1,0,0,.001,0,1,0,0,0,0,1,0,0,0,0,1)",
    );
    assert!(capture(&projective, 1).is_err());
    let huge = html.replace("rotateY(60deg)", &"scale3d(1e38,1e38,1e38) ".repeat(12));
    assert!(capture(&huge, 1).is_err());
}

fn anonymous_flow_count(box_: &crate::layout::boxgen::LayoutBox) -> usize {
    use crate::layout::boxgen::BoxKind;
    let own = usize::from(box_.anonymous_inline_flow());
    own + match &box_.kind {
        BoxKind::Block(children)
        | BoxKind::Flex(children)
        | BoxKind::Grid(children)
        | BoxKind::Table(children) => children.iter().map(anonymous_flow_count).sum(),
        BoxKind::Lines(_) | BoxKind::Marker(_) => 0,
    }
}

#[test]
fn affine_flat_3d_generated_inline_flow_rejects_legacy_projection_substitution() {
    for transform in ["rotateY(60deg)", "scale3d(1,1,2)"] {
        let html = format!(
            "<!doctype html><style>body{{margin:0}}#owner{{position:absolute;left:40px;top:30px;width:120px;height:80px;transform:{transform}}}#target{{position:fixed;left:5px;top:7px;width:10px;height:10px}}</style><div id=owner>before<div id=block>block</div>after<div id=target></div></div>"
        );
        let mut generated = 0;
        let result = capture_inspected(&html, 1, |styled| {
            let boxes = crate::layout::boxgen::build_box_tree(styled);
            generated = anonymous_flow_count(&boxes);
            let styles = testing::collect(styled);
            assert!(
                styles
                    .values()
                    .any(|entry| entry.style.get("transform") == Some(transform)),
                "the actual cascade applies the requested transform"
            );
        });
        assert!(generated >= 2, "real mixed inline/block flow: {transform}");
        assert!(
            result
                .err()
                .unwrap()
                .to_string()
                .contains("unsupported containing block"),
            "generated styles lack the flat context witness: {transform}"
        );
    }
}

#[test]
fn affine_flat_3d_paint_query_preserves_existing_planar_contracts() {
    use crate::layout_snapshot::has_unavailable_3d_transform_paint;
    for value in [
        "none",
        "translate(2px,3px)",
        "rotateZ(30deg)",
        "ROTATEZ(30DEG)",
        "TRANSLATE3D(2PX,3PX,-0PX)",
        "SCALE3D(2,3,1E0)",
        "translate3d(2px,3px,0)",
        "translate3d(2px,3px,-0px)",
        "scale3d(2,3,1)",
        "scale3d(2,3,1.0)",
        "scale(2) translate3d(2px,3px,0) rotateZ(90deg)",
        "unparsed",
    ] {
        let style = crate::ComputedStyle::from_pairs([("transform", value)]);
        assert!(!has_unavailable_3d_transform_paint(&style), "{value}");
    }
    assert!(!has_unavailable_3d_transform_paint(
        &crate::ComputedStyle::default()
    ));
    for value in [
        "matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1)",
        "rotateX(0deg)",
        "rotateY(60deg)",
        "RoTaTeY(60DeG)",
        "MATRIX3D(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1)",
        "rotate3d(0,0,1,30deg)",
        "translateZ(0px)",
        "scaleZ(1)",
        "perspective(100px)",
        "translate3d(2px,3px,1px)",
        "scale3d(2,3,2)",
        "translate3d(2px,3px)",
        "scale3d(2,3)",
        "translate(2px,3px) rotateY(0deg)",
    ] {
        let style = crate::ComputedStyle::from_pairs([("transform", value)]);
        assert!(has_unavailable_3d_transform_paint(&style), "{value}");
    }
}

#[test]
fn affine_flat_3d_paint_capability_follows_visible_cascaded_snapshot_sources() {
    let data = controls();
    let html = data["cases"][0]["html"].as_str().unwrap();
    let (_, original, _) = capture(html, 1).unwrap();
    assert!(original.has_unavailable_3d_transform_paint());
    let uppercase = html.replace("rotateY(60deg)", "RoTaTeY(60DeG)");
    let (_, uppercase, _) = capture(&uppercase, 1).unwrap();
    assert!(uppercase.has_unavailable_3d_transform_paint());
    let overridden = html
        .replace(
            "<div id=owner>",
            "<div id=owner style='transform:translate3d(2px,3px,0)'>",
        )
        .replace("transform:translateZ(20px)", "transform:none");
    let (_, plain, _) = capture(&overridden, 1).unwrap();
    assert!(!plain.has_unavailable_3d_transform_paint());
    assert!(original.has_unavailable_3d_transform_paint());
    let hidden = html.replace("<div id=owner>", "<div id=owner style='display:none'>");
    let (_, hidden, _) = capture(&hidden, 1).unwrap();
    assert!(!hidden.has_unavailable_3d_transform_paint());
}

#[test]
fn affine_flat_3d_real_document_rejects_unproved_owners_and_capture_budget() {
    let data = controls();
    let html = data["cases"][0]["html"].as_str().unwrap();
    for replacement in [
        "<div id=owner style='display:flex'>",
        "<div id=owner style='width:auto'>",
        "<div id=owner style='height:auto'>",
        "<br id=owner>",
    ] {
        let changed = html.replace("<div id=owner>", replacement);
        assert!(capture(&changed, 1).is_err(), "{replacement}");
    }
    let oversized = html.replace(
        "<div id=owner>",
        &format!("{}<div id=owner>", "<div></div>".repeat(257)),
    );
    assert!(capture(&oversized, 1).is_err());
}

fn singular_controls() -> Value {
    let bytes = include_bytes!("../../tests/fixtures/flat3d-singular-plane-chrome158.json");
    assert_eq!(
        format!("{:x}", Sha256::digest(bytes)),
        "69faaef2b83f4fb2f2a651d2b076e5b8200cb46d69e58f20f9aaacd93981d5dd"
    );
    let data: Value = serde_json::from_slice(bytes).unwrap();
    assert_eq!(data["browser"], "158.0.8127.88");
    assert_eq!(
        data["chromeExecutableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        data["collectorSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/flat3d-singular-plane-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(data["cases"].as_array().unwrap().len(), 36);
    data
}

fn singular_expected_hit(case: &Value) -> bool {
    assert_eq!(case["points"].as_array().unwrap().len(), 201);
    assert_eq!(case["hits"].as_array().unwrap().len(), 201);
    assert_eq!(case["owner"]["matrix"].as_array().unwrap().len(), 16);
    assert_eq!(case["target"]["matrix"].as_array().unwrap().len(), 16);
    assert_eq!(case["target"]["rect"].as_array().unwrap().len(), 4);
    assert_eq!(
        case["htmlSha256"],
        format!(
            "{:x}",
            Sha256::digest(case["html"].as_str().unwrap().as_bytes())
        )
    );
    case["hits"][192]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry[1] == "target")
}

fn singular_captured_result(
    case: &Value,
    tree: &Tree,
    snapshot: &LayoutSnapshot,
    styles: &scroll::SourceStyles,
    expected: bool,
) -> Value {
    let id = target(tree, 1);
    let bounds = metrics::element_geometry(snapshot, id).unwrap().bounds;
    let rect = [bounds.x, bounds.y, bounds.width, bounds.height].map(f64::from);
    let rect_matches = rect
        .iter()
        .enumerate()
        .all(|(i, value)| Some(*value) == case["target"]["rect"][i].as_f64());
    let point = [
        case["points"][192][0].as_f64().unwrap(),
        case["points"][192][1].as_f64().unwrap(),
    ];
    match hit::elements_at_point(snapshot, styles, &BTreeMap::new(), point) {
        Ok(hits) => {
            let actual = hits.contains(&id);
            serde_json::json!({"capture":"supported","expectedTarget":expected,"actualTarget":actual,"actualRect":rect,"rectMatches":rect_matches,"matches":rect_matches && actual == expected})
        }
        Err(error) => {
            serde_json::json!({"capture":"hit-error","expectedTarget":expected,"error":error,"matches":false})
        }
    }
}

fn singular_case_result(index: usize, case: &Value) -> Value {
    let expected = singular_expected_hit(case);
    let mut observation = match capture(case["html"].as_str().unwrap(), 1) {
        Ok((tree, snapshot, styles)) => {
            singular_captured_result(case, &tree, &snapshot, &styles, expected)
        }
        Err(error) => {
            let message = error.to_string();
            let unsupported = !expected && message.contains("unsupported containing block");
            serde_json::json!({"capture":"rejected","expectedTarget":expected,"error":message,"matches":unsupported})
        }
    };
    observation["case"] = index.into();
    observation["transform"] = case["transform"].clone();
    observation["childTransform"] = case["childTransform"].clone();
    observation
}

fn homogeneous_controls() -> Value {
    let bytes = include_bytes!("../../tests/fixtures/flat3d-homogeneous-inverse-chrome158.json");
    assert_eq!(
        format!("{:x}", Sha256::digest(bytes)),
        "4092317d1bba954f5121d2ab18b3c9331a49b50a4a49e5f354b6d6b1a99e3d96"
    );
    let data: Value = serde_json::from_slice(bytes).unwrap();
    assert_eq!(data["browser"], "158.0.8127.88");
    assert_eq!(
        data["chromeExecutableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        data["collectorSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/flat3d-homogeneous-inverse-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(data["cases"].as_array().unwrap().len(), 24);
    data
}

#[test]
fn affine_flat_3d_full_inverse_controls_keep_hit_admission_honest() {
    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    let mut positives = 0;
    for (corpus, data) in [
        ("singular36", singular_controls()),
        ("homogeneous24", homogeneous_controls()),
    ] {
        let cases = data["cases"].as_array().unwrap();
        for (index, case) in cases.iter().enumerate() {
            assert!(seen.insert((
                corpus,
                case["transform"].as_str().unwrap().to_string(),
                case["childTransform"].as_str().unwrap().to_string()
            )));
            positives += usize::from(singular_expected_hit(case));
            let mut row = singular_case_result(index, case);
            row["corpus"] = corpus.into();
            rows.push(row);
        }
    }
    assert_eq!((seen.len(), positives, rows.len()), (60, 32, 60));
    eprintln!(
        "FULL_INVERSE_ROWS={}",
        serde_json::to_string(&rows).unwrap()
    );
    assert_eq!(
        rows.iter().filter(|row| row["matches"] != true).count(),
        0,
        "all60 raw Chrome center outcomes or explicit unsupported capture; no pixel claim"
    );
}

fn absolute_world_points(
    case: &Value,
    tree: &Tree,
    snapshot: &LayoutSnapshot,
    styles: &scroll::SourceStyles,
) -> Vec<Value> {
    let names = [
        ("html", "root"),
        ("body", "body"),
        ("div", "owner"),
        ("div", "target"),
    ];
    let ids: BTreeMap<_, _> = names
        .into_iter()
        .map(|(tag, name)| {
            let node = tree.get_element_by_id(name).unwrap();
            (live::source_id(1, node), serde_json::json!([tag, name]))
        })
        .collect();
    (0..201).map(|index| {
        let point = [case["points"][index][0].as_f64().unwrap(), case["points"][index][1].as_f64().unwrap()];
        match hit::elements_at_point(snapshot, styles, &BTreeMap::new(), point) {
            Ok(actual) => {
                let actual = actual.into_iter().map(|id| ids.get(&id).cloned().unwrap_or_else(|| serde_json::json!({"unknownSource":id.0}))).collect::<Vec<_>>();
                let actual = serde_json::json!(actual);
                serde_json::json!({"index":index,"point":point,"actual":actual,"expected":case["hits"][index],"matches":actual==case["hits"][index]})
            }
            Err(error) => serde_json::json!({"index":index,"point":point,"error":error,"matches":false}),
        }
    }).collect()
}

fn absolute_world_captured(
    case: &Value,
    tree: &Tree,
    snapshot: &LayoutSnapshot,
    styles: &scroll::SourceStyles,
) -> Value {
    let rects = ["owner", "target"].map(|name| {
        let node = tree.get_element_by_id(name).unwrap();
        let id = live::source_id(1, node);
        match metrics::element_geometry(snapshot, id) {
            Ok(geometry) => {
                let r = geometry.bounds;
                let actual = [r.x, r.y, r.width, r.height].map(f64::from);
                let expected = case[name]["rect"].as_array().unwrap();
                assert_eq!(expected.len(), 4);
                let matches = actual.iter().enumerate().all(|(i, n)| Some(*n)==expected[i].as_f64());
                serde_json::json!({"name":name,"actual":actual,"expected":expected,"matches":matches})
            }
            Err(error) => serde_json::json!({"name":name,"error":error,"matches":false}),
        }
    });
    let points = absolute_world_points(case, tree, snapshot, styles);
    assert_eq!(points.len(), 201);
    let mismatches = points.iter().filter(|row| row["matches"] != true).count();
    serde_json::json!({"capture":"supported","rects":rects,"points":points,"pointMismatches":mismatches,"matches":rects.iter().all(|r|r["matches"]==true)&&mismatches==0})
}

fn absolute_world_row(index: usize, case: &Value) -> Value {
    let required = case["kind"] == "absolute-containing-block"
        && matches!(
            case["transform"].as_str().unwrap(),
            "none" | "translate(0px,0px)"
        );
    let mut row = match capture(case["html"].as_str().unwrap(), 1) {
        Ok((tree, snapshot, styles)) => absolute_world_captured(case, &tree, &snapshot, &styles),
        Err(error) => {
            let unsupported = matches!(
                &error,
                LiveError::Snapshot(crate::layout_snapshot::SvgSnapshotError::Text(
                    crate::layout_snapshot::TextSnapshotError::Snapshot(
                        crate::layout_snapshot::SnapshotError::UnsupportedFixedContainingBlock
                    )
                ))
            );
            serde_json::json!({"capture":"rejected","error":format!("{error:?}"),"explicitUnsupported":unsupported,"matches":!required&&unsupported})
        }
    };
    row["case"] = index.into();
    row["kind"] = case["kind"].clone();
    row["position"] = case["position"].clone();
    row["transform"] = case["transform"].clone();
    row["childTransform"] = case["childTransform"].clone();
    row["existingBasicCaptureRequired"] = required.into();
    row
}

#[test]
fn affine_flat_3d_static_absolute_children_use_the_certified_owner_frame() {
    const RAW: &[u8] = include_bytes!("../../tests/fixtures/flat3d-absolute-world-chrome158.json");
    assert_eq!(
        format!("{:x}", Sha256::digest(RAW)),
        "56be038b68c8daa2d09ac1877da20489472ac1ad0941d7a583bf8b5445d43bca"
    );
    let control: Value = serde_json::from_slice(RAW).unwrap();
    let cases = control["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 20);
    let rows = cases
        .iter()
        .enumerate()
        .filter(|(_, case)| case["kind"] == "absolute-containing-block")
        .map(|(index, case)| absolute_world_row(index, case))
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 12);
    eprintln!(
        "STATIC_ABSOLUTE_ROWS={}",
        serde_json::to_string(&rows).unwrap()
    );
    assert_eq!(
        rows.iter()
            .filter(|row| row["capture"] != "supported" || row["matches"] != true)
            .count(),
        0,
        "all12 static/relative real owners must capture and match bothBCRs/full201stacks"
    );
}

#[test]
fn affine_flat_3d_hit_domain_uses_real_layoutunit_offsets_ends_and_extents() {
    for (transform, available) in [
        ("translate3d(33554400px,0px,1px)", true),
        ("translate3d(33554416px,0px,1px)", false),
        ("translate3d(-33554440px,0px,1px)", false),
        ("matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,33554411.99,0,1,1)", false),
        ("translate3d(-20000000px,0px,1px) scaleX(2000000)", false),
    ] {
        let html = format!("<!doctype html><style>body{{margin:0}}#owner{{position:absolute;left:0;top:0;width:20px;height:20px;transform:{transform};transform-origin:0 0}}#target{{position:fixed;left:0;top:0;width:20px;height:20px}}</style><body><div id=owner><div id=target></div></div></body>");
        let (tree, snapshot, styles) = capture(&html, 1).unwrap();
        let id = live::source_id(1, tree.get_element_by_id("target").unwrap());
        let rect = metrics::element_geometry(&snapshot, id).unwrap().bounds;
        assert!([rect.x, rect.y, rect.width, rect.height]
            .into_iter()
            .all(f32::is_finite));
        assert!(rect.width > 0. && rect.height > 0.);
        let result = hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), [1., 1.]);
        if available {
            assert!(result.is_ok(), "{transform}: {result:?}");
        } else {
            assert_eq!(
                result.unwrap_err(),
                "flat 3D hit precision unavailable",
                "{transform}"
            );
        }
        for point in [[-1., 1.], [f64::NAN, 1.], [1., f64::INFINITY]] {
            assert!(
                hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), point)
                    .unwrap()
                    .is_empty()
            );
        }
    }
    let html = "<!doctype html><style>body{margin:0;width:0}#owner{width:20px;height:20px;transform:translateZ(1px)}</style><body><div id=owner></div></body>";
    let (tree, snapshot, styles) = capture(html, 1).unwrap();
    let body = live::source_id(1, tree.query_selector("body").unwrap());
    assert_eq!(
        metrics::element_geometry(&snapshot, body)
            .unwrap()
            .bounds
            .width,
        0.
    );
    assert!(hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), [1., 1.]).is_ok());
}

#[test]
fn affine_flat_3d_huge_geometry_keeps_explicit_hit_refusal_and_stock_2d_path() {
    const RAW: &[u8] = include_bytes!("../../tests/fixtures/flat3d-absolute-world-chrome158.json");
    assert_eq!(
        format!("{:x}", Sha256::digest(RAW)),
        "56be038b68c8daa2d09ac1877da20489472ac1ad0941d7a583bf8b5445d43bca"
    );
    let data: Value = serde_json::from_slice(RAW).unwrap();
    for (index, refused) in [
        (12, false),
        (13, true),
        (14, true),
        (15, true),
        (16, true),
        (19, false),
    ] {
        let case = &data["cases"][index];
        let (tree, snapshot, styles) = capture(case["html"].as_str().unwrap(), 1).unwrap();
        let id = live::source_id(1, tree.get_element_by_id("target").unwrap());
        let r = metrics::element_geometry(&snapshot, id).unwrap().bounds;
        let expected = case["target"]["rect"].as_array().unwrap();
        assert_eq!(
            [r.x, r.y, r.width, r.height].map(f64::from),
            std::array::from_fn::<_, 4, _>(|i| expected[i].as_f64().unwrap())
        );
        let result = hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), [50., 30.]);
        if refused {
            assert_eq!(result.unwrap_err(), "flat 3D hit precision unavailable");
        } else {
            assert!(
                result.is_ok(),
                "stock2D behavior unchanged; strict example keeps old mismatch"
            );
        }
    }
}

#[test]
fn affine_flat_3d_real_scope_and_origin_rejections_keep_plain_capture_paths() {
    for (name, transform, owner_size, origin, child, sibling, supported) in [
        (
            "invalid-depth-is-not-an-owner",
            "scaleZ(nope)",
            "width:20px;height:12px",
            "0 0",
            "",
            "",
            true,
        ),
        (
            "clamped-depth-with-unproved-auto-width",
            "scaleZ(1e100)",
            "width:auto;height:12px",
            "0 0",
            "",
            "",
            false,
        ),
        (
            "supported-2d-owner-fixed-table-is-complex",
            "translate(1px,0px)",
            "width:20px;height:12px",
            "0 0",
            "<div id=complex style='position:fixed;display:table;width:10px;height:10px'></div>",
            "",
            false,
        ),
        (
            "flat-depth-and-ordinary-auto-height-sibling",
            "rotateX(0deg)",
            "width:20px;height:12px",
            "0 0",
            "",
            "<div id=aux style='display:block;width:8px;height:auto;transform:translate(1px,0px)'></div>",
            true,
        ),
        (
            "origin-non-css-vertical-tab",
            "rotateX(0deg)",
            "width:20px;height:12px",
            "0px\u{000b}0px",
            "",
            "",
            false,
        ),
    ] {
        let html = format!("<!doctype html><style>html,body{{display:block;margin:0}}head{{display:none}}#owner{{display:block;{owner_size};transform:{transform};transform-origin:{origin}}}</style><body><div id=owner>{child}</div>{sibling}</body>");
        let mut inspected = false;
        let result = capture_inspected(&html, 1, |styled| {
            inspected = true;
            let styles = testing::collect(styled);
            let style = styles.values().find(|entry| entry.style.get("transform") == Some(transform)).expect("the real cascade retains this exact transform input");
            assert_eq!(style.style.get("transform-origin"), Some(origin), "{name}");
            assert_eq!(style.style.get("height"), Some("12px"), "{name}");
        });
        assert!(inspected, "{name}: real post-cascade source walk ran");
        if supported {
            let (tree, snapshot, _) = result.unwrap_or_else(|error| panic!("{name}: {error:?}"));
            let owner = live::source_id(1, tree.get_element_by_id("owner").unwrap());
            let rect = metrics::element_geometry(&snapshot, owner).unwrap().bounds;
            assert_eq!((rect.width, rect.height), (20., 12.), "{name}");
        } else {
            let error = result.err().unwrap_or_else(|| panic!("{name}: expected an explicit unsupported capture"));
            assert!(matches!(&error, LiveError::Snapshot(crate::layout_snapshot::SvgSnapshotError::Text(crate::layout_snapshot::TextSnapshotError::Snapshot(crate::layout_snapshot::SnapshotError::UnsupportedFixedContainingBlock)))), "{name}: {error:?}");
        }
    }
}
