//! Actual native capture of unchanged independent CSS allocation sources.
use crate::layout::flex::{
    record_native_allocations, take_native_allocations, NativeAllocationRecord,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use turbo_dom::rtdom::tree::NodeType;

const CASES: [&str; 11] = [
    "equal-3-width-100",
    "equal-3-width-101",
    "equal-3-width-103",
    "unequal-grow-100",
    "unequal-grow-101",
    "unequal-grow-103",
    "unequal-shrink-100",
    "unequal-shrink-101",
    "unequal-shrink-103",
    "direction-row-order-false",
    "direction-row-reverse-order-false",
];

fn oracle() -> Value {
    let oracle: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/flex-674-allocation-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["chrome"]["version"], "158.0.8127.88");
    assert_eq!(
        oracle["chrome"]["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["collectorSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/flex-674-allocation-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["observationCount"], 116);
    assert_eq!(oracle["observations"].as_array().unwrap().len(), 116);
    oracle
}

/// This test owns the entire newly parsed tree, all its supplied UA/author rules
/// and its empty resource set. It never asserts unknown browser host evidence.
fn resource_proof(
    tree: &turbo_dom::Tree,
    css: &str,
    matched: &[(crate::style::CascadeOrigin, Vec<super::PreMatched>)],
) -> Value {
    assert!(
        !css.contains('@'),
        "no imported/adopted/font-face sheet in this fixture"
    );
    assert!(!css.contains("::"), "no author generated-content selector");
    assert!(!css.contains("url("), "no CSS resource in this fixture");
    let mut sheets = 0;
    for node in tree.handles() {
        assert!(
            tree.shadow_root(node).is_none(),
            "fixture has no shadow tree"
        );
        if tree.node_type(node) != NodeType::Element {
            continue;
        }
        sheets += usize::from(tree.local_name(node) == Some("style"));
        for attribute in ["src", "href", "style"] {
            assert!(
                tree.get_attribute(node, attribute).is_none(),
                "unexpected resource/inline sheet"
            );
        }
    }
    assert_eq!(sheets, 1);
    let mut applicable = 0;
    for (_, rules) in matched {
        for rule in rules.iter().filter(|rule| !rule.targets.is_empty()) {
            applicable += 1;
            assert!(
                rule.declarations.iter().all(|declaration| {
                    declaration.property != "content"
                        || matches!(declaration.value.as_str(), "normal" | "none")
                }),
                "actual applicable UA/author content rule"
            );
        }
    }
    assert!(applicable > 0);
    json!({"authorSheets":sheets,"authorCssSha256":format!("{:x}",Sha256::digest(css.as_bytes())),
        "uaProducerSha256":format!("{:x}",Sha256::digest(include_bytes!("testing.rs"))),
        "baseUaProducerSha256":format!("{:x}",Sha256::digest(include_bytes!("../html_layout.rs"))),
        "applicableRules":applicable,"externalResources":0,"shadowRoots":0,
        "scope":"Exact newly parsed test tree and supplied native UA/author rules; no claim about unknown hosts."})
}

fn snapshot(
    tree: &turbo_dom::Tree,
    qualified: bool,
) -> (
    crate::layout_snapshot::LayoutSnapshot,
    Value,
    crate::cssom_view::scroll::SourceStyles,
) {
    let view = crate::TreeView::new(tree);
    let css = crate::collect_style_css_tree(&view, &view.children(tree.root()));
    let matched = super::testing::prematch(tree, &css, 800.0);
    let proof = resource_proof(tree, &css, &matched);
    let children = super::testing::light_children(tree);
    let provider = |h| children.get(&h).map_or(&[][..], Vec::as_slice);
    let live_tree = super::LiveTree {
        tree,
        document: super::testing::DOCUMENT,
        children: &provider,
    };
    let capture = super::capture(&live_tree).unwrap();
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| super::OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let style = super::LiveStyle {
        tree: live_tree,
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(crate::style::parse_declarations(text)),
    };
    let fonts = crate::FontRegistry::new();
    let images = crate::ImageCtx::none();
    let collect = |styled: &mut [crate::StyledNode]| Ok(super::testing::collect(styled));
    let inputs = crate::layout_snapshot::SnapshotInputs {
        width: 800.0,
        height: 600.0,
        fonts: &fonts,
        images: &images,
    };
    let options = super::LiveOptions { layout_scale: 1.0 };
    let mut diagnostics = crate::Diagnostics::default();
    let (snapshot, styles) = if qualified {
        super::snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &capture,
            &options,
            &[],
            collect,
            &inputs,
            &mut diagnostics,
        )
    } else {
        super::snapshot(
            &style,
            &capture,
            &options,
            collect,
            &inputs,
            &mut diagnostics,
        )
    }
    .unwrap();
    (snapshot, proof, styles)
}

fn geometry(
    tree: &turbo_dom::Tree,
    snapshot: &crate::layout_snapshot::LayoutSnapshot,
    observation: &Value,
) -> (Vec<Value>, Vec<String>) {
    let mut rows = Vec::new();
    let mut differences = Vec::new();
    for node in observation["nodes"].as_array().unwrap() {
        let id = node["id"].as_str().unwrap();
        let handle = tree.get_element_by_id(id).unwrap();
        let source = super::source_id(super::testing::DOCUMENT, handle);
        let rect = crate::cssom_view::metrics::element_geometry(snapshot, source)
            .unwrap()
            .bounds;
        let actual = json!({"x":rect.x,"y":rect.y,"width":rect.width,"height":rect.height});
        for axis in ["x", "y", "width", "height"] {
            let value = actual[axis].as_f64().unwrap();
            let expected = node["rect"][axis].as_f64().unwrap();
            if value != expected {
                differences.push(format!("{id} {axis}: {value} != {expected}"));
            }
        }
        rows.push(json!({"id":id,"source":source.0,"actual":actual,"chrome":node["rect"]}));
    }
    (rows, differences)
}

fn receipt(record: &NativeAllocationRecord, source: u64, observation: &Value) -> bool {
    let width = observation["nodes"][0]["rect"]["width"].as_f64().unwrap() as f32;
    record_source(record, source)
        && record.original.run_mode == taffy::RunMode::PerformLayout
        && record.original.known_dimensions == taffy::Size::NONE
        && record.derived.known_dimensions.width == Some(width)
        && record.derived.run_mode == taffy::RunMode::PerformLayout
        && record.root.size == record.output.size
        && record.root.size.width == width
        && record.children.len() == 3
}

fn record_source(record: &NativeAllocationRecord, source: u64) -> bool {
    record.source == source
        && record.epoch > 0
        && record.style.native_source_order() == Some((source, record.path.as_slice()))
}

#[test]
fn native_flex_css64_proved_sources_match_retained_chrome158() {
    let oracle = oracle();
    let _recording = record_native_allocations();
    let mut rows = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for observation in oracle["observations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| CASES.contains(&case["id"].as_str().unwrap()))
    {
        let source = observation["html"].as_str().unwrap();
        let sha = format!("{:x}", Sha256::digest(source.as_bytes()));
        assert_eq!(observation["sourceSha256"], sha);
        assert_eq!(observation["contentType"], "text/html");
        assert_eq!(observation["compatMode"], "CSS1Compat");
        assert!(observation["blockedRequests"]
            .as_array()
            .unwrap()
            .is_empty());
        let id = observation["id"].as_str().unwrap();
        let dpr = observation["dpr"].as_u64().unwrap();
        assert!(matches!(dpr, 1 | 2));
        assert!(seen.insert((id.to_owned(), dpr)));
        let tree = crate::parse_html_tree(source);
        let (snapshot, resource_proof, styles) = snapshot(&tree, true);
        let (nodes, differences) = geometry(&tree, &snapshot, observation);
        let container = tree.get_element_by_id("container").unwrap();
        let owner = super::source_id(super::testing::DOCUMENT, container).0;
        let records = take_native_allocations();
        let style_token_match = records.len() == 1
            && records.iter().all(|record| {
                styles
                    .get(&super::SourceId(record.source))
                    .is_some_and(|returned| {
                        returned.style.native_source_order()
                            == Some((record.source, record.path.as_slice()))
                    })
            });
        let completed = records
            .iter()
            .filter(|record| receipt(record, owner, observation))
            .count();
        rows.push(json!({"id":id,"dpr":dpr,"nativeScale":1.0,"sourceSha256":sha,
            "nodes":nodes,"geometryPass":differences.is_empty(),"differences":differences,
            "completedReceipts":completed,"styleTokenMatch":style_token_match,"receiptRaw":format!("{records:#?}"),"resourceProof":resource_proof}));
    }
    assert_eq!(seen.len(), 22);
    let geometric_passes = rows
        .iter()
        .filter(|row| row["geometryPass"] == true)
        .count();
    let completed = rows
        .iter()
        .filter(|row| row["completedReceipts"] == 1)
        .count();
    let style_tokens = rows
        .iter()
        .filter(|row| row["styleTokenMatch"] == true)
        .count();
    let report = json!({"scope":"11 unchanged retained116 sources, native proof API; not whole674/paint/capture certification.",
        "sourceLabel":std::env::var("TURBO_DOM_674_NATIVE_ADAPTER_LABEL").unwrap_or_else(|_|"UNLABELLED".into()),"observations":rows,
        "geometryPasses":geometric_passes,"returnedStyleTokenRows":style_tokens,"completedReceiptRows":completed,"expectedObservations":22});
    if let Some(path) = std::env::var_os("TURBO_DOM_674_NATIVE_ADAPTER_REPORT") {
        std::fs::write(path, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    }
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    assert_eq!(
        geometric_passes, 22,
        "Independent native geometry differs; full rows retained"
    );
    assert_eq!(
        style_tokens, 22,
        "Returned styles must retain the actual snapshot source token"
    );
    assert_eq!(
        completed, 22,
        "Missing actual successful source-bound allocation receipts"
    );
}

fn append_css(source: &str, css: &str, wrapper: bool) -> String {
    let (head, body) = source.split_once("</style>").unwrap();
    if wrapper {
        format!("{head}{css}</style><section id=outer>{body}</section>")
    } else {
        format!("{head}{css}</style>{body}")
    }
}

fn raw_geometry(snapshot: &crate::layout_snapshot::LayoutSnapshot) -> Value {
    Value::Array(snapshot.fragments().iter().map(|fragment| json!({
        "source":fragment.source_id.map(|source| source.0),
        "ancestors":fragment.source_ancestors.iter().map(|source| source.0).collect::<Vec<_>>(),
        "kind":format!("{:?}",fragment.kind),
        "rect":[fragment.rect.x,fragment.rect.y,fragment.rect.width,fragment.rect.height],
        "world":fragment.world_transform,
        "quad":fragment.quad.iter().map(|point| [point.x,point.y]).collect::<Vec<_>>(),
        "bounds":[fragment.transformed_bounds.x,fragment.transformed_bounds.y,
            fragment.transformed_bounds.width,fragment.transformed_bounds.height],
    })).collect())
}

fn captured_factor(
    styles: &crate::cssom_view::scroll::SourceStyles,
    source: super::SourceId,
    property: &str,
) -> String {
    styles[&source].style.get(property).unwrap().to_owned()
}

fn assert_real_overflow(
    styles: &crate::cssom_view::scroll::SourceStyles,
    source: super::SourceId,
    finite_required: bool,
    shrink: bool,
) -> Value {
    let property = if shrink { "flex-shrink" } else { "flex-grow" };
    let factor = captured_factor(styles, source, property);
    let number = factor
        .parse::<f64>()
        .ok()
        .or_else(|| crate::layout::value::parse_calculated_number(&factor));
    let finite_overflow =
        number.is_some_and(|number| number.is_finite() && number > f64::from(f32::MAX));
    println!("Actual winning factor {factor:?}, canonical numeric {number:?}");
    if finite_required {
        assert!(
            finite_overflow,
            "Actual literal factor {factor:?} is not finite overflow: {number:?}"
        );
    } else {
        assert!(number.is_none_or(|value| !value.is_finite() || value > f64::from(f32::MAX)),
            "Actual calc factor unexpectedly became an ordinary finite factor: {factor:?} {number:?}");
    }
    json!({"winningFactor":factor,"canonicalNumber":number.filter(|value| value.is_finite()),
        "finiteOverflowProved":finite_overflow,
        "classification":if finite_overflow { "FINITE_F64_OVERFLOW" } else { "UNPROVABLE_CANONICAL_CALC_FACTOR" }})
}

#[test]
fn native_flex_css64_unproved_factors_and_contexts_use_real_floating_path() {
    let oracle = oracle();
    let original = oracle["observations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == "equal-3-width-100" && row["dpr"] == 1)
        .unwrap()["html"]
        .as_str()
        .unwrap();
    let cases = [
        (
            "literal-factor-overflow",
            "#item0{flex-grow:1e100}",
            false,
            true,
        ),
        (
            "calc-factor-overflow",
            "#item0{flex-grow:calc(1e38 * 10)}",
            false,
            true,
        ),
        (
            "shrink-factor-overflow",
            "#item0{flex-shrink:1e100}",
            false,
            true,
        ),
        (
            "flex-ancestor",
            "#outer{display:flex;width:200px;height:100px}",
            true,
            false,
        ),
        (
            "grid-ancestor",
            "#outer{display:grid;width:200px;height:100px;grid-template-columns:100px}",
            true,
            false,
        ),
        (
            "transformed-ancestor",
            "#outer{display:block;width:200px;height:100px;transform:translateX(0px)}",
            true,
            false,
        ),
        (
            "transformed-owner",
            "#container{transform:translateX(0px)}",
            false,
            false,
        ),
    ];
    let _recording = record_native_allocations();
    let mut rows = Vec::new();
    for (id, css, wrapper, overflow) in cases {
        let source = append_css(original, css, wrapper);
        let tree = crate::parse_html_tree(&source);
        let (floating, _, _) = snapshot(&tree, false);
        let floating_records = take_native_allocations();
        let (qualified, proof, styles) = snapshot(&tree, true);
        let qualified_records = take_native_allocations();
        let factor = if overflow {
            let item = tree.get_element_by_id("item0").unwrap();
            Some(assert_real_overflow(
                &styles,
                super::source_id(super::testing::DOCUMENT, item),
                id != "calc-factor-overflow",
                id == "shrink-factor-overflow",
            ))
        } else {
            None
        };
        let raw_floating = raw_geometry(&floating);
        let raw_qualified = raw_geometry(&qualified);
        rows.push(json!({"id":id,"source":source,"sourceSha256":format!("{:x}",Sha256::digest(source.as_bytes())),
            "nativeScale":1.0,"resourceProof":proof,"actualWinningFactor":factor,
            "ordinaryFloating":raw_floating,"qualified":raw_qualified,
            "floatingEqual":raw_floating==raw_qualified,
            "ordinaryReceipts":floating_records.len(),"qualifiedReceipts":qualified_records.len(),
            "ordinaryReceiptRaw":format!("{floating_records:#?}"),"qualifiedReceiptRaw":format!("{qualified_records:#?}")}));
    }
    assert_eq!(rows.len(), 7);
    let report = json!({"scope":"Genuine public native captures; negative domain controls compare same-input ordinary Floating. No Chrome parity claimed for these new controls.","observations":rows});
    if let Some(path) = std::env::var_os("TURBO_DOM_674_NATIVE_GUARD_REPORT") {
        std::fs::write(path, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    }
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    assert!(
        report["observations"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| {
                row["floatingEqual"] == true
                    && row["ordinaryReceipts"] == 0
                    && row["qualifiedReceipts"] == 0
            }),
        "Unproved input obtained a new receipt or changed Floating output; all rows retained"
    );
}

// Append-only unit draft. All style/source tokens come from actual live captures.
pub(crate) fn witness_nodes(
    tree: &turbo_dom::Tree,
    qualified: bool,
) -> (
    crate::layout_snapshot::LayoutSnapshot,
    Value,
    Vec<crate::StyledNode>,
) {
    witness_nodes_with_contexts(tree, qualified, &[])
}

fn witness_nodes_with_contexts(
    tree: &turbo_dom::Tree,
    qualified: bool,
    contexts: &[super::SourceId],
) -> (
    crate::layout_snapshot::LayoutSnapshot,
    Value,
    Vec<crate::StyledNode>,
) {
    let view = crate::TreeView::new(tree);
    let css = crate::collect_style_css_tree(&view, &view.children(tree.root()));
    let matched = super::testing::prematch(tree, &css, 800.0);
    let proof = resource_proof(tree, &css, &matched);
    let children = super::testing::light_children(tree);
    let provider = |h| children.get(&h).map_or(&[][..], Vec::as_slice);
    let live_tree = super::LiveTree {
        tree,
        document: super::testing::DOCUMENT,
        children: &provider,
    };
    let capture = super::capture(&live_tree).unwrap();
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| super::OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let style = super::LiveStyle {
        tree: live_tree,
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(crate::style::parse_declarations(text)),
    };
    let fonts = crate::FontRegistry::new();
    let images = crate::ImageCtx::none();
    let collect = |styled: &mut [crate::StyledNode]| Ok(styled.to_vec());
    let inputs = crate::layout_snapshot::SnapshotInputs {
        width: 800.0,
        height: 600.0,
        fonts: &fonts,
        images: &images,
    };
    let options = super::LiveOptions { layout_scale: 1.0 };
    let mut diagnostics = crate::Diagnostics::default();
    let (snapshot, styles) = if qualified {
        super::snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &capture,
            &options,
            contexts,
            collect,
            &inputs,
            &mut diagnostics,
        )
    } else {
        super::snapshot(
            &style,
            &capture,
            &options,
            collect,
            &inputs,
            &mut diagnostics,
        )
    }
    .unwrap();
    (snapshot, proof, styles)
}

fn witness_fixture() -> String {
    oracle()["observations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == "equal-3-width-100" && row["dpr"] == 1)
        .unwrap()["html"]
        .as_str()
        .unwrap()
        .to_owned()
}

pub(crate) fn actual_element(
    nodes: &[crate::StyledNode],
    source: turbo_dom::Handle,
) -> &crate::StyledElement {
    for node in nodes {
        if let crate::StyledNode::Element(element) = node {
            if element.source == Some(source) {
                return element;
            }
            if let Some(found) = find_actual_element(&element.children, source) {
                return found;
            }
        }
    }
    panic!("real captured source absent");
}

fn find_actual_element(
    nodes: &[crate::StyledNode],
    source: turbo_dom::Handle,
) -> Option<&crate::StyledElement> {
    nodes.iter().find_map(|node| match node {
        crate::StyledNode::Element(element) if element.source == Some(source) => Some(element),
        crate::StyledNode::Element(element) => find_actual_element(&element.children, source),
        crate::StyledNode::Text(_) => None,
    })
}

fn swap_owner(nodes: &mut [crate::StyledNode], source: turbo_dom::Handle) -> bool {
    for node in nodes {
        if let crate::StyledNode::Element(element) = node {
            if element.source == Some(source) {
                element.children.swap(0, 1);
                return true;
            }
            if swap_owner(&mut element.children, source) {
                return true;
            }
        }
    }
    false
}

#[test]
fn native_flex_css64_witness_rejects_duplicate_dropped_and_changed_real_sources() {
    let source = witness_fixture();
    let tree = crate::parse_html_tree(&source);
    let (_, _, nodes) = witness_nodes(&tree, true);
    let witness = super::flex_witness::Witness::from_verified(&nodes).unwrap();
    let owner = actual_element(&nodes, tree.get_element_by_id("container").unwrap());
    let child = actual_element(&nodes, tree.get_element_by_id("item0").unwrap());
    assert!(witness.matches_style(&owner.style));
    assert!(witness.simple_ancestry(&owner.style));
    let duplicated = [nodes.clone(), nodes.clone()].concat();
    assert!(super::flex_witness::Witness::from_verified(&duplicated).is_none());
    // The subtree remains genuine; dropping its actual ancestors cannot prove them.
    let subtree = vec![crate::StyledNode::Element(owner.clone())];
    let dropped = super::flex_witness::Witness::from_verified(&subtree).unwrap();
    assert!(!dropped.simple_ancestry(&owner.style));
    let root_element = nodes
        .iter()
        .find_map(|node| match node {
            crate::StyledNode::Element(element) => Some(element),
            crate::StyledNode::Text(_) => None,
        })
        .unwrap();
    assert!(!dropped.matches_style(&root_element.style));
    let (_, _, ordinary) = witness_nodes(&tree, false);
    let ordinary_owner = actual_element(&ordinary, tree.get_element_by_id("container").unwrap());
    assert!(!witness.simple_ancestry(&ordinary_owner.style));
    assert!(super::flex_witness::Witness::from_verified(&ordinary).is_none());
    let changed = crate::parse_html_tree(&append_css(&source, "#item0{height:21px}", false));
    let (_, _, changed_nodes) = witness_nodes(&changed, true);
    let changed_child = actual_element(&changed_nodes, changed.get_element_by_id("item0").unwrap());
    assert_ne!(child.style, changed_child.style);
    assert!(!witness.matches_style(&changed_child.style));
    assert!(!super::flex_witness::unchanged(
        Some(&nodes),
        &changed_nodes
    ));
    assert!(!super::flex_witness::unchanged(None, &nodes));
    assert!(super::flex_witness::unchanged(Some(&nodes), &nodes));
    let opaque = crate::parse_html_tree(&append_css(&source, "#container{opacity:.5}", false));
    let owner = opaque.get_element_by_id("container").unwrap();
    let _recording = record_native_allocations();
    let (snapshot, _, _) = witness_nodes_with_contexts(
        &opaque,
        true,
        &[super::source_id(super::testing::DOCUMENT, owner)],
    );
    assert!(!snapshot.fragments().is_empty());
    assert!(take_native_allocations().is_empty());
    let children = super::testing::light_children(&tree);
    let provider = |h| children.get(&h).map_or(&[][..], Vec::as_slice);
    let capture = super::capture(&super::LiveTree {
        tree: &tree,
        document: super::testing::DOCUMENT,
        children: &provider,
    })
    .unwrap();
    let mut swapped = nodes.clone();

    assert!(swap_owner(
        &mut swapped,
        tree.get_element_by_id("container").unwrap()
    ));
    assert!(
        super::layout_capture_witness(&swapped, &capture, super::flex_witness::has_flex).is_none()
    );
}

#[test]
fn native_flex_css64_witness_traverses_real_nonflex_text_and_bounds() {
    let tree = crate::parse_html_tree(
        "<!doctype html><style>body{display:block}</style><main>text</main>",
    );
    let (_, _, nodes) = witness_nodes(&tree, false);
    assert!(!super::flex_witness::contains_flex(&nodes));
    assert!(!super::flex_witness::unchanged(Some(&nodes), &nodes));
    let main = actual_element(
        &nodes,
        tree.handles()
            .find(|&node| tree.local_name(node) == Some("main"))
            .unwrap(),
    );
    let text = main
        .children
        .iter()
        .find(|node| matches!(node, crate::StyledNode::Text(_)))
        .unwrap();
    // Predicate-only bound with cloned real text records; no capability is made.
    let over_budget = vec![text.clone(); super::GRID_WITNESS_MAX_NODES + 1];
    assert!(!super::flex_witness::contains_flex(&over_budget));
    assert!(super::flex_witness::Witness::from_verified(&over_budget).is_none());
    let children = super::testing::light_children(&tree);
    let provider = |h| children.get(&h).map_or(&[][..], Vec::as_slice);
    let capture = super::capture(&super::LiveTree {
        tree: &tree,
        document: super::testing::DOCUMENT,
        children: &provider,
    })
    .unwrap();
    assert!(
        super::layout_capture_witness(&over_budget, &capture, super::flex_witness::has_flex)
            .is_none()
    );
}

#[test]
fn native_flex_css64_source_syntax_guards_keep_same_input_floating() {
    let source = witness_fixture();
    let cases = [
        ("owner-percent", "#container{width:50%}"),
        ("owner-frame-em", "#container{padding-left:1em}"),
        ("child-writing", "#item0{writing-mode:vertical-rl}"),
        ("owner-float", "#container{float:left}"),
        ("document-flex", "html{display:flex;width:100px}"),
        ("wrap", "#container{flex-wrap:wrap}"),
        ("content-basis", "#item0{flex-basis:content}"),
        ("auto-basis-width", "#item0{flex-basis:auto;width:auto}"),
        ("intrinsic-basis", "#item0{flex-basis:max-content}"),
        ("minimum-calc", "#item0{min-width:calc(0px + 1px)}"),
        ("frame-em", "#item0{margin-left:1em}"),
        ("frame-percent", "#item0{padding:1%}"),
        ("maximum-percent", "#item0{max-width:50%}"),
        ("ratio", "#item0{aspect-ratio:2}"),
        ("order", "#item0{order:1}"),
        ("direction", "#item0{direction:rtl}"),
        ("writing", "#container{writing-mode:vertical-rl}"),
        ("owner-context", "#container{contain:layout}"),
        ("child-context", "#item0{will-change:transform}"),
    ];
    let _recording = record_native_allocations();
    for (name, css) in cases {
        let html = append_css(&source, css, false);
        let tree = crate::parse_html_tree(&html);
        let (floating, _, _) = snapshot(&tree, false);
        let ordinary = take_native_allocations();
        let (qualified, _, _) = snapshot(&tree, true);
        let attempted = take_native_allocations();
        assert_eq!(
            raw_geometry(&floating),
            raw_geometry(&qualified),
            "{name}: {html}"
        );
        assert!(ordinary.is_empty(), "{name}: ordinary path has receipt");
        assert!(
            attempted.is_empty(),
            "{name}: unproved source got receipt: {attempted:#?}"
        );
    }
}

#[test]
fn native_flex_css64_real_leaf_and_nested_source_controls() {
    let source = witness_fixture();
    let empty = "<div id=\"item0\" class=\"item\"></div>";
    let cases = [
        ("text", "<div id=\"item0\" class=\"item\">word</div>", true),
        (
            "inline",
            "<div id=\"item0\" class=\"item\"><span>word</span><br>next</div>",
            true,
        ),
        (
            "block",
            "<div id=\"item0\" class=\"item\"><div>word</div></div>",
            false,
        ),
        (
            "iframe",
            "<iframe id=\"item0\" class=\"item\" width=10 height=10></iframe>",
            false,
        ),
        (
            "direct-text",
            "<div id=\"item0\" class=\"item\"></div>",
            false,
        ),
        (
            "contents",
            "<section class=\"contents\"><div id=\"item0\" class=\"item\"></div></section>",
            false,
        ),
        (
            "form",
            "<input id=\"item0\" class=\"item\" value=word>",
            false,
        ),
        (
            "atomic",
            "<div id=\"item0\" class=\"item\"><span class=\"atom\">word</span></div>",
            false,
        ),
        ("flex", "<div id=\"item0\" class=\"item\"></div>", false),
    ];
    assert!(source.contains(empty));
    let _recording = record_native_allocations();
    for (name, replacement, admitted) in cases {
        let replaced = source.replacen(empty, replacement, 1);
        let html = match name {
            "direct-text" => {
                replaced.replacen("<div id=\"container\">", "<div id=\"container\">word", 1)
            }
            "contents" => append_css(&replaced, ".contents{display:contents}", false),
            "atomic" => append_css(
                &replaced,
                ".atom{display:inline-block;width:10px;height:10px}",
                false,
            ),
            "flex" => append_css(&replaced, "#item0{display:flex}", false),
            _ => replaced,
        };
        let tree = crate::parse_html_tree(&html);
        let (floating, _, _) = snapshot(&tree, false);
        take_native_allocations();
        let (qualified, _, _) = snapshot(&tree, true);
        let records = take_native_allocations();
        if admitted {
            assert!(!records.is_empty(), "{name}: genuine leaf was not admitted");
        } else {
            assert!(records.is_empty(), "{name}: non-leaf got receipt");
            assert_eq!(
                raw_geometry(&floating),
                raw_geometry(&qualified),
                "{name}: {html}"
            );
        }
    }
}

#[test]
fn native_flex_css64_public_snapshot_wrappers_keep_floating_default() {
    let tree = crate::parse_html_tree(&witness_fixture());
    let (_, _, styled) = witness_nodes(&tree, true);
    let children = super::testing::light_children(&tree);
    let provider = |h| children.get(&h).map_or(&[][..], Vec::as_slice);
    let live_tree = super::LiveTree {
        tree: &tree,
        document: super::testing::DOCUMENT,
        children: &provider,
    };
    let capture = super::capture(&live_tree).unwrap();
    let fonts = crate::FontRegistry::new();
    let images = crate::ImageCtx::none();
    let inputs = crate::layout_snapshot::SnapshotInputs {
        width: 800.0,
        height: 600.0,
        fonts: &fonts,
        images: &images,
    };
    let mut diagnostics = crate::Diagnostics::default();
    let options = crate::layout_snapshot::NativeTextOptions {
        original_text: &[],
        svg_viewports: &[],
        layout_scale: 1.0,
    };
    let _recording = record_native_allocations();
    let svg = crate::layout_snapshot::snapshot_html_styled_tree_with_svg_viewports(
        &styled,
        &capture.identities,
        &[],
        1.0,
        &inputs,
        &mut diagnostics,
    )
    .unwrap();
    let native = crate::layout_snapshot::snapshot_html_styled_tree_with_native_text(
        &styled,
        &capture.identities,
        &options,
        &inputs,
        &mut diagnostics,
    )
    .unwrap();
    let plain = crate::layout_snapshot::snapshot_styled_tree(
        &styled,
        &capture.identities,
        &inputs,
        &mut diagnostics,
    )
    .unwrap();
    assert!(!svg.fragments().is_empty());
    assert!(!native.fragments().is_empty());
    assert!(!plain.fragments().is_empty());
    assert!(take_native_allocations().is_empty());
}
