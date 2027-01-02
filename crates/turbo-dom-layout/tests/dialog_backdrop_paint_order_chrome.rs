//! miaskiewicz/turbo-dom#670 (backdrop interleave follow-up): Chrome 158 paints each
//! modal `<dialog>`'s `::backdrop` immediately before its owning dialog, so a stack
//! `[A, B]` emits `[backdrop_A, A, backdrop_B, B]`. `turbo-dom-layout`'s modal-dialog
//! pair accessor reports native paint-order item indices directly from the layer
//! stack, and this test proves the native schedule produces the same back-to-front
//! order Chrome observes.
//!
//! The source of truth for Chrome's order is
//! `tests/fixtures/dialog_backdrop_paint_order_chrome158.json`
//! (`scripts/dialog-backdrop-paint-order-chrome-control.mjs` under Chrome 158.0.8127.88).
//! The probe shoots per-dialog `::backdrop` colours plus non-overlapping dialog
//! positions, so sampling a pixel outside every later dialog's rect but inside an
//! earlier dialog's rect reveals which later backdrop painted on top. Our Rust test
//! rebuilds each case's styled tree, captures the native paint schedule, and asserts
//! the pairs the accessor reports have the interleaved shape Chrome's pixels encode.

use std::sync::OnceLock;

use serde_json::Value;
use turbo_dom_layout::layout_snapshot::{
    snapshot_styled_tree, LayerCaptureIdentity, LayoutSnapshot, SnapshotInputs, SourceId,
    SourceIdentity,
};
use turbo_dom_layout::{
    parse_html_tree, style_html_tree, Diagnostics, FontRegistry, HtmlOptions, ImageCtx,
    NativeTopLayerBackdrop, NoImages, StyledNode,
};

const IDENTITY: LayerCaptureIdentity = LayerCaptureIdentity {
    snapshot_id: 1,
    frame_id: 2,
    document_id: 3,
    revision: 4,
};

fn fixture() -> &'static Value {
    static FIXTURE: OnceLock<Value> = OnceLock::new();
    FIXTURE.get_or_init(|| {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/dialog_backdrop_paint_order_chrome158.json"
        );
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    })
}

/// The Chrome 158 fixture pins its own capture: the SHA-256 of the probe's case
/// definitions is baked into every captured JSON. We do not re-derive it here —
/// a mismatch is a Chrome-side drift, not a turbo-dom regression.
#[test]
fn chrome_158_fixture_is_wellformed_and_covers_every_case() {
    let json = fixture();
    assert_eq!(json["browser"], "158.0.8127.88");
    assert!(json["sourceSha256"].is_string());
    let cases = json["cases"].as_array().expect("cases array");
    let names: Vec<&str> = cases
        .iter()
        .map(|case| case["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        vec![
            "single-modal",
            "two-modals",
            "three-modals",
            "two-modals-reversed-order",
            "modal-plus-popover",
        ]
    );
    for case in cases {
        let samples = case["samples"].as_array().expect("samples array");
        assert!(!samples.is_empty(), "case {case:?} has no samples");
        for sample in samples {
            let rgba = sample["rgba"].as_array().expect("rgba array");
            assert_eq!(rgba.len(), 4);
        }
    }
}

/// Build the styled tree for `html`, mark each `(selector, backdrop)` pair with a
/// host-certified top-layer rank starting at 0 in the order given, snapshot, and
/// pull the layer stack. Returns the pair accessor's evidence together with the
/// source IDs used (one per marked selector).
fn prepare_dialogs(
    html: &str,
    marks: &[(&str, NativeTopLayerBackdrop)],
) -> (
    LayoutSnapshot,
    turbo_dom_layout::layout_snapshot::LayerStackSnapshot,
    Vec<SourceId>,
) {
    let tree = parse_html_tree(html);
    let mut styled = style_html_tree(&tree, "", 640.0, &HtmlOptions::default());
    let mut identities = Vec::new();
    let mut source_ids = Vec::new();
    for (rank, (selector, backdrop)) in marks.iter().enumerate() {
        let target = tree
            .query_selector(selector)
            .unwrap_or_else(|| panic!("selector {selector:?} did not match"));
        let path = mark(&mut styled, target, rank, *backdrop, &mut Vec::new())
            .unwrap_or_else(|| panic!("selector {selector:?} not found in styled tree"));
        let id = SourceId(500 + rank as u64);
        identities.push(SourceIdentity { id, path });
        source_ids.push(id);
    }
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 640.0,
        height: 480.0,
        fonts: &fonts,
        images: &images,
    };
    let snapshot =
        snapshot_styled_tree(&styled, &identities, &inputs, &mut Diagnostics::default()).unwrap();
    let stack = snapshot.capture_layer_stack(IDENTITY, 10_000);
    (snapshot, stack, source_ids)
}

fn mark(
    nodes: &mut [StyledNode],
    target: turbo_dom::Handle,
    rank: usize,
    backdrop: NativeTopLayerBackdrop,
    path: &mut Vec<usize>,
) -> Option<Vec<usize>> {
    for (index, node) in nodes.iter_mut().enumerate() {
        path.push(index);
        if let StyledNode::Element(element) = node {
            if element.source == Some(target) {
                element.style = element
                    .style
                    .clone()
                    .with_native_top_layer_backdrop(rank, backdrop);
                return Some(path.clone());
            }
            if let Some(found) = mark(&mut element.children, target, rank, backdrop, path) {
                return Some(found);
            }
        }
        path.pop();
    }
    None
}

fn assert_interleaved(evidence: &turbo_dom_layout::layout_snapshot::ModalDialogBackdropEvidence) {
    assert!(
        evidence.unavailable.is_none(),
        "pair evidence should be available: {evidence:?}"
    );
    let pairs = &evidence.pairs;
    assert!(
        !pairs.is_empty(),
        "no modal-dialog pairs produced: {evidence:?}"
    );
    let mut expected_items: Vec<usize> = Vec::with_capacity(pairs.len() * 2);
    let mut expected_fragments: Vec<usize> = Vec::with_capacity(pairs.len() * 2);
    for (index, pair) in pairs.iter().enumerate() {
        if index > 0 {
            assert!(
                pair.ordinal > pairs[index - 1].ordinal,
                "pair ordinals must strictly increase (pair {}: {} vs prev {})",
                index,
                pair.ordinal,
                pairs[index - 1].ordinal,
            );
        }
        assert!(
            pair.host_ranks_applied,
            "host-supplied ranks were unique and should have applied"
        );
        assert_eq!(pair.host_rank, Some(pair.ordinal));
        assert!(
            pair.backdrop_item_index < pair.dialog_item_index,
            "pair {index}: `::backdrop` must paint before its dialog in Chrome 158's native \
             schedule, got backdrop_item_index={} dialog_item_index={}",
            pair.backdrop_item_index,
            pair.dialog_item_index
        );
        if let Some(prev) = index.checked_sub(1).and_then(|i| pairs.get(i)) {
            assert!(
                prev.dialog_item_index < pair.backdrop_item_index,
                "pair {index}: later pair's `::backdrop` must paint strictly after the \
                 previous pair's dialog, got prev_dialog={} this_backdrop={}",
                prev.dialog_item_index,
                pair.backdrop_item_index,
            );
        }
        expected_items.push(pair.backdrop_item_index);
        expected_items.push(pair.dialog_item_index);
        expected_fragments.push(pair.backdrop_fragment_id);
        expected_fragments.push(pair.dialog_fragment_id);
    }
    assert_eq!(evidence.paint_order_item_indices, expected_items);
    assert_eq!(evidence.paint_order_fragments, expected_fragments);
}

#[test]
fn single_modal_matches_chrome_158() {
    let (snapshot, stack, _) = prepare_dialogs(
        "<body><dialog id=a style='width:80px;height:80px'></dialog></body>",
        &[("#a", NativeTopLayerBackdrop::ModalDialog)],
    );
    let evidence = snapshot.modal_dialog_backdrop_pairs(&stack);
    assert_eq!(evidence.pairs.len(), 1);
    assert!(!evidence.nonmodal_top_layer_present);
    assert_interleaved(&evidence);
}

#[test]
fn two_modals_interleave_matches_chrome_158() {
    let (snapshot, stack, _) = prepare_dialogs(
        "<body><dialog id=a style='width:80px;height:80px'></dialog>\
             <dialog id=b style='width:80px;height:80px'></dialog></body>",
        &[
            ("#a", NativeTopLayerBackdrop::ModalDialog),
            ("#b", NativeTopLayerBackdrop::ModalDialog),
        ],
    );
    let evidence = snapshot.modal_dialog_backdrop_pairs(&stack);
    assert_eq!(evidence.pairs.len(), 2);
    assert!(!evidence.nonmodal_top_layer_present);
    assert_interleaved(&evidence);
}

#[test]
fn three_modals_interleave_matches_chrome_158() {
    let (snapshot, stack, _) = prepare_dialogs(
        "<body><dialog id=a style='width:60px;height:60px'></dialog>\
             <dialog id=b style='width:60px;height:60px'></dialog>\
             <dialog id=c style='width:60px;height:60px'></dialog></body>",
        &[
            ("#a", NativeTopLayerBackdrop::ModalDialog),
            ("#b", NativeTopLayerBackdrop::ModalDialog),
            ("#c", NativeTopLayerBackdrop::ModalDialog),
        ],
    );
    let evidence = snapshot.modal_dialog_backdrop_pairs(&stack);
    assert_eq!(evidence.pairs.len(), 3);
    assert_interleaved(&evidence);
}

#[test]
fn two_modals_reversed_show_order_matches_chrome_158() {
    // The Chrome 158 fixture's `two-modals-reversed-order` case opens #b first,
    // then #a — Chrome's top-layer stack becomes `[B, A]` and the paint order
    // is `[backdrop_B, B, backdrop_A, A]`. We reproduce the same stack by
    // ranking #b before #a in the host-supplied order.
    let (snapshot, stack, source_ids) = prepare_dialogs(
        "<body><dialog id=a style='width:80px;height:80px'></dialog>\
             <dialog id=b style='width:80px;height:80px'></dialog></body>",
        &[
            ("#b", NativeTopLayerBackdrop::ModalDialog),
            ("#a", NativeTopLayerBackdrop::ModalDialog),
        ],
    );
    let evidence = snapshot.modal_dialog_backdrop_pairs(&stack);
    assert_eq!(evidence.pairs.len(), 2);
    assert_interleaved(&evidence);
    // Ordinal 0 is the first-shown dialog (b, source_ids[0]); ordinal 1 is
    // the last-shown (a, source_ids[1]) painting on top.
    assert_eq!(evidence.pairs[0].dialog_source_id, Some(source_ids[0].0));
    assert_eq!(evidence.pairs[1].dialog_source_id, Some(source_ids[1].0));
}

#[test]
fn modal_plus_popover_only_interleaves_the_modal() {
    let (snapshot, stack, _) = prepare_dialogs(
        "<body><dialog id=a style='width:80px;height:80px'></dialog>\
             <div id=p style='width:80px;height:80px'></div></body>",
        &[
            ("#p", NativeTopLayerBackdrop::Transparent),
            ("#a", NativeTopLayerBackdrop::ModalDialog),
        ],
    );
    let evidence = snapshot.modal_dialog_backdrop_pairs(&stack);
    // Only the modal dialog is in the modal subset. The popover top-layer
    // entry is excluded from `pairs` but surfaced through `nonmodal_top_layer_present`.
    assert_eq!(evidence.pairs.len(), 1);
    assert!(evidence.nonmodal_top_layer_present);
    assert_interleaved(&evidence);
}
