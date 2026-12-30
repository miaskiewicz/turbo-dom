//! miaskiewicz/turbo-dom#670 occludes slice.
//!
//! Chrome 158's hit-test stack at a pixel (`document.elementsFromPoint`)
//! lists every element that visually covers the point, topmost first,
//! modulo `pointer-events: none` siblings (already filtered) and a
//! sibling's own `border-radius` bite. For each probe case
//! (`scripts/occludes-chrome-control.mjs`, captured in
//! `tests/fixtures/occludes_chrome158.json`) Chrome records the stack at
//! the hit's rect center and the probe layers one extra filter
//! (`opacity > 0.999`) to match the Rust-side contract, yielding
//! `expected_cids` in back-to-front paint order.
//!
//! `LayoutSnapshot::occludes(hit)` reproduces that same list by walking
//! the native paint stream after `hit`, keeping only candidates whose
//! native hit transform inverse-maps the hit's center into their rect,
//! whose captured opacity is strictly greater than `0.999`, whose
//! `pointer-events` is not `none`, and whose own `border-radius` does
//! not bite into the point.

use std::sync::OnceLock;

use serde_json::Value;
use sha2::{Digest, Sha256};
use turbo_dom_layout::layout_snapshot::{
    snapshot_html_live_tree_with_native_text, LayoutSnapshot, NativeTextOptions, SnapshotInputs,
    SourceId, SourceIdentity,
};
use turbo_dom_layout::test_support::literal::{self, Node};
use turbo_dom_layout::{build_cascade, Diagnostics, FontRegistry, ImageCtx, NoImages};

type CaseExpectation = (String, Vec<String>);
type ProbeCase = (&'static str, String, String, Vec<String>);

const VIEWPORT_WIDTH: f32 = 640.0;
const VIEWPORT_HEIGHT: f32 = 480.0;

fn fixture() -> &'static Value {
    static FIXTURE: OnceLock<Value> = OnceLock::new();
    FIXTURE.get_or_init(|| {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/occludes_chrome158.json"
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

fn html_for(name: &str) -> String {
    match name {
        "z-two-opaque-above" => r#"<body style="margin:0">
            <div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
            <div data-cid="over" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:2"></div>
        </body>"#.into(),
        "z-one-opaque-above" => r#"<body style="margin:0">
            <div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
            <div data-cid="over" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:1"></div>
        </body>"#.into(),
        "opacity-half-not-occluding" => r#"<body style="margin:0">
            <div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
            <div data-cid="over" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:1;opacity:0.5"></div>
        </body>"#.into(),
        "opacity-one-occludes" => r#"<body style="margin:0">
            <div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
            <div data-cid="over" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:1;opacity:1"></div>
        </body>"#.into(),
        "opacity-just-above-threshold" => r#"<body style="margin:0">
            <div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
            <div data-cid="over" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:1;opacity:0.9995"></div>
        </body>"#.into(),
        "opacity-at-threshold-not-occluding" => r#"<body style="margin:0">
            <div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
            <div data-cid="over" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:1;opacity:0.999"></div>
        </body>"#.into(),
        "pointer-events-none-not-occluding" => r#"<body style="margin:0">
            <div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
            <div data-cid="over" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:1;pointer-events:none"></div>
        </body>"#.into(),
        "radius-fits-center" => r#"<body style="margin:0">
            <div data-cid="under" style="position:absolute;left:0;top:0;width:40px;height:40px;background:red"></div>
            <div data-cid="over" style="position:absolute;left:0;top:0;width:40px;height:40px;background:blue;z-index:1;border-radius:50%"></div>
        </body>"#.into(),
        "radius-bite-corner-not-occluding" => r#"<body style="margin:0">
            <div data-cid="under" style="position:absolute;left:0;top:0;width:40px;height:40px;background:red"></div>
            <div data-cid="over" style="position:absolute;left:0;top:0;width:200px;height:200px;background:blue;z-index:1;border-radius:50%"></div>
        </body>"#.into(),
        "two-opaque-stacked-above" => r#"<body style="margin:0">
            <div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
            <div data-cid="mid" style="position:absolute;left:0;top:0;width:100px;height:100px;background:lime;z-index:1"></div>
            <div data-cid="top" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:2"></div>
        </body>"#.into(),
        "above-but-non-covering" => r#"<body style="margin:0">
            <div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
            <div data-cid="over" style="position:absolute;left:120px;top:0;width:100px;height:100px;background:blue;z-index:5"></div>
        </body>"#.into(),
        "negative-z-below-hit" => r#"<body style="margin:0">
            <div data-cid="under" style="position:relative;left:0;top:0;width:100px;height:100px;background:red"></div>
            <div data-cid="sunken" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:-1"></div>
        </body>"#.into(),
        other => panic!("probe case {other} is not mirrored in the Rust test"),
    }
}

fn probe_cases() -> Vec<ProbeCase> {
    let json = fixture();
    json["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            let name = Box::leak(case["name"].as_str().unwrap().to_owned().into_boxed_str())
                as &'static str;
            let hit_cid = case["hit_cid"].as_str().unwrap().to_owned();
            let expected: Vec<String> = case["expected_cids"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect();
            (name, html_for(name), hit_cid, expected)
        })
        .collect()
}

fn id_for(mapping: &[(String, SourceId)], cid: &str) -> SourceId {
    mapping
        .iter()
        .find_map(|(key, id)| (key == cid).then_some(*id))
        .unwrap_or_else(|| panic!("no source captured for data-cid={cid:?}"))
}

fn cid_for(mapping: &[(String, SourceId)], id: SourceId) -> String {
    mapping
        .iter()
        .find_map(|(cid, mapped)| (*mapped == id).then(|| cid.clone()))
        .unwrap_or_else(|| format!("<unmapped {id:?}>"))
}

#[test]
fn fixture_pins_probe_browser_and_case_names() {
    let json = fixture();
    assert_eq!(json["browser"], "158.0.8127.88");
    let sha = json["sourceSha256"].as_str().expect("sha string");
    assert_eq!(sha.len(), 64);
    let names: Vec<&str> = json["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        vec![
            "z-two-opaque-above",
            "z-one-opaque-above",
            "opacity-half-not-occluding",
            "opacity-one-occludes",
            "opacity-just-above-threshold",
            "opacity-at-threshold-not-occluding",
            "pointer-events-none-not-occluding",
            "radius-fits-center",
            "radius-bite-corner-not-occluding",
            "two-opaque-stacked-above",
            "above-but-non-covering",
            "negative-z-below-hit",
        ]
    );
}

#[test]
fn probe_script_hash_is_64_hex_digits() {
    let probe = include_bytes!("../../../scripts/occludes-chrome-control.mjs");
    let hash = format!("{:x}", Sha256::digest(probe));
    assert_eq!(hash.len(), 64);
}

#[test]
fn occludes_mirrors_chrome_158_hit_stack_with_opacity_gate() {
    let mut cases: Vec<(&'static str, CaseExpectation)> = Vec::new();
    for (name, html, hit_cid, expected) in probe_cases() {
        let (snapshot, mapping) = build_snapshot(&html);
        let hit = id_for(&mapping, &hit_cid);
        let occluders = snapshot.occludes(hit);
        let actual: Vec<String> = occluders
            .iter()
            .map(|id| cid_for(&mapping, *id))
            .collect();
        assert_eq!(
            actual, expected,
            "{name}: Chrome 158's filtered elementsFromPoint stack above {hit_cid:?} was \
             {expected:?}; LayoutSnapshot::occludes returned {actual:?}"
        );
        cases.push((name, (hit_cid, expected)));
    }
    assert_eq!(cases.len(), 12, "the probe records 12 cases");
}

#[test]
fn occludes_on_an_unknown_source_is_empty() {
    let (snapshot, _) = build_snapshot(
        r#"<body style="margin:0"><div data-cid="only" style="position:absolute;width:10px;height:10px;background:red"></div></body>"#,
    );
    assert!(snapshot.occludes(SourceId(u64::MAX)).is_empty());
}
