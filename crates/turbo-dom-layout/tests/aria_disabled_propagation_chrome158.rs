//! Replay Chrome 158's `aria-disabled` propagation fixture through
//! [`LayoutSnapshot::aria_disabled_from`] to pin per-element effective
//! `aria-disabled` evidence. The fixture is captured by
//! `scripts/aria-disabled-propagation-chrome-control.mjs` from a local Chrome
//! 158 build and signed with the collector source SHA-256. Each `data-sid`
//! element carries both the DOM-derived observation (what the Rust walk
//! must match) and Chrome's `getFullAXTree` observation so the two
//! viewpoints stay side by side in the stored fixture.

use sha2::{Digest, Sha256};
use turbo_dom_layout::layout_snapshot::{
    snapshot_live_tree, AriaDisabled, SnapshotInputs, SourceId, SourceIdentity,
};
use turbo_dom_layout::style::TokenSet;
use turbo_dom_layout::turbo_dom::Tree;
use turbo_dom_layout::{
    build_cascade, parse_html_tree, Diagnostics, FontRegistry, ImageCtx, NoImages, Roots,
    StyleInput, StyledElement, StyledNode, TreeView,
};

fn collect_identities(styled: &[StyledNode]) -> (Vec<SourceIdentity>, Vec<SourceId>) {
    fn visit(
        nodes: &[StyledNode],
        path: &mut Vec<usize>,
        out: &mut Vec<SourceIdentity>,
        order: &mut Vec<SourceId>,
    ) {
        for (index, node) in nodes.iter().enumerate() {
            path.push(index);
            if let StyledNode::Element(element) = node {
                if let Some(sid) = sid_of(element) {
                    out.push(SourceIdentity {
                        id: sid,
                        path: path.clone(),
                    });
                    order.push(sid);
                }
                visit(&element.children, path, out, order);
            }
            path.pop();
        }
    }
    let mut ids = Vec::new();
    let mut order = Vec::new();
    visit(styled, &mut Vec::new(), &mut ids, &mut order);
    (ids, order)
}

fn sid_of(element: &StyledElement) -> Option<SourceId> {
    element
        .attrs
        .iter()
        .find(|attr| attr.name.eq_ignore_ascii_case("data-sid"))
        .and_then(|attr| attr.value.trim().parse::<u64>().ok())
        .map(SourceId)
}

#[test]
fn chrome158_aria_disabled_matches_layout_snapshot() {
    let raw = include_str!("fixtures/aria_disabled_chrome158.json");
    let fixture: serde_json::Value = serde_json::from_str(raw).unwrap();
    assert_eq!(
        fixture["browser"].as_str().unwrap(),
        "158.0.8127.88",
        "fixture must be from Chrome 158.0.8127.88"
    );
    let collector_hash = fixture["collectorSha256"].as_str().unwrap();
    let collector_bytes =
        include_str!("../../../scripts/aria-disabled-propagation-chrome-control.mjs");
    assert_eq!(
        collector_hash,
        &format!("{:x}", Sha256::digest(collector_bytes.as_bytes())),
        "collector script sha must match"
    );

    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let mut cases_seen = 0;
    for row in fixture["rows"].as_array().unwrap() {
        let case_id = row["id"].as_str().unwrap();
        let case_html = case_html_for(case_id);
        let tree = parse_html_tree(&case_html);
        let styled = styled_body(&tree);
        let (identities, order) = collect_identities(&styled);
        assert!(
            !identities.is_empty(),
            "{case_id}: fixture expected at least one data-sid element"
        );
        let snapshot = snapshot_live_tree(
            &StyleInput {
                view: TreeView::new(&tree).markers(&|_: &str| None),
                roots: Roots::Document,
            },
            &identities,
            &build_cascade("", "", TokenSet::default()),
            &SnapshotInputs {
                width: 1024.0,
                height: 768.0,
                fonts: &fonts,
                images: &images,
            },
            &mut Diagnostics::default(),
        )
        .unwrap_or_else(|err| panic!("{case_id}: snapshot_live_tree failed: {err:?}"));

        let observed: std::collections::BTreeMap<u64, &serde_json::Value> = row["observed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| (entry["sid"].as_u64().unwrap(), entry))
            .collect();
        for sid in &order {
            let entry = observed
                .get(&sid.0)
                .unwrap_or_else(|| panic!("{case_id}: no observed entry for sid {}", sid.0));
            let disabled_by_aria = entry["disabledByAria"].as_bool().unwrap();
            let propagated = entry["propagated"].as_bool().unwrap();
            let owner = entry["disabledOwnerSid"].as_u64().map(SourceId);
            let got = snapshot.aria_disabled_from(*sid);
            match (disabled_by_aria, propagated) {
                (false, _) => assert_eq!(
                    got,
                    AriaDisabled::Enabled,
                    "{case_id} sid {}: expected Enabled, got {got:?}",
                    sid.0
                ),
                (true, false) => assert_eq!(
                    got,
                    AriaDisabled::DisabledSelf,
                    "{case_id} sid {}: expected DisabledSelf, got {got:?}",
                    sid.0
                ),
                (true, true) => match got {
                    AriaDisabled::DisabledPropagated { ancestor } => assert_eq!(
                        ancestor, owner,
                        "{case_id} sid {}: expected propagated owner {owner:?}, got {ancestor:?}",
                        sid.0
                    ),
                    other => panic!(
                        "{case_id} sid {}: expected DisabledPropagated, got {other:?}",
                        sid.0
                    ),
                },
            }
        }
        cases_seen += 1;
    }
    assert_eq!(
        cases_seen, 12,
        "expected 12 Chrome 158 cases in the aria-disabled fixture"
    );
}

#[test]
fn aria_disabled_sources_are_source_id_ordered() {
    let html = "<!doctype html><html><body>\
        <section data-sid=\"10\" aria-disabled=\"true\">\
            <button data-sid=\"20\">x</button>\
            <div data-sid=\"30\" aria-disabled=\"false\">\
                <span data-sid=\"40\">y</span>\
            </div>\
        </section>\
    </body></html>";
    let tree = parse_html_tree(html);
    let styled = styled_body(&tree);
    let (identities, _) = collect_identities(&styled);
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let snapshot = snapshot_live_tree(
        &StyleInput {
            view: TreeView::new(&tree).markers(&|_: &str| None),
            roots: Roots::Document,
        },
        &identities,
        &build_cascade("", "", TokenSet::default()),
        &SnapshotInputs {
            width: 1024.0,
            height: 768.0,
            fonts: &fonts,
            images: &images,
        },
        &mut Diagnostics::default(),
    )
    .unwrap();
    // Self-disabled ancestor:
    assert_eq!(
        snapshot.aria_disabled_from(SourceId(10)),
        AriaDisabled::DisabledSelf
    );
    // Button inherits from the outer section (no closer reset above it):
    assert_eq!(
        snapshot.aria_disabled_from(SourceId(20)),
        AriaDisabled::DisabledPropagated {
            ancestor: Some(SourceId(10)),
        }
    );
    // div resets its own subtree with aria-disabled="false":
    assert_eq!(
        snapshot.aria_disabled_from(SourceId(30)),
        AriaDisabled::Enabled
    );
    assert_eq!(
        snapshot.aria_disabled_from(SourceId(40)),
        AriaDisabled::Enabled
    );
    // Enumeration is in source-id order and lists only non-Enabled rows.
    let rows: Vec<_> = snapshot.aria_disabled_sources().collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].0, SourceId(10));
    assert_eq!(rows[1].0, SourceId(20));
}

fn case_html_for(id: &str) -> String {
    let raw = match id {
        "plain-no-aria" => "<div data-sid=\"1\"><button data-sid=\"2\">ok</button></div>",
        "self-aria-disabled-true" => "<button data-sid=\"1\" aria-disabled=\"true\">x</button>",
        "self-aria-disabled-false" => "<button data-sid=\"1\" aria-disabled=\"false\">x</button>",
        "parent-aria-disabled-propagates" => {
            "<section data-sid=\"1\" aria-disabled=\"true\"><button data-sid=\"2\">x</button></section>"
        }
        "two-level-ancestor-propagates" => {
            "<section data-sid=\"1\" aria-disabled=\"true\"><div data-sid=\"2\"><button data-sid=\"3\">x</button></div></section>"
        }
        "three-level-deep-propagates" => {
            "<main data-sid=\"1\" aria-disabled=\"true\"><section data-sid=\"2\"><div data-sid=\"3\"><button data-sid=\"4\">x</button></div></section></main>"
        }
        "aria-disabled-false-resets-middle" => {
            "<section data-sid=\"1\" aria-disabled=\"true\"><div data-sid=\"2\" aria-disabled=\"false\"><button data-sid=\"3\">x</button></div></section>"
        }
        "aria-disabled-false-on-leaf-resets" => {
            "<section data-sid=\"1\" aria-disabled=\"true\"><button data-sid=\"2\" aria-disabled=\"false\">x</button></section>"
        }
        "aria-disabled-true-on-leaf-only" => {
            "<section data-sid=\"1\"><button data-sid=\"2\" aria-disabled=\"true\">x</button></section>"
        }
        "group-role-with-aria-disabled" => {
            "<div data-sid=\"1\" role=\"group\" aria-disabled=\"true\"><button data-sid=\"2\">x</button><button data-sid=\"3\">y</button></div>"
        }
        "toolbar-role-with-aria-disabled" => {
            "<div data-sid=\"1\" role=\"toolbar\" aria-disabled=\"true\"><button data-sid=\"2\">x</button><button data-sid=\"3\">y</button></div>"
        }
        "alongside-disabled-attribute" => {
            "<fieldset data-sid=\"1\" disabled><button data-sid=\"2\">x</button><button data-sid=\"3\" aria-disabled=\"true\">y</button></fieldset>"
        }
        other => panic!("unknown fixture case id: {other}"),
    };
    format!("<!doctype html><html><body>{raw}</body></html>")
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
