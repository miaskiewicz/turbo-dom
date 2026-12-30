//! `LayoutSnapshot::popover_stack` carries the live tree's host-attested
//! popover chronology (miaskiewicz/turbo-dom#670 wave 4) captured once at
//! snapshot time, so a later tree mutation cannot silently reorder a
//! snapshot's view of the top layer.
use super::{source_id, testing};
use turbo_dom::PopoverKind;

#[test]
fn snapshot_captures_the_tree_popover_stack_with_chronology() {
    let (_tree, snapshot, _) = testing::layout_with(
        "<div id=a popover=auto></div><div id=b popover=manual></div>\
         <div id=c popover=auto></div>",
        "",
        (400.0, 400.0),
        Some(1.0),
        |tree| {
            let a = tree.query_selector("#a").unwrap();
            let b = tree.query_selector("#b").unwrap();
            let c = tree.query_selector("#c").unwrap();
            // Open auto A, manual B — B doesn't dismiss A, A survives.
            let (seq_a, _) = tree.push_popover(a, PopoverKind::Auto).unwrap();
            assert_eq!(seq_a, 0);
            let (seq_b, _) = tree.push_popover(b, PopoverKind::Manual).unwrap();
            assert_eq!(seq_b, 1);
            // Opening auto C (not ancestor of A) dismisses A; manual B stays.
            let (seq_c, closed) = tree.push_popover(c, PopoverKind::Auto).unwrap();
            assert_eq!(seq_c, 2);
            assert_eq!(closed, vec![(a, PopoverKind::Auto)]);
        },
    );
    let stack = snapshot.popover_stack();
    assert_eq!(stack.len(), 2);
    let (b_id, b_seq, b_kind) = stack[0];
    let (c_id, c_seq, c_kind) = stack[1];
    assert_eq!(b_seq, 1);
    assert_eq!(c_seq, 2);
    assert_eq!(b_kind, PopoverKind::Manual as u8);
    assert_eq!(c_kind, PopoverKind::Auto as u8);
    assert!(b_seq < c_seq, "sequences must prove chronology");
    assert_eq!(snapshot.top_popover(), Some(c_id));
    assert_ne!(b_id, c_id);
    assert_eq!(super::source_document(b_id), testing::DOCUMENT);
    assert_eq!(super::source_document(c_id), testing::DOCUMENT);
    let _ = source_id; // doc-link
}

#[test]
fn snapshot_without_a_host_attested_popover_stack_sees_empty() {
    let (_tree, snapshot, _) = testing::layout(
        "<div id=a popover=auto></div>",
        "",
        (400.0, 400.0),
        Some(1.0),
    );
    assert!(snapshot.popover_stack().is_empty());
    assert_eq!(snapshot.top_popover(), None);
}

#[test]
fn snapshot_popover_stack_persists_after_tree_mutations_post_capture() {
    let (mut tree, snapshot, _) = testing::layout_with(
        "<div id=a popover=auto></div>",
        "",
        (400.0, 400.0),
        Some(1.0),
        |tree| {
            let a = tree.query_selector("#a").unwrap();
            tree.push_popover(a, PopoverKind::Auto).unwrap();
        },
    );
    let captured = snapshot.popover_stack().to_vec();
    assert_eq!(captured.len(), 1);
    // Mutate the live tree after the snapshot — snapshot's own copy is unchanged.
    let a = tree.query_selector("#a").unwrap();
    assert!(tree.pop_popover(a));
    assert!(tree.popover_stack().is_empty());
    assert_eq!(snapshot.popover_stack(), captured.as_slice());
}

#[test]
fn snapshot_popover_and_modal_dialog_stacks_are_independent_surfaces() {
    let (_tree, snapshot, _) = testing::layout_with(
        "<div id=p popover=auto></div><dialog id=d></dialog>",
        "",
        (400.0, 400.0),
        Some(1.0),
        |tree| {
            let p = tree.query_selector("#p").unwrap();
            let d = tree.query_selector("#d").unwrap();
            tree.push_popover(p, PopoverKind::Auto).unwrap();
            tree.push_modal_dialog(d).unwrap();
        },
    );
    assert_eq!(snapshot.popover_stack().len(), 1);
    assert_eq!(snapshot.modal_dialog_stack().len(), 1);
    // Different entries, different stacks.
    assert_ne!(
        snapshot.popover_stack()[0].0,
        snapshot.modal_dialog_stack()[0].0,
    );
}
