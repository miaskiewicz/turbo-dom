//! `LayoutSnapshot::modal_dialog_stack` carries the live tree's host-attested
//! modal-dialog chronology (miaskiewicz/turbo-dom#670) captured once at snapshot
//! time, so a later tree mutation cannot silently reorder a snapshot's view of
//! the top layer.
use super::{source_id, testing};

#[test]
fn snapshot_captures_the_tree_modal_dialog_stack_with_chronology() {
    let (_tree, snapshot, _) = testing::layout_with(
        "<dialog id=a></dialog><dialog id=b></dialog><dialog id=c></dialog>",
        "",
        (400.0, 400.0),
        Some(1.0),
        |tree| {
            let a = tree.query_selector("#a").unwrap();
            let b = tree.query_selector("#b").unwrap();
            let c = tree.query_selector("#c").unwrap();
            assert_eq!(tree.push_modal_dialog(a), Some(0));
            assert_eq!(tree.push_modal_dialog(b), Some(1));
            // Close A first, then open C — chronology must still prove C above B.
            assert!(tree.pop_modal_dialog(a));
            assert_eq!(tree.push_modal_dialog(c), Some(2));
        },
    );
    let stack = snapshot.modal_dialog_stack();
    assert_eq!(stack.len(), 2);
    let (b_id, b_seq) = stack[0];
    let (c_id, c_seq) = stack[1];
    assert_eq!(b_seq, 1);
    assert_eq!(c_seq, 2);
    assert!(b_seq < c_seq, "sequences must prove chronology");
    assert_eq!(snapshot.top_modal_dialog(), Some(c_id));
    assert_ne!(b_id, c_id);
    // The SourceId encoding is the embedder's (document, handle); it survives a
    // snapshot read without forking from the DOM.
    assert_eq!(super::source_document(b_id), testing::DOCUMENT);
    assert_eq!(super::source_document(c_id), testing::DOCUMENT);
    let _ = source_id; // doc-link
}

#[test]
fn snapshot_without_a_host_attested_stack_sees_empty() {
    let (_tree, snapshot, _) =
        testing::layout("<dialog id=a></dialog>", "", (400.0, 400.0), Some(1.0));
    assert!(snapshot.modal_dialog_stack().is_empty());
    assert_eq!(snapshot.top_modal_dialog(), None);
}

#[test]
fn snapshot_stack_persists_after_tree_mutations_post_capture() {
    let (mut tree, snapshot, _) = testing::layout_with(
        "<dialog id=a></dialog>",
        "",
        (400.0, 400.0),
        Some(1.0),
        |tree| {
            let a = tree.query_selector("#a").unwrap();
            assert_eq!(tree.push_modal_dialog(a), Some(0));
        },
    );
    let captured = snapshot.modal_dialog_stack().to_vec();
    assert_eq!(captured.len(), 1);
    // Mutate the live tree after the snapshot — snapshot's own copy is unchanged.
    let a = tree.query_selector("#a").unwrap();
    assert!(tree.pop_modal_dialog(a));
    assert!(tree.modal_dialog_stack().is_empty());
    assert_eq!(snapshot.modal_dialog_stack(), captured.as_slice());
}
