//! Replay the Chrome 158 generated-content fixture through
//! [`LayoutSnapshot::generated_fragment_origin`] and pin what the engine can and
//! cannot (yet) attribute back to a source element (miaskiewicz/turbo-dom#670).
//!
//! The fixture `tests/fixtures/generated_origin_chrome158.json` is captured by
//! `scripts/generated-fragment-origin-chrome-control.mjs` from a local Chrome 158
//! build (version 158.0.8127.88 of Google Chrome for Testing). Each row names a
//! self-contained case, the pseudos Chrome rendered on every element with a
//! `data-sid`, and the `getComputedStyle` content observed for them.
//!
//! The assertions are bounded by what the engine admits today:
//! * `::marker` fragments MUST resolve through `generated_fragment_origin` to
//!   the `SourceId` Chrome named, and the result MUST match the value
//!   `LayoutSnapshot::list_marker_owner` reports for the same fragment.
//! * `::before`/`::after` are not yet emitted, so no fragment may report a
//!   generated origin for them. We still assert that Chrome actually produced a
//!   pseudo, so the fixture itself stays load-bearing: a later wave that
//!   implements `::before`/`::after` will flip these cases to admission.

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
    fn visit(nodes: &[StyledNode], path: &mut Vec<usize>, out: &mut Vec<SourceIdentity>) {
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
fn chrome158_generated_origin_matches_layout_snapshot() {
    let raw = include_str!("fixtures/generated_origin_chrome158.json");
    let fixture: serde_json::Value = serde_json::from_str(raw).unwrap();
    assert_eq!(
        fixture["browser"].as_str().unwrap(),
        "158.0.8127.88",
        "fixture must be from Chrome 158.0.8127.88"
    );
    let collector_hash = fixture["collectorSha256"].as_str().unwrap();
    let collector_bytes =
        include_str!("../../../scripts/generated-fragment-origin-chrome-control.mjs");
    assert_eq!(
        collector_hash,
        &format!("{:x}", Sha256::digest(collector_bytes.as_bytes())),
        "collector script sha must match"
    );

    let cases_payload = serde_json::to_string(&fixture["cases"]).unwrap();
    // The collector hashes `JSON.stringify(cases)` on the same `{id, html}`
    // list it writes to the fixture. We assert the fixture is self-consistent.
    assert_eq!(
        fixture["casesSha256"].as_str().unwrap(),
        format!("{:x}", Sha256::digest(cases_payload.as_bytes())),
        "casesSha256 must verify cases payload in fixture"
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

        let generated: Vec<(usize, SourceId)> = snapshot
            .fragments()
            .iter()
            .filter_map(|fragment| {
                snapshot
                    .generated_fragment_origin(fragment.index)
                    .map(|owner| (fragment.index, owner))
            })
            .collect();

        // Property 1: every generated-origin entry agrees with list_marker_owner,
        // since the engine admits only `::marker` fragments in this family today.
        for (index, owner) in &generated {
            assert_eq!(
                snapshot.list_marker_owner(*index),
                Some(*owner),
                "{case_id}: generated_fragment_origin({index}) = {owner:?} must mirror \
                 list_marker_owner on today's admission",
            );
        }

        // Partition Chrome's pseudos by kind.
        let (mut markers, mut other_pseudos) = (Vec::new(), Vec::new());
        for pseudo in row["pseudos"].as_array().unwrap() {
            let sid = SourceId(pseudo["sid"].as_u64().unwrap());
            let kind = pseudo["kind"].as_str().unwrap();
            if kind == "marker" {
                markers.push(sid);
            } else {
                other_pseudos.push((sid, kind.to_owned()));
            }
        }

        // Property 2: every list item Chrome emitted a `::marker` for is named
        // as the owner of AT LEAST ONE generated-origin fragment in our layout.
        for owner in &markers {
            let count = generated
                .iter()
                .filter(|(_, candidate)| candidate == owner)
                .count();
            assert!(
                count >= 1,
                "{case_id}: expected at least one generated-origin fragment for \
                 marker owner {owner:?}, got {count} (map: {generated:?})",
            );
        }

        // Property 3: no generated-origin fragment may blame an element for a
        // pseudo Chrome did not render. A sid in Chrome's `::marker` list is
        // the only legal owner of a generated fragment while `::before` /
        // `::after` are unimplemented.
        for (_, owner) in &generated {
            assert!(
                markers.contains(owner),
                "{case_id}: generated-origin owner {owner:?} is not among Chrome's \
                 ::marker owners {markers:?}",
            );
        }

        // Property 4: the fixture must actually exercise non-marker pseudos
        // somewhere, so this test blocks a silent regression where Chrome stops
        // reporting ::before/::after. We check case ids that must contain them.
        if [
            "before-only",
            "after-only",
            "before-and-after",
            "content-attr",
        ]
        .contains(&case_id)
        {
            assert!(
                !other_pseudos.is_empty(),
                "{case_id}: fixture should contain ::before/::after pseudos",
            );
            // The engine does not emit them; no generated origin should have
            // been invented for their intended owner either.
            for (sid, kind) in &other_pseudos {
                let invented = generated.iter().any(|(_, owner)| owner == sid);
                assert!(
                    !invented,
                    "{case_id}: engine must not invent an origin for ::{kind} on \
                     {sid:?} until the admission expands",
                );
            }
        }
    }
}

#[test]
fn generated_fragment_origin_returns_none_for_unknown_indices() {
    // The simplest sanity assertion: an out-of-range fragment index resolves
    // to None instead of panicking.
    let tree = parse_html_tree("<!doctype html><html><body><p>hello</p></body></html>");
    let styled = styled_body(&tree);
    let identities = collect_identities(&styled);
    let snapshot = snapshot_of(
        "<!doctype html><html><body><p>hello</p></body></html>",
        &identities,
    );
    assert!(snapshot.generated_fragment_origin(usize::MAX).is_none());
    assert!(snapshot.generated_fragment_origin(0).is_none());
}
