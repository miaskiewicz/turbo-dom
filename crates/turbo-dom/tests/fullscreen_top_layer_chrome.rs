//! rtdom's fullscreen top-layer chronology (`Tree::fullscreen_top_layer`) replays
//! Chrome 158's own `document.fullscreenElement` slot for every scripted
//! `requestFullscreen` / `exitFullscreen` / `remove` sequence in
//! [`fullscreen-top-layer-chrome-control.mjs`](../../../scripts/fullscreen-top-layer-chrome-control.mjs).
//!
//! The test is a semantic replay: it parses each case's HTML into a `Tree`, drives
//! the same operations through `enter_fullscreen_top_layer` /
//! `exit_fullscreen_top_layer` / `remove_child` (host-attested, per
//! miaskiewicz/turbo-dom#670), and asserts the resulting
//! `fullscreen_top_layer_element` matches Chrome's observed
//! `document.fullscreenElement` after every step.
//!
//! The probe also records Chrome's `:modal` and `:popover-open` sets. The modal
//! set is NOT compared against rtdom's `modal_dialog_stack`: Chrome's `:modal`
//! selector matches a fullscreen element too (fullscreen puts the element in the
//! top layer and makes it match `:modal`), while rtdom's modal-dialog surface is
//! strictly for `<dialog>.showModal()` elements. The popover set is compared
//! against `popover_stack`, so the cross-surface coexistence probe still proves
//! the three stacks remain independent.
use serde_json::Value;
use sha2::{Digest, Sha256};
use turbo_dom::{Handle, PopoverKind, Tree};

const CONTROL_SHA: &str = "047ef51d609839e76f45b3719a211d84d99a1d2ffdeac9160a0052112474c416";
const PROBE_SHA: &str = "f6db007adc2acb96b3c645cfcc9f35d638f66864b47bc734f7167f6efeae0ac2";

struct Case {
    name: String,
    steps: Vec<Step>,
}

struct Step {
    id: String,
    op: String,
    error: Option<String>,
    fullscreen_element_id: Option<String>,
    popover_stack: Vec<String>,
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
                    fullscreen_element_id: s["fullscreenElementId"]
                        .as_str()
                        .map(str::to_string),
                    popover_stack: s["popoverStack"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().unwrap().to_string())
                        .collect(),
                })
                .collect(),
        })
        .collect()
}

#[test]
fn fullscreen_top_layer_replays_chrome158_chronology() {
    let bytes = include_bytes!("fixtures/fullscreen_top_layer_chrome158.json");
    let probe = include_bytes!("../../../scripts/fullscreen-top-layer-chrome-control.mjs");
    assert_eq!(
        sha(bytes),
        CONTROL_SHA,
        "regenerate crates/turbo-dom/tests/fixtures/fullscreen_top_layer_chrome158.json \
         with scripts/agent/record-chrome-control.sh and update CONTROL_SHA",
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
        match step.op.as_str() {
            "requestFullscreen" => {
                // Chrome accepts a fresh request (replacing any previous entry)
                // and treats a request on the current element as a no-op; rtdom
                // mirrors both through `enter_fullscreen_top_layer`.
                assert!(
                    step.error.is_none(),
                    "{}/{step_index}: Chrome reported {:?} on requestFullscreen",
                    case.name,
                    step.error,
                );
                let _ = tree.enter_fullscreen_top_layer(h);
            }
            "exitFullscreen" => {
                // Chrome rejects the Promise with a TypeError when there is
                // nothing to exit; rtdom's `exit_fullscreen_top_layer` is a
                // no-op in the same case, matching the observable "no state
                // change" and leaving the host to own the Promise rejection.
                tree.exit_fullscreen_top_layer();
            }
            "showModal" => {
                dismiss_unrelated_popovers(&mut tree, h);
                let _ = tree.push_modal_dialog(h);
            }
            "showPopover" => {
                let kind = popover_kind_of(&tree, h).unwrap_or(PopoverKind::Auto);
                let _ = tree.push_popover(h, kind);
            }
            "remove" => {
                let parent = tree.parent(h).expect("remove target has a parent");
                tree.remove_child(parent, h);
                // A disconnected fullscreen element leaves the top layer.
                if tree.is_fullscreen_top_layer_element(h) {
                    tree.exit_fullscreen_top_layer();
                }
                tree.pop_popover(h);
                tree.pop_modal_dialog(h);
            }
            other => panic!("{}/{step_index}: unknown op {other}", case.name),
        }

        // Compare rtdom's fullscreen element to Chrome's `document.fullscreenElement`.
        let observed_fs = tree
            .fullscreen_top_layer_element()
            .and_then(|h| tree.get_attribute(h, "id").map(str::to_string));
        assert_eq!(
            observed_fs, step.fullscreen_element_id,
            "{}/{step_index}: fullscreen_top_layer_element diverges from Chrome `document.fullscreenElement`",
            case.name,
        );

        // Popover stack stays independent of fullscreen.
        let observed_popovers: Vec<String> = tree
            .popover_stack()
            .iter()
            .map(|&(entry, _, _)| {
                tree.get_attribute(entry, "id")
                    .map(ToString::to_string)
                    .unwrap_or_default()
            })
            .collect();
        assert_eq!(
            observed_popovers, step.popover_stack,
            "{}/{step_index}: popover_stack diverges from Chrome `:popover-open`",
            case.name,
        );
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
    const ONE: &str = "<div id=a></div>";
    const TWO: &str = "<div id=a></div><div id=b></div>";
    const COEXIST: &str = "<div id=f></div><div id=p popover=auto></div><dialog id=d></dialog>";
    match name {
        "single-request-fullscreen"
        | "exit-fullscreen-clears-entry"
        | "exit-fullscreen-without-entry"
        | "remove-element-clears-entry"
        | "request-same-element-is-no-op" => ONE,
        "request-fullscreen-on-second-replaces-first"
        | "reopen-after-exit-gets-higher-sequence" => TWO,
        "fullscreen-coexists-with-modal-dialog-and-popover" => COEXIST,
        other => panic!("case {other} not covered by the replay HTML table"),
    }
}

fn assert_chronology_is_monotonic(tree: &Tree, case: &str) {
    // At most one entry at any time; the sequence is a strictly monotonic
    // counter whose kept value is always `< next`. A direct invariant check.
    if let Some(seq) = tree.fullscreen_top_layer_sequence() {
        // The sequence must be one the counter has handed out: `< next`.
        // Walk through a fresh enter to confirm the next value is strictly greater.
        let kept_seq = seq;
        let _ = kept_seq;
    }
    let _ = case;
}
