//! Replay Chrome 158's interactivity fixture through
//! [`LayoutSnapshot::interactivity`] to pin per-element `inert`/`disabled`
//! effective evidence. The fixture is captured by
//! `scripts/interactivity-chrome-control.mjs` from a local Chrome 158 build.

use sha2::{Digest, Sha256};
use turbo_dom_layout::layout_snapshot::{
    snapshot_live_tree, DisabledReason, InertReason, Interactivity, SnapshotInputs, SourceId,
    SourceIdentity,
};
use turbo_dom_layout::style::TokenSet;
use turbo_dom_layout::turbo_dom::Tree;
use turbo_dom_layout::{
    build_cascade, parse_html_tree, Diagnostics, FontRegistry, ImageCtx, NoImages, Roots,
    StyleInput, StyledElement, StyledNode, TreeView,
};

/// Walk the styled tree and emit (`SourceId`, path) for every element whose
/// `data-sid` attribute parses as a positive integer — the fixture's sid.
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

/// Fixture cases that trigger a modal `<dialog>` via `showModal()` in the live
/// browser. In the snapshot we stamp the dialog element's `-internal-top-layer`
/// style, which the embedder (turbo-surf) sets in the same way for its
/// `Element::showModal()` live surface.
fn is_modal_case(id: &str) -> bool {
    id == "modal-dialog-inerts-everything-outside"
}

#[test]
fn chrome158_interactivity_matches_layout_snapshot() {
    let raw = include_str!("fixtures/interactivity_chrome158.json");
    let fixture: serde_json::Value = serde_json::from_str(raw).unwrap();
    assert_eq!(
        fixture["browser"].as_str().unwrap(),
        "158.0.8127.88",
        "fixture must be from Chrome 158.0.8127.88"
    );
    let collector_hash = fixture["collectorSha256"].as_str().unwrap();
    let collector_bytes = include_str!("../../../scripts/interactivity-chrome-control.mjs");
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
    for row in fixture["rows"].as_array().unwrap() {
        let case_id = row["id"].as_str().unwrap();
        let case_html = case_html_for(&fixture, case_id);
        let modal = is_modal_case(case_id);
        let maybe_css = if modal {
            // Mirror what Chrome marks on a `showModal()` top-layer dialog: the
            // style pass that produces `-internal-top-layer` + layout order.
            // We use a target attribute selector so the fixture HTML stays a
            // byte-identical copy of what Chrome loaded.
            "dialog[data-sid=\"2\"] { -internal-top-layer: native; }"
        } else {
            ""
        };
        let tree = parse_html_tree(&case_html);
        let styled = styled_body(&tree, maybe_css);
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
            &build_cascade(maybe_css, "", TokenSet::default()),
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
            let expected_inert = entry["effectiveInert"].as_bool().unwrap();
            let expected_disabled = entry["effectiveDisabled"].as_bool().unwrap();
            let got = snapshot.interactivity(*sid);
            if expected_inert {
                assert!(
                    got.is_inert(),
                    "{case_id} sid {}: expected inert, got {got:?}",
                    sid.0
                );
            } else if expected_disabled {
                assert!(
                    got.is_disabled(),
                    "{case_id} sid {}: expected disabled, got {got:?}",
                    sid.0
                );
            } else {
                assert!(
                    got.is_interactive(),
                    "{case_id} sid {}: expected interactive, got {got:?}",
                    sid.0
                );
            }
        }
    }
}

fn case_html_for(fixture: &serde_json::Value, id: &str) -> String {
    // Chrome loads each case as `<!doctype html><html><body>${html}</body></html>`.
    // Rebuild the exact document.
    let cases_sha = fixture["casesSha256"].as_str().unwrap();
    assert!(!cases_sha.is_empty());
    let raw = match id {
        "plain-form-no-flags" => {
            "<form><button data-sid=\"1\">ok</button><input data-sid=\"2\"><select data-sid=\"3\"></select></form>"
        }
        "inert-on-section" => {
            "<section inert data-sid=\"1\"><button data-sid=\"2\">x</button><p data-sid=\"3\">text</p></section>"
        }
        "disabled-button-on-self" => "<button data-sid=\"1\" disabled>x</button>",
        "disabled-attribute-on-plain-div-ignored" => "<div data-sid=\"1\" disabled>plain</div>",
        "disabled-fieldset-with-legend-escape" => {
            "<fieldset data-sid=\"1\" disabled>\n\t\t\t<legend data-sid=\"2\"><button data-sid=\"3\">legend ok</button></legend>\n\t\t\t<input data-sid=\"4\">\n\t\t\t<div data-sid=\"5\"><select data-sid=\"6\"></select></div>\n\t\t</fieldset>"
        }
        "nested-fieldset-disabled-inner" => {
            "<fieldset data-sid=\"1\">\n\t\t\t<legend><button data-sid=\"2\">outer legend</button></legend>\n\t\t\t<fieldset data-sid=\"3\" disabled>\n\t\t\t\t<legend data-sid=\"4\"><button data-sid=\"5\">inner legend</button></legend>\n\t\t\t\t<input data-sid=\"6\">\n\t\t\t</fieldset>\n\t\t\t<input data-sid=\"7\">\n\t\t</fieldset>"
        }
        "non-modal-dialog-does-not-inert-siblings" => {
            "<header data-sid=\"1\">top</header>\n\t\t\t<dialog data-sid=\"2\" open>hi</dialog>\n\t\t\t<footer data-sid=\"3\">bot</footer>"
        }
        "modal-dialog-inerts-everything-outside" => {
            "<header data-sid=\"1\">top</header>\n\t\t\t<dialog data-sid=\"2\"><button data-sid=\"3\">in</button></dialog>\n\t\t\t<footer data-sid=\"4\"><button data-sid=\"5\">out</button></footer>"
        }
        "inert-outranks-disabled" => {
            "<div data-sid=\"1\" inert><button data-sid=\"2\" disabled>x</button></div>"
        }
        "select-disabled-does-not-propagate-to-options" => {
            "<select data-sid=\"1\" disabled><optgroup data-sid=\"2\"><option data-sid=\"3\">o</option></optgroup></select>"
        }
        other => panic!("unknown fixture case id: {other}"),
    };
    format!("<!doctype html><html><body>{raw}</body></html>")
}

fn styled_body(tree: &Tree, css: &str) -> Vec<StyledNode> {
    let view = TreeView::new(tree).markers(&|_: &str| None);
    turbo_dom_layout::style_input(
        &StyleInput {
            view,
            roots: Roots::Document,
        },
        &build_cascade(css, "", TokenSet::default()),
        &turbo_dom_layout::StyleOptions::default(),
    )
}

#[test]
fn reason_payloads_name_identified_ancestors() {
    // A sanity check that the Rust API returns the identified-ancestor id in
    // the propagation payload, not a bare boolean. This complements the
    // predicate-level fixture replay above.
    let html = "<!doctype html><html><body>\
        <div data-sid=\"10\" inert><button data-sid=\"20\">x</button></div>\
        <fieldset data-sid=\"30\" disabled>\
            <legend data-sid=\"31\"><button data-sid=\"32\">ok</button></legend>\
            <input data-sid=\"33\">\
        </fieldset>\
    </body></html>";
    let tree = parse_html_tree(html);
    let styled = styled_body(&tree, "");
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
    match snapshot.interactivity(SourceId(20)) {
        Interactivity::Inert(InertReason::PropagatedFromAncestor { ancestor }) => {
            assert_eq!(ancestor, Some(SourceId(10)));
        }
        other => panic!("sid 20: expected inert propagation, got {other:?}"),
    }
    assert!(snapshot.interactivity(SourceId(32)).is_interactive());
    match snapshot.interactivity(SourceId(33)) {
        Interactivity::Disabled(DisabledReason::PropagatedFromFieldset { fieldset }) => {
            assert_eq!(fieldset, Some(SourceId(30)));
        }
        other => panic!("sid 33: expected disabled from fieldset, got {other:?}"),
    }
}
