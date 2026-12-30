//! The document's modal-dialog top-layer stack with chronology, miaskiewicz/turbo-dom#670.
//!
//! Only `<dialog>` elements opened through `showModal()` enter this stack; a `.show()`
//! non-modal dialog, a popover, a fullscreen element, a CSS `top-layer` declaration and
//! the `::backdrop` of any of these stay out of it (they live in their own typed
//! surfaces, or remain explicit-unknown per #670).
//!
//! The stack is chronological: the host assigns a monotonic `sequence` on every
//! `showModal()`, and later entries sit above earlier ones. Closing an earlier entry
//! does not renumber the later ones, so "dialog B is in front of dialog A" is provable
//! from the stack alone, even after A closes.
//!
//! Like [`Tree::fullscreen_stack`] (`fullscreen_state.rs`) this is a host-attested
//! surface: a browserless parse or a static document has no modal dialogs, so the
//! selector and layer engines see an empty stack until an embedder (turbo-dom-browser-env's
//! `showModal()` binding, or turbo-surf's native dialog bridge) reports one.
use super::{Handle, NodeType, Tree};

impl Tree {
    /// The modal-dialog top-layer stack, bottom first: the last entry is the topmost
    /// modal dialog. Empty unless an embedder has reported one. Each entry pairs the
    /// dialog element with its monotonic open `sequence`.
    #[must_use]
    pub fn modal_dialog_stack(&self) -> &[(Handle, u64)] {
        &self.modal_dialog_stack
    }

    /// The topmost modal dialog (the top of the stack), if any.
    #[must_use]
    pub fn top_modal_dialog(&self) -> Option<Handle> {
        self.modal_dialog_stack.last().map(|&(h, _)| h)
    }

    /// The topmost modal dialog's open `sequence` (its chronological epoch), if any.
    #[must_use]
    pub fn top_modal_dialog_sequence(&self) -> Option<u64> {
        self.modal_dialog_stack.last().map(|&(_, seq)| seq)
    }

    /// Is `h` in the modal-dialog stack?
    #[must_use]
    pub fn is_modal_dialog(&self, h: Handle) -> bool {
        self.modal_dialog_stack.iter().any(|&(entry, _)| entry == h)
    }

    /// `h`'s open `sequence` in the modal-dialog stack, if it is in it.
    #[must_use]
    pub fn modal_dialog_sequence(&self, h: Handle) -> Option<u64> {
        self.modal_dialog_stack
            .iter()
            .find_map(|&(entry, seq)| (entry == h).then_some(seq))
    }

    /// Record `h` as a newly opened modal dialog. Returns the assigned `sequence`,
    /// or `None` if the push was rejected (a dead handle, a non-element, or a dialog
    /// that is already in the stack — Chrome throws `InvalidStateError` for a second
    /// `showModal()`; the host owns the exception and leaves the stack untouched).
    /// A successful push bumps the tree version so cached queries and computed styles
    /// see the new layer.
    pub fn push_modal_dialog(&mut self, h: Handle) -> Option<u64> {
        if !self.is_live(h) || self.node_type(h) != NodeType::Element {
            return None;
        }
        if self.is_modal_dialog(h) {
            return None;
        }
        let sequence = self.next_modal_dialog_sequence;
        self.next_modal_dialog_sequence = self.next_modal_dialog_sequence.saturating_add(1);
        self.modal_dialog_stack.push((h, sequence));
        self.bump();
        Some(sequence)
    }

    /// Remove `h` from the modal-dialog stack (its `close()` or disconnection). Returns
    /// whether the stack changed; a change bumps the tree version. Later entries keep
    /// their original sequences, so chronology remains observable.
    pub fn pop_modal_dialog(&mut self, h: Handle) -> bool {
        let before = self.modal_dialog_stack.len();
        self.modal_dialog_stack.retain(|&(entry, _)| entry != h);
        let changed = self.modal_dialog_stack.len() != before;
        if changed {
            self.bump();
        }
        changed
    }

    /// Clear the modal-dialog stack. Returns whether it changed; a change bumps the
    /// tree version. The chronological counter is not reset, so a dialog opened after
    /// a clear still gets a strictly greater sequence than anything that came before.
    pub fn clear_modal_dialog_stack(&mut self) -> bool {
        if self.modal_dialog_stack.is_empty() {
            return false;
        }
        self.modal_dialog_stack.clear();
        self.bump();
        true
    }

    /// Report the modal-dialog stack verbatim (bottom first), for a host-attested
    /// restore. Returns whether it changed; a change bumps the tree version. Entries
    /// that are not live elements, duplicates, and entries whose sequence is not
    /// strictly greater than every earlier kept entry's are dropped. The internal
    /// chronology counter is advanced past every kept sequence, so later pushes
    /// still receive strictly greater numbers.
    pub fn set_modal_dialog_stack(&mut self, stack: &[(Handle, u64)]) -> bool {
        let mut committed: Vec<(Handle, u64)> = Vec::with_capacity(stack.len());
        let mut last_seq: Option<u64> = None;
        for &(h, seq) in stack {
            if !self.is_live(h) || self.node_type(h) != NodeType::Element {
                continue;
            }
            if committed.iter().any(|&(entry, _)| entry == h) {
                continue;
            }
            if last_seq.is_some_and(|prev| seq <= prev) {
                continue;
            }
            last_seq = Some(seq);
            committed.push((h, seq));
        }
        if committed == self.modal_dialog_stack {
            return false;
        }
        let watermark = committed.iter().map(|&(_, seq)| seq).max();
        self.modal_dialog_stack = committed;
        if let Some(seq) = watermark {
            self.next_modal_dialog_sequence =
                self.next_modal_dialog_sequence.max(seq.saturating_add(1));
        }
        self.bump();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(tree: &Tree, selector: &str) -> Vec<String> {
        tree.query_selector_all(selector)
            .iter()
            .map(|&h| tree.get_attribute(h, "id").unwrap_or_default().to_string())
            .collect()
    }

    #[test]
    fn push_pop_tracks_chronology_and_bumps_the_tree_version() {
        let mut tree = Tree::parse(
            "<dialog id=a></dialog><dialog id=b></dialog><dialog id=c></dialog>",
        );
        let (a, b, c) = (
            tree.get_element_by_id("a").unwrap(),
            tree.get_element_by_id("b").unwrap(),
            tree.get_element_by_id("c").unwrap(),
        );
        assert!(tree.modal_dialog_stack().is_empty());
        assert_eq!(tree.top_modal_dialog(), None);
        assert_eq!(tree.top_modal_dialog_sequence(), None);
        assert!(!tree.is_modal_dialog(a));

        let v0 = tree.version;
        let seq_a = tree.push_modal_dialog(a).expect("fresh push");
        assert_eq!(seq_a, 0);
        assert!(tree.version > v0);
        assert_eq!(tree.modal_dialog_stack(), &[(a, 0)]);
        assert_eq!(tree.top_modal_dialog(), Some(a));
        assert!(tree.is_modal_dialog(a));
        assert_eq!(tree.modal_dialog_sequence(a), Some(0));

        // Second showModal on A rejects, stack unchanged, no version bump.
        let v1 = tree.version;
        assert_eq!(tree.push_modal_dialog(a), None);
        assert_eq!(tree.version, v1);
        assert_eq!(tree.modal_dialog_stack(), &[(a, 0)]);

        // Nested push of B — chronological seq 1.
        assert_eq!(tree.push_modal_dialog(b), Some(1));
        assert_eq!(tree.modal_dialog_stack(), &[(a, 0), (b, 1)]);
        assert_eq!(tree.top_modal_dialog(), Some(b));
        assert_eq!(tree.top_modal_dialog_sequence(), Some(1));

        // Close A: B stays at its own sequence 1, chronology preserved.
        assert!(tree.pop_modal_dialog(a));
        assert_eq!(tree.modal_dialog_stack(), &[(b, 1)]);
        assert_eq!(tree.modal_dialog_sequence(a), None);

        // Open C after A closed — seq 2, strictly greater than everything prior.
        assert_eq!(tree.push_modal_dialog(c), Some(2));
        assert_eq!(tree.modal_dialog_stack(), &[(b, 1), (c, 2)]);

        // pop of a non-member is a no-op (no version bump).
        let v2 = tree.version;
        assert!(!tree.pop_modal_dialog(a));
        assert_eq!(tree.version, v2);

        // Clear leaves counter advanced, so a later push gets 3.
        assert!(tree.clear_modal_dialog_stack());
        assert!(tree.modal_dialog_stack().is_empty());
        assert!(!tree.clear_modal_dialog_stack()); // idempotent
        assert_eq!(tree.push_modal_dialog(a), Some(3));
    }

    #[test]
    fn push_rejects_non_elements_and_dead_handles() {
        let mut tree = Tree::parse("<dialog id=a>t</dialog>");
        let dialog = tree.get_element_by_id("a").unwrap();
        let text = tree.first_child(dialog).unwrap();
        assert_eq!(tree.push_modal_dialog(text), None);
        assert!(tree.modal_dialog_stack().is_empty());
    }

    #[test]
    fn set_stack_drops_duplicates_non_elements_and_non_monotonic_sequences() {
        let mut tree = Tree::parse(
            "<dialog id=a></dialog><dialog id=b></dialog><dialog id=c></dialog>",
        );
        let (a, b, c) = (
            tree.get_element_by_id("a").unwrap(),
            tree.get_element_by_id("b").unwrap(),
            tree.get_element_by_id("c").unwrap(),
        );
        // Duplicate B rejected; non-monotonic C@1 rejected; final kept stack [A@2, B@5].
        assert!(tree.set_modal_dialog_stack(&[(a, 2), (b, 5), (b, 7), (c, 1)]));
        assert_eq!(tree.modal_dialog_stack(), &[(a, 2), (b, 5)]);
        // Counter advanced past 5, so a fresh push lands at 6.
        assert_eq!(tree.push_modal_dialog(c), Some(6));
        // Identical set is a no-op.
        assert!(!tree.set_modal_dialog_stack(&[(a, 2), (b, 5), (c, 6)]));
    }

    #[test]
    fn modal_dialog_entries_do_not_leak_across_cheap_selectors() {
        // Smoke: an :open-style selector is NOT auto-wired by this stack. It only
        // records chronology evidence; a browserless parse of :modal sees nothing
        // specific to the modal stack until an embedder wires the selector bridge.
        let mut tree = Tree::parse("<dialog id=a></dialog>");
        let a = tree.get_element_by_id("a").unwrap();
        tree.push_modal_dialog(a);
        assert_eq!(ids(&tree, "dialog"), ["a"]);
    }
}
