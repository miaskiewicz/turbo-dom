//! The document's fullscreen top-layer entry with chronology, miaskiewicz/turbo-dom#670.
//!
//! Chrome's Fullscreen API at the document level reduces to "zero or one" element:
//! `document.fullscreenElement` is either null or a single element, and a nested
//! `requestFullscreen()` on a different element REPLACES the previous entry rather than
//! stacking on top of it. This mirrors that contract as a single-slot `(Handle, sequence)`
//! box with a strictly monotonic `sequence`, so an observer can prove "the current
//! fullscreen is a later entry than the earlier one that got replaced" even after the
//! earlier one is gone.
//!
//! This is the top-layer paint-order evidence surface. It is orthogonal to
//! [`Tree::fullscreen_stack`] (`fullscreen_state.rs`), which serves the
//! `:fullscreen` / `:-webkit-full-screen-ancestor` selectors; the older stack keeps
//! its multi-entry shape for nested fullscreen contexts and is managed independently
//! by the host. The top-layer surface is pure chronology for #670's paint-order
//! evidence (alongside [`Tree::modal_dialog_stack`] and [`Tree::popover_stack`]).
//!
//! Like the modal-dialog and popover surfaces this is host-attested: a browserless
//! parse or a static document has no fullscreen entry, so the top layer sees nothing
//! until an embedder (turbo-dom-browser-env's `requestFullscreen()` binding, or a
//! native fullscreen bridge) reports one.
use super::{Handle, NodeType, Tree};

impl Tree {
    /// The fullscreen top-layer entry: `Some((element, sequence))` when the host has
    /// put an element in fullscreen; `None` otherwise. At most one entry at any time.
    #[must_use]
    pub fn fullscreen_top_layer(&self) -> Option<(Handle, u64)> {
        self.fullscreen_top_layer
    }

    /// The fullscreen top-layer element, if any.
    #[must_use]
    pub fn fullscreen_top_layer_element(&self) -> Option<Handle> {
        self.fullscreen_top_layer.map(|(h, _)| h)
    }

    /// The fullscreen top-layer entry's sequence (its chronological epoch), if any.
    /// Strictly greater than every earlier entry's sequence, even across replacements.
    #[must_use]
    pub fn fullscreen_top_layer_sequence(&self) -> Option<u64> {
        self.fullscreen_top_layer.map(|(_, seq)| seq)
    }

    /// Is `h` the current fullscreen top-layer element?
    #[must_use]
    pub fn is_fullscreen_top_layer_element(&self, h: Handle) -> bool {
        self.fullscreen_top_layer
            .is_some_and(|(entry, _)| entry == h)
    }

    /// Record `h` as the fullscreen top-layer element. Returns the assigned sequence,
    /// or `None` if the request was rejected (a dead handle, a non-element, or `h` is
    /// already the current entry — Chrome resolves that `requestFullscreen()` without
    /// changing the element; the host owns the IDL promise and leaves the entry
    /// untouched).
    ///
    /// A fresh element REPLACES any previous entry: Chrome's document-level
    /// `fullscreenElement` is strictly zero or one, so a nested `requestFullscreen()`
    /// on a different element supersedes the earlier one. The replaced element's
    /// sequence is dropped; the new entry gets a strictly greater sequence than
    /// anything that came before, so chronology remains provable from the entry
    /// alone.
    ///
    /// A successful push bumps the tree version so cached queries and computed
    /// styles see the new top layer.
    pub fn enter_fullscreen_top_layer(&mut self, h: Handle) -> Option<u64> {
        if !self.is_live(h) || self.node_type(h) != NodeType::Element {
            return None;
        }
        if self.is_fullscreen_top_layer_element(h) {
            return None;
        }
        let sequence = self.next_fullscreen_top_layer_sequence;
        self.next_fullscreen_top_layer_sequence =
            self.next_fullscreen_top_layer_sequence.saturating_add(1);
        self.fullscreen_top_layer = Some((h, sequence));
        self.bump();
        Some(sequence)
    }

    /// Clear the fullscreen top-layer entry (its `exitFullscreen()`, or a
    /// disconnection by its ancestor). Returns whether the entry changed; a change
    /// bumps the tree version. The chronological counter is not reset, so a later
    /// `enter_fullscreen_top_layer` still gets a strictly greater sequence than
    /// anything that came before.
    pub fn exit_fullscreen_top_layer(&mut self) -> bool {
        if self.fullscreen_top_layer.is_none() {
            return false;
        }
        self.fullscreen_top_layer = None;
        self.bump();
        true
    }

    /// Report the fullscreen top-layer entry verbatim, for a host-attested restore.
    /// Returns whether it changed; a change bumps the tree version. A proposed entry
    /// whose handle is not a live element is dropped; the resulting state is `None`
    /// if the only proposed entry was rejected. The internal chronology counter is
    /// advanced past the kept sequence, so later pushes still receive strictly
    /// greater numbers.
    pub fn set_fullscreen_top_layer(&mut self, entry: Option<(Handle, u64)>) -> bool {
        let committed =
            entry.filter(|&(h, _)| self.is_live(h) && self.node_type(h) == NodeType::Element);
        if committed == self.fullscreen_top_layer {
            return false;
        }
        if let Some((_, seq)) = committed {
            self.next_fullscreen_top_layer_sequence = self
                .next_fullscreen_top_layer_sequence
                .max(seq.saturating_add(1));
        }
        self.fullscreen_top_layer = committed;
        self.bump();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_and_exit_tracks_chronology_and_bumps_the_tree_version() {
        let mut tree = Tree::parse("<div id=a></div><div id=b></div><div id=c></div>");
        let (a, b, c) = (
            tree.get_element_by_id("a").unwrap(),
            tree.get_element_by_id("b").unwrap(),
            tree.get_element_by_id("c").unwrap(),
        );
        assert_eq!(tree.fullscreen_top_layer(), None);
        assert_eq!(tree.fullscreen_top_layer_element(), None);
        assert_eq!(tree.fullscreen_top_layer_sequence(), None);
        assert!(!tree.is_fullscreen_top_layer_element(a));

        let v0 = tree.version;
        let seq_a = tree.enter_fullscreen_top_layer(a).expect("fresh enter");
        assert_eq!(seq_a, 0);
        assert!(tree.version > v0);
        assert_eq!(tree.fullscreen_top_layer(), Some((a, 0)));
        assert_eq!(tree.fullscreen_top_layer_element(), Some(a));
        assert_eq!(tree.fullscreen_top_layer_sequence(), Some(0));
        assert!(tree.is_fullscreen_top_layer_element(a));

        // Second requestFullscreen on A: no change, no version bump.
        let v1 = tree.version;
        assert_eq!(tree.enter_fullscreen_top_layer(a), None);
        assert_eq!(tree.version, v1);
        assert_eq!(tree.fullscreen_top_layer(), Some((a, 0)));

        // Request on B replaces A: new sequence strictly greater.
        let seq_b = tree.enter_fullscreen_top_layer(b).expect("replace");
        assert_eq!(seq_b, 1);
        assert_eq!(tree.fullscreen_top_layer(), Some((b, 1)));
        assert!(!tree.is_fullscreen_top_layer_element(a));
        assert!(tree.is_fullscreen_top_layer_element(b));

        // Exit clears the entry; a later enter still gets a strictly greater seq.
        assert!(tree.exit_fullscreen_top_layer());
        assert_eq!(tree.fullscreen_top_layer(), None);
        assert!(!tree.exit_fullscreen_top_layer()); // idempotent
        let seq_c = tree
            .enter_fullscreen_top_layer(c)
            .expect("fresh after exit");
        assert_eq!(seq_c, 2);
        assert_eq!(tree.fullscreen_top_layer(), Some((c, 2)));
    }

    #[test]
    fn enter_rejects_non_elements_and_dead_handles() {
        let mut tree = Tree::parse("<div id=a>t</div>");
        let el = tree.get_element_by_id("a").unwrap();
        let text = tree.first_child(el).unwrap();
        assert_eq!(tree.enter_fullscreen_top_layer(text), None);
        assert_eq!(tree.fullscreen_top_layer(), None);
    }

    #[test]
    fn set_fullscreen_top_layer_drops_non_elements_and_advances_the_counter() {
        let mut tree = Tree::parse("<div id=a></div><div id=b></div>");
        let a = tree.get_element_by_id("a").unwrap();
        let b = tree.get_element_by_id("b").unwrap();
        // Host-attested restore at sequence 5 for A.
        assert!(tree.set_fullscreen_top_layer(Some((a, 5))));
        assert_eq!(tree.fullscreen_top_layer(), Some((a, 5)));
        // Idempotent.
        assert!(!tree.set_fullscreen_top_layer(Some((a, 5))));
        // Counter advanced past 5, so a fresh enter lands at 6.
        let seq_b = tree.enter_fullscreen_top_layer(b).unwrap();
        assert_eq!(seq_b, 6);
        // A text node is dropped — state becomes None.
        let text_parent = tree.create_element("div");
        tree.append_child(tree.root(), text_parent);
        let text = tree.create_text_node("x");
        tree.append_child(text_parent, text);
        assert!(tree.set_fullscreen_top_layer(Some((text, 9))));
        assert_eq!(tree.fullscreen_top_layer(), None);
    }

    #[test]
    fn fullscreen_top_layer_is_independent_from_the_selector_stack() {
        // Smoke: the top-layer entry does not feed into `:fullscreen`, which is
        // served by the host-attested `fullscreen_stack` surface (`fullscreen_state.rs`).
        let mut tree = Tree::parse("<div id=a></div>");
        let a = tree.get_element_by_id("a").unwrap();
        tree.enter_fullscreen_top_layer(a);
        assert_eq!(tree.query_selector_all(":fullscreen").len(), 0);
        assert!(tree.fullscreen_stack().is_empty());
    }

    #[test]
    fn fullscreen_top_layer_and_modal_dialog_and_popover_coexist() {
        let mut tree =
            Tree::parse("<div id=f></div><div id=p popover=auto></div><dialog id=d></dialog>");
        let f = tree.get_element_by_id("f").unwrap();
        let p = tree.get_element_by_id("p").unwrap();
        let d = tree.get_element_by_id("d").unwrap();
        tree.enter_fullscreen_top_layer(f).unwrap();
        tree.push_popover(p, crate::PopoverKind::Auto).unwrap();
        tree.push_modal_dialog(d).unwrap();
        assert_eq!(tree.fullscreen_top_layer_element(), Some(f));
        assert_eq!(tree.top_popover(), Some(p));
        assert_eq!(tree.top_modal_dialog(), Some(d));
        // Clearing one leaves the others untouched.
        assert!(tree.exit_fullscreen_top_layer());
        assert_eq!(tree.fullscreen_top_layer(), None);
        assert_eq!(tree.top_popover(), Some(p));
        assert_eq!(tree.top_modal_dialog(), Some(d));
    }
}
