//! Replay the Chrome 158 Tab traversal fixture through
//! [`LayoutSnapshot::tab_order`] and assert the two walkers agree
//! byte-for-byte (miaskiewicz/turbo-dom#670).
//!
//! The fixture `tests/fixtures/tabindex_order_chrome158.json` is captured by
//! `scripts/tabindex-order-chrome-control.mjs` from a local Chrome 158 build
//! (version 158.0.8127.88 of Google Chrome for Testing). Each row names a
//! self-contained case and the sequence of `data-sid` values the Tab key
//! visits in that document. The Rust snapshot computes the same order from
//! the styled forest alone; we assert the two vectors match exactly.
//!
//! The fixture's `collectorSha256` is the probe source's sha256. We verify
//! it here so a reviewer-approved probe is the only way to update the
//! fixture (the test will fail if either the probe or the fixture drifts
//! independently).

use sha2::{Digest, Sha256};
use turbo_dom_layout::layout_snapshot::{
    snapshot_live_tree, LayoutSnapshot, SnapshotInputs, SourceId, SourceIdentity,
};
use turbo_dom_layout::style::TokenSet;
use turbo_dom_layout::turbo_dom::Tree;
use turbo_dom_layout::{
    build_cascade, parse_html_tree, Diagnostics, FontRegistry, ImageCtx, NoImages, Roots,
    StyleInput, StyledElement, StyledNode, TreeView,
};

fn sid_of(element: &StyledElement) -> Option<SourceId> {
    element
        .attrs
        .iter()
        .find(|attr| attr.name.eq_ignore_ascii_case("data-sid"))
        .and_then(|attr| attr.value.trim().parse::<u64>().ok())
        .map(SourceId)
}

fn collect_identities(styled: &[StyledNode]) -> Vec<SourceIdentity> {
    fn visit(
        nodes: &[StyledNode],
        path: &mut Vec<usize>,
        out: &mut Vec<SourceIdentity>,
    ) {
        for (index, node) in nodes.iter().enumerate() {
            path.push(index);
            if let StyledNode::Element(element) = node {
                if let Some(id) = sid_of(element) {
                    out.push(SourceIdentity {
                        id,
                        path: path.clone(),
                    });
                }
                visit(&element.children, path, out);
            }
            path.pop();
        }
    }
    let mut out = Vec::new();
    visit(styled, &mut Vec::new(), &mut out);
    out
}

fn styled_body(tree: &Tree) -> Vec<StyledNode> {
    let view = TreeView::new(tree).markers(&|_: &str| None);
    turbo_dom_layout::style_input(
        &StyleInput {
            view,
            roots: Roots::Document,
        },
        &build_cascade("", "", TokenSet::default()),
        &turbo_dom_layout::StyleOptions::default(),
    )
}

fn snapshot_of(document: &str, identities: &[SourceIdentity]) -> LayoutSnapshot {
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let tree = parse_html_tree(document);
    snapshot_live_tree(
        &StyleInput {
            view: TreeView::new(&tree).markers(&|_: &str| None),
            roots: Roots::Document,
        },
        identities,
        &build_cascade("", "", TokenSet::default()),
        &SnapshotInputs {
            width: 1024.0,
            height: 768.0,
            fonts: &fonts,
            images: &images,
        },
        &mut Diagnostics::default(),
    )
    .expect("snapshot_live_tree")
}

#[test]
fn chrome158_tabindex_order_matches_layout_snapshot() {
    let raw = include_str!("fixtures/tabindex_order_chrome158.json");
    let fixture: serde_json::Value = serde_json::from_str(raw).unwrap();
    assert_eq!(
        fixture["browser"].as_str().unwrap(),
        "158.0.8127.88",
        "fixture must be from Chrome 158.0.8127.88",
    );
    let collector_hash = fixture["collectorSha256"].as_str().unwrap();
    let collector_bytes =
        include_str!("../../../scripts/tabindex-order-chrome-control.mjs");
    assert_eq!(
        collector_hash,
        &format!("{:x}", Sha256::digest(collector_bytes.as_bytes())),
        "collector script sha must match",
    );
    let cases_payload = serde_json::to_string(&fixture["cases"]).unwrap();
    assert_eq!(
        fixture["casesSha256"].as_str().unwrap(),
        format!("{:x}", Sha256::digest(cases_payload.as_bytes())),
        "casesSha256 must verify cases payload in fixture",
    );

    let cases: Vec<(String, String)> = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            (
                case["id"].as_str().unwrap().to_owned(),
                case["html"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(cases.len(), 12, "expected 12 Chrome 158 cases in fixture");

    for row in fixture["rows"].as_array().unwrap() {
        let case_id = row["id"].as_str().unwrap();
        let html = &cases
            .iter()
            .find(|(id, _)| id == case_id)
            .unwrap_or_else(|| panic!("case {case_id} missing from fixture.cases"))
            .1;
        let document = format!("<!doctype html><html><body>{html}</body></html>");
        let tree = parse_html_tree(&document);
        let styled = styled_body(&tree);
        let identities = collect_identities(&styled);
        let snapshot = snapshot_of(&document, &identities);

        let observed: Vec<u64> = snapshot
            .tab_order()
            .iter()
            .map(|SourceId(id)| *id)
            .collect();
        let expected: Vec<u64> = row["sids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap())
            .collect();
        assert_eq!(
            observed, expected,
            "{case_id}: LayoutSnapshot::tab_order() must match Chrome's Tab traversal",
        );
    }
}

#[test]
fn next_focusable_and_prev_focusable_wrap_around_tab_order() {
    // A small self-contained case (same sequence as the fixture's
    // "naturally-focusable-mix") verifies the public wrap-around APIs.
    let html = r##"<a data-sid="1" href="#">link</a><button data-sid="2">btn</button><input data-sid="3"><select data-sid="4"><option>o</option></select><textarea data-sid="5"></textarea>"##;
    let document = format!("<!doctype html><html><body>{html}</body></html>");
    let tree = parse_html_tree(&document);
    let styled = styled_body(&tree);
    let identities = collect_identities(&styled);
    let snapshot = snapshot_of(&document, &identities);

    assert_eq!(
        snapshot.tab_order(),
        &[
            SourceId(1),
            SourceId(2),
            SourceId(3),
            SourceId(4),
            SourceId(5),
        ],
    );
    assert_eq!(snapshot.next_focusable(SourceId(1)), Some(SourceId(2)));
    assert_eq!(snapshot.next_focusable(SourceId(5)), Some(SourceId(1)));
    assert_eq!(snapshot.prev_focusable(SourceId(1)), Some(SourceId(5)));
    assert_eq!(snapshot.prev_focusable(SourceId(3)), Some(SourceId(2)));
    // Unknown sid returns None.
    assert_eq!(snapshot.next_focusable(SourceId(999)), None);
    assert_eq!(snapshot.prev_focusable(SourceId(999)), None);
}
