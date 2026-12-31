//! rtdom's popover chronology (`Tree::popover_stack`) replays Chrome 158's own
//! `:popover-open` order for every scripted `showPopover`/`hidePopover`/`remove`
//! / `showModal` sequence in
//! [`popover-top-layer-chrome-control.mjs`](../../../scripts/popover-top-layer-chrome-control.mjs).
//!
//! The test is a semantic replay: it parses each case's HTML into a `Tree`, drives
//! the same operations through `push_popover`/`pop_popover`/`remove_child`/
//! `push_modal_dialog` (host-attested, per miaskiewicz/turbo-dom#670), and asserts
//! the resulting `popover_stack` matches Chrome's observed `:popover-open` order
//! after every step.
//!
//! `showModal()` on an unrelated `<dialog>` is a Chrome dialog-show step that
//! hides every open auto/hint popover that is not a DOM ancestor of the dialog
//! (the behavior `html_popover::hide_unrelated` encodes in the binding). The
//! replay mirrors that binding-level behavior at the rtdom primitive seam so the
//! cross-surface interaction stays provable from Chrome's trace, without the
//! `popover_state` module reaching into the modal-dialog stack itself.
use serde_json::Value;
use sha2::{Digest, Sha256};
use turbo_dom::{Handle, PopoverKind, Tree};

const CONTROL_SHA: &str = "400fda6065a9808ed67b519e9fb75c6aea3ab0a1058d4e576f880d20e92f3f43";
const PROBE_SHA: &str = "fa431ce4db9ea849cb75cb2a58b9d4baa11f67d641236e94d056ee29a8c48bfd";

struct Case {
    name: String,
    steps: Vec<Step>,
}

struct Step {
    id: String,
    op: String,
    error: Option<String>,
    popover_stack: Vec<PopoverEntry>,
}

struct PopoverEntry {
    id: String,
    mode: String,
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn load_cases(bytes: &[u8]) -> Vec<Case> {
    let root: Value = serde_json::from_slice(bytes).unwrap();
    root["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| Case {
            name: c["name"].as_str().unwrap().to_string(),
            steps: c["steps"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| Step {
                    id: s["id"].as_str().unwrap().to_string(),
                    op: s["op"].as_str().unwrap().to_string(),
                    error: s["error"].as_str().map(str::to_string),
                    popover_stack: s["popoverStack"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| PopoverEntry {
                            id: v["id"].as_str().unwrap().to_string(),
                            mode: v["mode"].as_str().unwrap().to_string(),
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect()
}

fn kind_label(kind: PopoverKind) -> &'static str {
    match kind {
        PopoverKind::Auto => "auto",
        PopoverKind::Manual => "manual",
        PopoverKind::Hint => "hint",
    }
}

#[test]
fn popover_stack_replays_chrome158_top_layer_chronology() {
    let bytes = include_bytes!("fixtures/popover_top_layer_chrome158.json");
    let probe = include_bytes!("../../../scripts/popover-top-layer-chrome-control.mjs");
    assert_eq!(
        sha(bytes),
        CONTROL_SHA,
        "regenerate crates/turbo-dom/tests/fixtures/popover_top_layer_chrome158.json \
         with scripts/popover-top-layer-chrome-control.mjs and update CONTROL_SHA",
    );
    assert_eq!(
        sha(probe),
        PROBE_SHA,
        "regenerate the probe and update PROBE_SHA + scripts/agent/chrome-oracle-probes.json",
    );
    let cases = load_cases(bytes);
    for case in &cases {
        run_case(case);
    }
}

fn run_case(case: &Case) {
    let html = html_for_case(&case.name);
    let mut tree = Tree::parse(html);
    for (step_index, step) in case.steps.iter().enumerate() {
        let h = tree.get_element_by_id(&step.id).unwrap_or_else(|| {
            panic!(
                "{}: id #{} not found before step {step_index}",
                case.name, step.id
            )
        });
        assert!(
            step.error.is_none(),
            "{}/{step_index}: Chrome 158 reported error {:?}; add the branch if a case starts needing one",
            case.name,
            step.error,
        );
        match step.op.as_str() {
            "showPopover" => {
                // Mirror the binding's popover attribute → PopoverKind mapping so
                // the replay stays driven by the DOM itself.
                let kind = popover_kind_of(&tree, h).unwrap_or(PopoverKind::Auto);
                // Already-open and non-popovers: Chrome throws InvalidStateError;
                // the probe captures Chrome's "no state change" and rtdom's
                // `push_popover` returns None, matching the attested behavior.
                let _ = tree.push_popover(h, kind);
            }
            "hidePopover" => {
                tree.pop_popover(h);
            }
            "showModal" => {
                // Chrome's dialog show steps hide every open auto/hint popover
                // that is not a DOM ancestor of the dialog (the binding's
                // `html_popover::hide_unrelated`). Mirror that primitive walk
                // here so cross-surface chronology stays verifiable.
                dismiss_unrelated_popovers(&mut tree, h);
                let _ = tree.push_modal_dialog(h);
            }
            "remove" => {
                let parent = tree.parent(h).expect("remove target has a parent");
                tree.remove_child(parent, h);
                tree.pop_popover(h);
                tree.pop_modal_dialog(h);
            }
            other => panic!("{}/{step_index}: unknown op {other}", case.name),
        }
        let observed: Vec<(String, String)> = tree
            .popover_stack()
            .iter()
            .map(|&(entry, _, kind)| {
                (
                    tree.get_attribute(entry, "id")
                        .map(ToString::to_string)
                        .unwrap_or_default(),
                    kind_label(kind).to_string(),
                )
            })
            .collect();
        let expected: Vec<(String, String)> = step
            .popover_stack
            .iter()
            .map(|entry| (entry.id.clone(), entry.mode.clone()))
            .collect();
        assert_eq!(
            observed, expected,
            "{}/{step_index}: popover_stack order diverges from Chrome `:popover-open`",
            case.name,
        );
        if !step.popover_stack.is_empty() {
            // Chrome's binding also reports each entry's popover mode; rtdom
            // records the same kind per entry, so round-trip the kind through
            // the parser attribute as a sanity check — a popover's attribute
            // is still readable on the element until it is removed.
            for entry in &step.popover_stack {
                let h = tree
                    .get_element_by_id(&entry.id)
                    .expect("live-popover entry stays connected");
                let kind = tree.popover_kind(h).expect("entry in stack has a kind");
                assert_eq!(
                    kind_label(kind),
                    entry.mode,
                    "{}/{step_index}: kind diverges",
                    case.name
                );
            }
        }
    }
    assert_chronology_is_monotonic(&tree, &case.name);
}

fn popover_kind_of(tree: &Tree, h: Handle) -> Option<PopoverKind> {
    let attr = tree.get_attribute(h, "popover")?;
    let value = attr.to_ascii_lowercase();
    Some(match value.as_str() {
        "" | "auto" => PopoverKind::Auto,
        "hint" => PopoverKind::Hint,
        _ => PopoverKind::Manual,
    })
}

fn dismiss_unrelated_popovers(tree: &mut Tree, dialog: Handle) {
    let to_close: Vec<Handle> = tree
        .popover_stack()
        .iter()
        .filter(|&&(entry, _, kind)| {
            !matches!(kind, PopoverKind::Manual) && !is_dom_ancestor(tree, entry, dialog)
        })
        .map(|&(entry, _, _)| entry)
        .collect();
    for entry in to_close {
        tree.pop_popover(entry);
    }
}

fn is_dom_ancestor(tree: &Tree, ancestor: Handle, node: Handle) -> bool {
    let mut current = Some(node);
    while let Some(n) = current {
        if n == ancestor {
            return true;
        }
        current = tree.parent(n);
    }
    false
}

fn html_for_case(name: &str) -> &'static str {
    const AUTO_ONE: &str = "<div id=a popover=auto></div>";
    const AUTO_TWO: &str = "<div id=a popover=auto></div><div id=b popover=auto></div>";
    const NESTED_AUTO: &str = "<div id=outer popover=auto><div id=inner popover=auto></div></div>";
    const MANUAL_AUTO: &str = "<div id=m popover=manual></div><div id=a popover=auto></div>";
    const MANUAL_AUTO_AUTO: &str = "<div id=m popover=manual></div><div id=a popover=auto></div>\
         <div id=b popover=auto></div>";
    const AUTO_MANUAL: &str = "<div id=a popover=auto></div><div id=b popover=manual></div>";
    const AUTO_AND_DIALOG: &str = "<div id=p popover=auto></div><dialog id=d></dialog>";
    match name {
        "single-show-popover-auto"
        | "hide-popover-pops-stack"
        | "show-popover-twice-throws"
        | "hide-popover-not-open-throws" => AUTO_ONE,
        "two-unrelated-autos-light-dismiss" | "reopen-after-hide-gets-higher-sequence" => AUTO_TWO,
        "nested-auto-popovers-coexist" => NESTED_AUTO,
        "manual-coexists-with-auto" => MANUAL_AUTO,
        "manual-not-dismissed-by-new-auto" => MANUAL_AUTO_AUTO,
        "remove-pops-from-stack" => AUTO_MANUAL,
        "modal-dialog-and-popover-coexist" => AUTO_AND_DIALOG,
        other => panic!("case {other} not covered by the replay HTML table"),
    }
}

fn assert_chronology_is_monotonic(tree: &Tree, case: &str) {
    let mut last: Option<u64> = None;
    for &(_, seq, _) in tree.popover_stack() {
        if let Some(prev) = last {
            assert!(
                seq > prev,
                "{case}: sequences must be strictly increasing in stack order"
            );
        }
        last = Some(seq);
    }
}
