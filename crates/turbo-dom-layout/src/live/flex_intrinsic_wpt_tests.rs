//! Original complete WPT documents, focused used main-axis geometry.
//! Full independent pixel/reftest outcomes are retained separately in raster tests.
use crate::cssom_view::metrics;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use turbo_dom::rtdom::tree::NodeType;

const SOURCES: &[(&str, &str)] = &[
    ("flex-basis-001.html", include_str!("../../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-basis-001.html")),
    ("flex-basis-002.html", include_str!("../../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-basis-002.html")),
    ("flex-basis-003.html", include_str!("../../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-basis-003.html")),
    ("flex-basis-004.html", include_str!("../../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-basis-004.html")),
    ("flex-basis-005.html", include_str!("../../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-basis-005.html")),
    ("flex-basis-006.html", include_str!("../../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-basis-006.html")),
    ("flex-basis-007.html", include_str!("../../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-basis-007.html")),
    ("flex-basis-008.html", include_str!("../../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-basis-008.html")),
    ("flex-direction-row-reverse.html", include_str!("../../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-direction-row-reverse.html")),
    ("flex-grow-002.html", include_str!("../../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-grow-002.html")),
    ("flex-shrink-001.html", include_str!("../../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-shrink-001.html")),
    ("flex-shrink-002.html", include_str!("../../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/flex-shrink-002.html")),
    ("gap-011.html", include_str!("../../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/gap-011.html")),
    ("gap-012.html", include_str!("../../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/gap-012.html")),
    ("gap-013.html", include_str!("../../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/gap-013.html")),
    ("gap-014.html", include_str!("../../../turbo-dom-raster/tests/fixtures/wpt-flex-basis/gap-014.html")),
];

#[test]
fn original_flex_wpt_main_axis_matches_independent_chrome158() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/flex-intrinsic-wpt-chrome158-v3.json"
    ))
    .unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    assert_eq!(
        oracle["collectorSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/flex-intrinsic-wpt-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), SOURCES.len());
    let mut failures = Vec::new();
    let mut rows = Vec::new();
    for (name, html) in SOURCES {
        let case = oracle["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["source"] == *name)
            .unwrap();
        assert_eq!(
            case["sourceSha256"],
            format!("{:x}", Sha256::digest(html.as_bytes()))
        );
        // The live host owns stylesheet collection; preserve the real source sheets.
        let source_tree = crate::parse_html_tree(html);
        let view = crate::TreeView::new(&source_tree);
        let css = crate::collect_style_css_tree(&view, &view.children(source_tree.root()));
        assert!(
            !css.trim().is_empty(),
            "{name}: original stylesheet required"
        );
        let css_sha = format!("{:x}", Sha256::digest(css.as_bytes()));
        let (tree, snapshot, styles) =
            super::testing::layout(html, &css, (800.0, 1200.0), Some(1.0));
        let id = |handle| super::source_id(super::testing::DOCUMENT, handle);
        let container = tree
            .handles()
            .find(|&handle| {
                styles
                    .get(&id(handle))
                    .is_some_and(|s| matches!(s.style.get("display"), Some("flex" | "inline-flex")))
            })
            .unwrap();
        let container_style = &styles[&id(container)].style;
        assert!(matches!(
            container_style.get("display"),
            Some("flex" | "inline-flex")
        ));
        let column = case["direction"].as_str().unwrap().starts_with("column");
        let parent = metrics::element_geometry(&snapshot, id(container))
            .unwrap()
            .bounds;
        let children: Vec<_> = tree
            .children(container)
            .into_iter()
            .filter(|&handle| tree.node_type(handle) == NodeType::Element)
            .collect();
        assert_eq!(children.len(), case["children"].as_array().unwrap().len());
        for child in &children {
            let style = &styles[&id(*child)].style;
            assert!(
                [
                    "width",
                    "height",
                    "flex",
                    "flex-basis",
                    "flex-grow",
                    "flex-shrink"
                ]
                .iter()
                .any(|property| style.get(property).is_some()),
                "{name}: actual native flex child declarations required"
            );
        }
        let mut actual_children = Vec::new();
        for (index, handle) in children.into_iter().enumerate() {
            let rect = metrics::element_geometry(&snapshot, id(handle))
                .unwrap()
                .bounds;
            let (origin, size, axis) = if column {
                (rect.y - parent.y, rect.height, 1)
            } else {
                (rect.x - parent.x, rect.width, 0)
            };
            let expected = &case["children"][index]["rect"];
            let offset =
                expected[axis].as_f64().unwrap() - case["container"][axis].as_f64().unwrap();
            let expected_size = expected[axis + 2].as_f64().unwrap();
            if (f64::from(origin) - offset).abs() > 0.001
                || (f64::from(size) - expected_size).abs() > 0.001
            {
                failures.push(format!(
                    "{name} child{index}: [{origin},{size}] != [{offset},{expected_size}]"
                ));
            }
            actual_children.push(json!({"origin":origin,"size":size,"expectedOrigin":offset,"expectedSize":expected_size}));
        }
        rows.push(json!({"source":name,"hostStylesheetSha256":css_sha,"nativeContainerDisplay":container_style.get("display"),"column":column,"children":actual_children,"scope":"Used main-axis sizes/offsets relative to container. Not full pixels or caption/font parity."}));
    }
    let report = json!({"cases":rows,"failures":failures});
    if let Some(path) = std::env::var_os("TURBO_DOM_FLEX_INTRINSIC_REPORT") {
        std::fs::write(path, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    }
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    assert!(
        report["failures"].as_array().unwrap().is_empty(),
        "Original WPT flex main-axis failures"
    );
}

#[test]
fn flex_intrinsic_minimum_preserves_explicit_bounds_content_replaced_and_grid() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/flex-intrinsic-wpt-chrome158-v3.json"
    ))
    .unwrap();
    let sources = include_str!("../../tests/fixtures/flex-intrinsic-authored-cases.json");
    assert_eq!(
        oracle["authoredCasesSha256"],
        format!("{:x}", Sha256::digest(sources.as_bytes()))
    );
    let cases: Value = serde_json::from_str(sources).unwrap();
    assert_eq!(oracle["authored"].as_array().unwrap().len(), 6);
    for case in cases.as_array().unwrap() {
        let name = case["id"].as_str().unwrap();
        let html = case["html"].as_str().unwrap();
        let expected = oracle["authored"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == name)
            .unwrap();
        assert_eq!(
            expected["htmlSha256"],
            format!("{:x}", Sha256::digest(html.as_bytes()))
        );
        let (tree, snapshot, _) = super::testing::layout(html, "", (800.0, 1200.0), Some(1.0));
        let container = tree.query_selector("#g").unwrap();
        let children: Vec<_> = tree
            .children(container)
            .into_iter()
            .filter(|&node| tree.node_type(node) == NodeType::Element)
            .collect();
        assert_eq!(
            children.len(),
            expected["children"].as_array().unwrap().len()
        );
        for (index, node) in children.into_iter().enumerate() {
            let rect = metrics::element_geometry(
                &snapshot,
                super::source_id(super::testing::DOCUMENT, node),
            )
            .unwrap()
            .bounds;
            for (axis, value) in [rect.x, rect.y, rect.width, rect.height]
                .into_iter()
                .enumerate()
            {
                let expected = expected["children"][index]["rect"][axis].as_f64().unwrap();
                assert!(
                    (f64::from(value) - expected).abs() < 0.001,
                    "{name} child{index} axis{axis}: {value} != {expected}"
                );
            }
        }
    }
}

fn adversarial_snapshot(
    tree: &turbo_dom::Tree,
) -> Result<
    (
        crate::layout_snapshot::LayoutSnapshot,
        crate::cssom_view::scroll::SourceStyles,
    ),
    super::LiveError,
> {
    adversarial_snapshot_at_scale(tree, 1.0)
}

pub(super) fn adversarial_snapshot_at_scale(
    tree: &turbo_dom::Tree,
    layout_scale: f32,
) -> Result<
    (
        crate::layout_snapshot::LayoutSnapshot,
        crate::cssom_view::scroll::SourceStyles,
    ),
    super::LiveError,
> {
    let view = crate::TreeView::new(tree);
    let css = crate::collect_style_css_tree(&view, &view.children(tree.root()));
    let children = super::testing::light_children(tree);
    let provider = |h| children.get(&h).map_or(&[][..], Vec::as_slice);
    let live_tree = super::LiveTree {
        tree,
        document: super::testing::DOCUMENT,
        children: &provider,
    };
    let captured = super::capture(&live_tree)?;
    let matched = super::testing::prematch(tree, &css, 800.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| super::OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let live_style = super::LiveStyle {
        tree: live_tree,
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(crate::style::parse_declarations(text)),
    };
    let fonts = crate::FontRegistry::new();
    let images = crate::ImageCtx::none();
    super::snapshot(
        &live_style,
        &captured,
        &super::LiveOptions { layout_scale },
        |styled| Ok(super::testing::collect(styled)),
        &crate::layout_snapshot::SnapshotInputs {
            width: 800.0,
            height: 600.0,
            fonts: &fonts,
            images: &images,
        },
        &mut crate::Diagnostics::default(),
    )
}

fn adversarial_geometry(case: &Value) -> Value {
    let html = case["html"].as_str().unwrap();
    assert_eq!(
        case["sourceSha256"],
        format!("{:x}", Sha256::digest(html.as_bytes()))
    );
    let tree = crate::parse_html_tree(html);
    let (snapshot, styles) = match adversarial_snapshot(&tree) {
        Ok(result) => result,
        Err(error) => return json!({"id":case["id"],"pass":false,"nativeError":error.to_string()}),
    };
    let mut differences = Vec::new();
    let mut nodes = Vec::new();
    for name in ["container", "target", "peer"] {
        let node = tree.get_element_by_id(name).unwrap();
        let id = super::source_id(super::testing::DOCUMENT, node);
        let rect = match metrics::element_geometry(&snapshot, id) {
            Ok(geometry) => geometry.bounds,
            Err(error) => {
                return json!({"id":case["id"],"pass":false,"nativeNode":name,"nativeError":format!("{error:?}")})
            }
        };
        let actual = [rect.x, rect.y, rect.width, rect.height];
        for (axis, number) in actual.into_iter().enumerate() {
            let expected = case[name]["rect"][axis].as_f64().unwrap();
            if (f64::from(number) - expected).abs() > 0.001 {
                differences.push(format!("{name} axis{axis}: {number} != {expected}"));
            }
        }
        let style = &styles[&id].style;
        nodes.push(json!({"id":name,"rect":actual,"flexGrow":style.get("flex-grow"),"flexShrink":style.get("flex-shrink"),"flexBasis":style.get("flex-basis")}));
    }
    json!({"id":case["id"],"pass":differences.is_empty(),"nodes":nodes,"differences":differences})
}

fn styled_source(
    nodes: &[crate::StyledNode],
    source: turbo_dom::Handle,
) -> Option<&crate::StyledElement> {
    for node in nodes {
        if let Some(element) = node.as_element() {
            if element.source == Some(source) {
                return Some(element);
            }
            if let Some(child) = styled_source(&element.children, source) {
                return Some(child);
            }
        }
    }
    None
}

fn adversarial_xml(case: &Value) -> Value {
    let source = case["source"].as_str().unwrap();
    assert_eq!(
        case["sourceSha256"],
        format!("{:x}", Sha256::digest(source.as_bytes()))
    );
    let parsed = turbo_dom::rtdom::xml_documents::parse(source);
    assert!(parsed.well_formed);
    let tree = parsed.tree;
    let styled = crate::style_html_tree(&tree, "", 800.0, &crate::HtmlOptions::default());
    let target = styled_source(&styled, tree.get_element_by_id("target").unwrap()).unwrap();
    let expected_color =
        crate::layout::value::parse_color(case["target"]["background"].as_str().unwrap());
    let color = target
        .style
        .get("background-color")
        .and_then(crate::layout::value::parse_color);
    let width = target.style.get("width");
    let mut pass = width == case["target"]["width"].as_str() && color == expected_color;
    let fill = if let Some(expected) = case["rectFill"].as_str() {
        if let Some(rect) = styled_source(&styled, tree.get_element_by_id("rect").unwrap()) {
            let actual = rect
                .style
                .get("fill")
                .and_then(crate::layout::value::parse_color);
            pass &= actual == crate::layout::value::parse_color(expected);
            json!({"value":rect.style.get("fill")})
        } else {
            pass = false;
            json!({"nativeUnavailable":"SVG descendant not retained as a styled layout source"})
        }
    } else {
        Value::Null
    };
    json!({"id":case["id"],"pass":pass,"width":width,"color":format!("{color:?}"),"fill":fill,"scope":"Actual XML tree stylesheet and cascade; not full pixels or live XML geometry."})
}

#[test]
fn flex_adversarial_chrome158_complete_geometry_and_xml_controls() {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/flex-674-adversarial-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    assert_eq!(
        oracle["collectorSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/flex-674-adversarial-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["flex"].as_array().unwrap().len(), 68);
    assert_eq!(oracle["iframes"].as_array().unwrap().len(), 32);
    assert_eq!(oracle["xml"].as_array().unwrap().len(), 8);
    let flex: Vec<_> = oracle["flex"]
        .as_array()
        .unwrap()
        .iter()
        .map(adversarial_geometry)
        .collect();
    let iframes: Vec<_> = oracle["iframes"]
        .as_array()
        .unwrap()
        .iter()
        .map(adversarial_geometry)
        .collect();
    let xml: Vec<_> = oracle["xml"]
        .as_array()
        .unwrap()
        .iter()
        .map(adversarial_xml)
        .collect();
    let report = json!({"flex":flex,"iframes":iframes,"xml":xml});
    if let Some(path) = std::env::var_os("TURBO_DOM_FLEX_ADVERSARIAL_REPORT") {
        std::fs::write(path, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    }
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    assert!(
        report.as_object().unwrap().values().all(|group| group
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["pass"] == true)),
        "Independent flex/iframe/XML controls have native failures"
    );
}

#[test]
fn iframe_auto_width_keeps_genuine_native_replaced_minimum_path() {
    let html = "<!doctype html><body style='margin:0'><div id='container' style='display:flex;width:100px;height:20px'><iframe id='frame' style='width:auto;min-width:0;height:20px;border:0;flex:0 1 auto'></iframe></div></body>";
    let (tree, snapshot, styles) = super::testing::layout(html, "", (800.0, 600.0), Some(1.0));
    let frame = tree.get_element_by_id("frame").unwrap();
    let frame_source = super::source_id(super::testing::DOCUMENT, frame);
    assert_eq!(styles[&frame_source].style.get("width"), Some("auto"));
    for id in ["container", "frame"] {
        let handle = tree.get_element_by_id(id).unwrap();
        let source = super::source_id(super::testing::DOCUMENT, handle);
        let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
        assert_eq!(
            (rect.x, rect.y, rect.width, rect.height),
            (0.0, 0.0, 100.0, 20.0),
            "{id}"
        );
    }
}
