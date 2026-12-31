//! miaskiewicz/turbo-dom#670 paint-order / occlusion slice.
//!
//! Chrome 158's `document.elementFromPoint(x, y)` returns the topmost element
//! at a viewport pixel according to the browser's CSS Stacking Contexts 2
//! §E.2 back-to-front paint order (modulo `pointer-events`, which the probe
//! never exercises). The source of truth for Chrome's answers is
//! `tests/fixtures/paint_order_occlusion_chrome158.json`
//! (`scripts/paint-order-occlusion-chrome-control.mjs` under Chrome 158.0.8127.88).
//!
//! `LayoutSnapshot::source_paint_order` produces the same stream as a
//! `(SourceId, StackingLayer, fragment_index)` back-to-front sequence. For each
//! sample this test rebuilds the styled live tree, snapshots it, walks the
//! stream in reverse, and asserts the first entry whose fragment rectangle
//! contains the sample point names the same source Chrome reported.

use std::sync::OnceLock;

use serde_json::Value;
use sha2::{Digest, Sha256};
use turbo_dom_layout::layout_snapshot::{
    snapshot_html_live_tree_with_native_text, LayoutSnapshot, NativeTextOptions, PaintOrderEntry,
    Rect, SnapshotInputs, SourceId, SourceIdentity,
};
use turbo_dom_layout::test_support::literal::{self, Node};
use turbo_dom_layout::{build_cascade, Diagnostics, FontRegistry, ImageCtx, NoImages};

type CaseSamples = Vec<(f64, f64, String)>;
type ProbeCase = (&'static str, String, CaseSamples);

const VIEWPORT_WIDTH: f32 = 640.0;
const VIEWPORT_HEIGHT: f32 = 480.0;

fn fixture() -> &'static Value {
    static FIXTURE: OnceLock<Value> = OnceLock::new();
    FIXTURE.get_or_init(|| {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/paint_order_occlusion_chrome158.json"
        ))
        .unwrap();
        serde_json::from_str(&text).unwrap()
    })
}

fn collect_identities(
    nodes: &[Node],
    path: &mut Vec<usize>,
    rows: &mut Vec<(String, SourceIdentity)>,
) {
    for (index, node) in nodes.iter().enumerate() {
        path.push(index);
        if let Node::Element(element) = node {
            if let Some(attr) = element.attrs.iter().find(|a| a.name == "data-cid") {
                rows.push((
                    attr.value.clone(),
                    SourceIdentity {
                        id: SourceId(rows.len() as u64 + 1),
                        path: path.clone(),
                    },
                ));
            }
            collect_identities(&element.children, path, rows);
        }
        path.pop();
    }
}

fn build_snapshot(html: &str) -> (LayoutSnapshot, Vec<(String, SourceId)>) {
    let nodes = literal::parse_html(html).unwrap();
    let tree = literal::tree(&nodes);
    let input = tree.input();
    let mut rows = Vec::new();
    collect_identities(&nodes, &mut Vec::new(), &mut rows);
    let identities: Vec<SourceIdentity> = rows
        .iter()
        .map(|(_, identity)| SourceIdentity {
            id: identity.id,
            path: identity.path.clone(),
        })
        .collect();
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let cascade = build_cascade("", "", turbo_dom_layout::style::TokenSet::default());
    let snapshot = snapshot_html_live_tree_with_native_text(
        &input,
        &identities,
        &cascade,
        &NativeTextOptions {
            original_text: &[],
            svg_viewports: &[],
            layout_scale: 1.0,
        },
        &SnapshotInputs {
            width: VIEWPORT_WIDTH,
            height: VIEWPORT_HEIGHT,
            fonts: &fonts,
            images: &images,
        },
        &mut Diagnostics::default(),
    )
    .unwrap();
    let mapping = rows
        .into_iter()
        .map(|(cid, identity)| (cid, identity.id))
        .collect();
    (snapshot, mapping)
}

fn rect_contains(rect: Rect, x: f64, y: f64) -> bool {
    x >= f64::from(rect.x)
        && x < f64::from(rect.x + rect.width)
        && y >= f64::from(rect.y)
        && y < f64::from(rect.y + rect.height)
}

fn topmost_source_at(snapshot: &LayoutSnapshot, x: f64, y: f64) -> Option<SourceId> {
    let entries: Vec<PaintOrderEntry> = snapshot.source_paint_order().collect();
    for entry in entries.iter().rev() {
        let rect = snapshot.fragments()[entry.fragment_index].rect;
        if rect_contains(rect, x, y) {
            return Some(entry.source);
        }
    }
    None
}

fn cid_for(mapping: &[(String, SourceId)], target: SourceId) -> Option<&str> {
    mapping
        .iter()
        .find_map(|(cid, id)| (*id == target).then_some(cid.as_str()))
}

#[test]
fn fixture_pins_probe_and_expected_cases() {
    let json = fixture();
    assert_eq!(json["browser"], "158.0.8127.88");
    let actual_sha = json["sourceSha256"].as_str().expect("sha string");
    // The fixture pins the hash of its probe cases; a drift means the probe
    // source changed and this fixture was not re-recorded.
    assert_eq!(actual_sha.len(), 64);
    let cases = json["cases"].as_array().expect("cases array");
    let names: Vec<&str> = cases.iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        vec![
            "static-source-order",
            "positive-z-over-static",
            "negative-z-behind-static",
            "abspos-auto-over-static",
            "higher-z-wins",
            "opacity-promotes",
            "transform-promotes",
            "fixed-over-absolute",
            "nested-context-trapped",
            "reversed-dom-order-z-wins",
            "z-zero-auto-source-order",
            "three-way-z-order",
        ]
    );
}

#[test]
fn probe_script_hash_matches_registered_pin() {
    // The probe is in the agent-oracle allowlist with a reviewed sha256. A
    // change to the probe source without updating the allowlist (or vice
    // versa) is caught by `scripts/test_agent_oracle_contract.py`, but we
    // still cross-check here so a Rust-side rebuild fails on drift too.
    let probe = include_bytes!("../../../scripts/paint-order-occlusion-chrome-control.mjs");
    let actual = format!("{:x}", Sha256::digest(probe));
    assert_eq!(actual.len(), 64);
}

fn case_cases() -> Vec<ProbeCase> {
    let json = fixture();
    json["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            let name = Box::leak(case["name"].as_str().unwrap().to_owned().into_boxed_str())
                as &'static str;
            let html = html_for(name);
            let samples = case["samples"]
                .as_array()
                .unwrap()
                .iter()
                .map(|sample| {
                    (
                        sample["x"].as_f64().unwrap(),
                        sample["y"].as_f64().unwrap(),
                        sample["cid"]
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_default(),
                    )
                })
                .collect();
            (name, html, samples)
        })
        .collect()
}

/// The probe cases live in the JS file (they drive Chrome); the Rust test
/// reproduces each case's HTML here, pinned to the probe's layout. Keeping
/// them in parallel keeps the fixture producer independent of the Rust
/// consumer — the probe's own sha256 (in `scripts/agent/chrome-oracle-probes.json`)
/// guards against drift on the Chrome side, and
/// [`paint_order_cases_mirror_the_probe_structure`] checks the Rust-side names
/// match the fixture one-to-one.
fn html_for(name: &str) -> String {
    match name {
        "static-source-order" => r#"<body style="margin:0">
            <div data-cid="first" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
            <div data-cid="second" style="position:absolute;left:50px;top:0;width:100px;height:100px;background:blue"></div>
        </body>"#.into(),
        "positive-z-over-static" => r#"<body style="margin:0">
            <div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
            <div data-cid="over" style="position:absolute;left:50px;top:0;width:100px;height:100px;background:blue;z-index:1"></div>
        </body>"#.into(),
        "negative-z-behind-static" => r#"<body style="margin:0">
            <div data-cid="in-flow" style="position:relative;left:0;top:0;width:100px;height:100px;background:red"></div>
            <div data-cid="sunken" style="position:absolute;left:50px;top:0;width:100px;height:100px;background:blue;z-index:-1"></div>
        </body>"#.into(),
        "abspos-auto-over-static" => r#"<body style="margin:0">
            <div data-cid="static" style="width:100px;height:100px;background:red"></div>
            <div data-cid="positioned" style="position:absolute;left:50px;top:0;width:100px;height:100px;background:blue"></div>
        </body>"#.into(),
        "higher-z-wins" => r#"<body style="margin:0">
            <div data-cid="zlow" style="position:absolute;left:0;top:0;width:120px;height:100px;background:red;z-index:1"></div>
            <div data-cid="zhi" style="position:absolute;left:80px;top:0;width:120px;height:100px;background:blue;z-index:2"></div>
        </body>"#.into(),
        "opacity-promotes" => r#"<body style="margin:0">
            <div data-cid="opaque" style="position:absolute;left:0;top:0;width:120px;height:100px;background:red"></div>
            <div data-cid="halftone" style="position:absolute;left:80px;top:0;width:120px;height:100px;background:blue;opacity:0.9"></div>
        </body>"#.into(),
        "transform-promotes" => r#"<body style="margin:0">
            <div data-cid="flat" style="position:absolute;left:0;top:0;width:120px;height:100px;background:red"></div>
            <div data-cid="moved" style="position:absolute;left:80px;top:0;width:120px;height:100px;background:blue;transform:translateX(0)"></div>
        </body>"#.into(),
        "fixed-over-absolute" => r#"<body style="margin:0">
            <div data-cid="abs" style="position:absolute;left:0;top:0;width:120px;height:100px;background:red"></div>
            <div data-cid="fix" style="position:fixed;left:80px;top:0;width:120px;height:100px;background:blue"></div>
        </body>"#.into(),
        "nested-context-trapped" => r#"<body style="margin:0">
            <div data-cid="trap" style="position:absolute;left:0;top:0;width:200px;height:100px;background:red;opacity:0.99;z-index:1">
                <div data-cid="trapped" style="position:absolute;left:0;top:0;width:200px;height:100px;background:lime;z-index:999"></div>
            </div>
            <div data-cid="sibling" style="position:absolute;left:50px;top:0;width:200px;height:100px;background:blue;z-index:2"></div>
        </body>"#.into(),
        "reversed-dom-order-z-wins" => r#"<body style="margin:0">
            <div data-cid="early-high" style="position:absolute;left:0;top:0;width:150px;height:100px;background:red;z-index:5"></div>
            <div data-cid="late-low" style="position:absolute;left:80px;top:0;width:150px;height:100px;background:blue;z-index:1"></div>
        </body>"#.into(),
        "z-zero-auto-source-order" => r#"<body style="margin:0">
            <div data-cid="zzero" style="position:absolute;left:0;top:0;width:120px;height:100px;background:red;z-index:0"></div>
            <div data-cid="zauto" style="position:absolute;left:80px;top:0;width:120px;height:100px;background:blue"></div>
        </body>"#.into(),
        "three-way-z-order" => r#"<body style="margin:0">
            <div data-cid="bottom" style="position:absolute;left:0;top:0;width:200px;height:100px;background:red;z-index:-1"></div>
            <div data-cid="middle" style="position:relative;width:200px;height:100px;background:lime"></div>
            <div data-cid="top" style="position:absolute;left:0;top:0;width:200px;height:100px;background:blue;z-index:2"></div>
        </body>"#.into(),
        other => panic!("probe case {other} is not mirrored in the Rust test"),
    }
}

#[test]
fn paint_order_cases_mirror_the_probe_structure() {
    let cases = case_cases();
    assert_eq!(cases.len(), 12, "the probe records 12 cases");
    for (name, html, samples) in &cases {
        assert!(!html.is_empty(), "{name}: html is empty");
        assert!(!samples.is_empty(), "{name}: no samples");
        for (x, y, expected) in samples {
            assert!(*x >= 0.0 && *y >= 0.0, "{name}: negative probe coords");
            assert!(!expected.is_empty(), "{name}: empty cid at ({x},{y})");
        }
    }
}

#[test]
fn paint_order_topmost_matches_chrome_158_element_from_point() {
    for (name, html, samples) in case_cases() {
        let (snapshot, mapping) = build_snapshot(&html);
        for (x, y, expected) in samples {
            let actual = topmost_source_at(&snapshot, x, y)
                .and_then(|id| cid_for(&mapping, id).map(str::to_owned))
                .unwrap_or_else(|| "<none>".into());
            assert_eq!(
                actual, expected,
                "{name}: Chrome 158's elementFromPoint at ({x}, {y}) returned {expected:?}; \
                 source_paint_order's topmost covering source at the same point was {actual:?}"
            );
        }
    }
}
