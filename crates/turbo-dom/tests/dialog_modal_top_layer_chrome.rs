//! rtdom's modal-dialog chronology (`Tree::modal_dialog_stack`) replays Chrome 158's
//! own `:modal` order for every scripted `showModal`/`close`/`remove` sequence
//! in [`dialog-modal-top-layer-chrome-control.mjs`](../../../scripts/dialog-modal-top-layer-chrome-control.mjs).
//!
//! The test is a semantic replay: it parses each case's HTML into a `Tree`, drives
//! the same operations through `push_modal_dialog`/`pop_modal_dialog`/`remove_child`
//! (host-attested, per miaskiewicz/turbo-dom#670), and asserts the resulting
//! `modal_dialog_stack` matches Chrome's observed `:modal` order after every step.
//! Non-modal `.show()` and `showPopover()` are deliberately NOT pushed — they stay
//! out of the modal top layer, matching Chrome's own report.
use serde_json::Value;
use sha2::{Digest, Sha256};
use turbo_dom::Tree;

const CONTROL_SHA: &str = "25dcd3db4ddd84d023d25095e22a8f46414155d646226f3c66344cff4a1fecdc";
const PROBE_SHA: &str = "82c053da22ad47f0babc3de096456215de85f532adc56e1102eb63d0afa8f734";

struct Case {
    name: String,
    steps: Vec<Step>,
}

struct Step {
    id: String,
    op: String,
    error: Option<String>,
    modal_stack: Vec<String>,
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
                    modal_stack: s["modalStack"]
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
fn modal_dialog_stack_replays_chrome158_top_layer_chronology() {
    let bytes = include_bytes!("fixtures/dialog_modal_top_layer_chrome158.json");
    let probe = include_bytes!("../../../scripts/dialog-modal-top-layer-chrome-control.mjs");
    assert_eq!(
        sha(bytes),
        CONTROL_SHA,
        "regenerate crates/turbo-dom/tests/fixtures/dialog_modal_top_layer_chrome158.json \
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
    // Each case starts from its own fresh tree (the probe uses setContent per case).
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
            "showModal" => {
                // rtdom accepts a fresh push and rejects a duplicate as a no-op,
                // matching Chrome 158: the stack keeps its earlier entry either way.
                let _ = tree.push_modal_dialog(h);
            }
            "close" => {
                tree.pop_modal_dialog(h);
            }
            "show" | "showPopover" => {
                // `.show()` is a non-modal dialog opening; `showPopover()` opens a
                // popover. Neither enters the modal-dialog chronology stack —
                // popovers are a different typed top-layer surface (#670 leaves
                // other typed surfaces explicit-unknown), and the host owns the
                // IDL `open` flag for `.show()`.
            }
            "remove" => {
                let parent = tree.parent(h).expect("remove target has a parent");
                tree.remove_child(parent, h);
                tree.pop_modal_dialog(h);
            }
            other => panic!("{}/{step_index}: unknown op {other}", case.name),
        }
        let observed: Vec<String> = tree
            .modal_dialog_stack()
            .iter()
            .map(|&(entry, _)| {
                tree.get_attribute(entry, "id")
                    .map(ToString::to_string)
                    .unwrap_or_default()
            })
            .collect();
        assert_eq!(
            observed, step.modal_stack,
            "{}/{step_index}: modal_dialog_stack order diverges from Chrome `:modal`",
            case.name,
        );
    }
    assert_chronology_is_monotonic(&tree, &case.name);
}

fn html_for_case(name: &str) -> &'static str {
    const ONE: &str = "<dialog id=a></dialog>";
    const TWO: &str = "<dialog id=a></dialog><dialog id=b></dialog>";
    const THREE: &str = "<dialog id=a></dialog><dialog id=b></dialog><dialog id=c></dialog>";
    const POPOVER_AND_DIALOG: &str = "<div id=p popover=auto></div><dialog id=a></dialog>";
    match name {
        "single-show-modal" | "show-modal-twice-throws" => ONE,
        "two-dialogs-nested"
        | "close-earlier-keeps-later"
        | "non-modal-show-stays-out"
        | "remove-pops-from-stack" => TWO,
        "reopen-after-close-gets-higher-order" => THREE,
        "popover-stays-out-of-modal-stack" => POPOVER_AND_DIALOG,
        other => panic!("case {other} not covered by the replay HTML table"),
    }
}

fn assert_chronology_is_monotonic(tree: &Tree, case: &str) {
    let mut last: Option<u64> = None;
    for &(_, seq) in tree.modal_dialog_stack() {
        if let Some(prev) = last {
            assert!(
                seq > prev,
                "{case}: sequences must be strictly increasing in stack order"
            );
        }
        last = Some(seq);
    }
}
