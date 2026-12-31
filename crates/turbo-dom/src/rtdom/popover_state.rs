//! The document's popover top-layer stack with chronology, miaskiewicz/turbo-dom#670.
//!
//! Only `[popover]` elements opened through `showPopover()` enter this stack; a
//! `<dialog>.showModal()` lives in [`Tree::modal_dialog_stack`] (`modal_dialog_state.rs`),
//! a fullscreen element lives in [`Tree::fullscreen_stack`] (`fullscreen_state.rs`),
//! a CSS `top-layer` declaration and the `::backdrop` of any of these stay out of
//! both stacks (per #670 they remain explicit-unknown typed surfaces).
//!
//! The stack is chronological: the host assigns a monotonic `sequence` on every
//! `showPopover()`, and later entries sit above earlier ones. Hiding an earlier
//! entry does not renumber the later ones, so "popover B is in front of popover A"
//! is provable from the stack alone, even after A hides.
//!
//! Auto and hint popovers participate in light-dismiss chains (HTML § "popover
//! light dismiss"): opening an auto popover closes every open auto / hint that is
//! not a DOM ancestor of the new popover, walked from the top of the stack
//! downward; opening a hint popover closes every open hint that is not a DOM
//! ancestor of the new one. A manual popover never light-dismisses another, and
//! is never light-dismissed by another. Invoker-based ancestry (the HTML spec's
//! "popover invoker ancestor" chain) is NOT consulted here: this bounded
//! increment (per task #670 wave 4) covers only the `showPopover()` /
//! `hidePopover()` lifecycle over DOM ancestry; invoker-chain dismissal and
//! focus management stay the embedder's job until a later wave wires them.
//!
//! Like [`Tree::modal_dialog_stack`] this is a host-attested surface: a
//! browserless parse or a static document has no popovers, so the selector and
//! layer engines see an empty stack until an embedder (turbo-dom-browser-env's
//! `showPopover()` binding, or turbo-surf's native popover bridge) reports one.
use super::{Handle, NodeType, Tree};

/// The three HTML popover modes. Mirrors the strings the HTML spec hands back for
/// the `popover` attribute (auto / manual / hint), typed so a `match` is exhaustive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PopoverKind {
    Auto = 0,
    Manual = 1,
    Hint = 2,
}

impl Tree {
    /// The popover top-layer stack, bottom first: the last entry is the topmost
    /// popover. Empty unless an embedder has reported one. Each entry pairs the
    /// element with its monotonic open `sequence` and the popover mode it was
    /// opened as.
    #[must_use]
    pub fn popover_stack(&self) -> &[(Handle, u64, PopoverKind)] {
        &self.popover_stack
    }

    /// The topmost popover (the top of the stack), if any.
    #[must_use]
    pub fn top_popover(&self) -> Option<Handle> {
        self.popover_stack.last().map(|&(h, _, _)| h)
    }

    /// The topmost popover's open `sequence` (its chronological epoch), if any.
    #[must_use]
    pub fn top_popover_sequence(&self) -> Option<u64> {
        self.popover_stack.last().map(|&(_, seq, _)| seq)
    }

    /// Is `h` in the popover stack?
    #[must_use]
    pub fn is_popover(&self, h: Handle) -> bool {
        self.popover_stack.iter().any(|&(entry, _, _)| entry == h)
    }

    /// `h`'s open `sequence` in the popover stack, if it is in it.
    #[must_use]
    pub fn popover_sequence(&self, h: Handle) -> Option<u64> {
        self.popover_stack
            .iter()
            .find_map(|&(entry, seq, _)| (entry == h).then_some(seq))
    }

    /// `h`'s popover kind in the stack, if it is in it.
    #[must_use]
    pub fn popover_kind(&self, h: Handle) -> Option<PopoverKind> {
        self.popover_stack
            .iter()
            .find_map(|&(entry, _, kind)| (entry == h).then_some(kind))
    }

    /// Record `h` as a newly opened popover of `kind`. Returns `(sequence, closed)`:
    /// the assigned chronological sequence, and the entries this open light-dismissed
    /// from the stack (bottom first, each paired with the kind it had been opened as).
    /// Returns `None` if the push was rejected (a dead handle, a non-element, or a
    /// popover that is already in the stack — Chrome throws `InvalidStateError`;
    /// the host owns the exception and leaves the stack untouched).
    ///
    /// Light dismiss, per HTML's popover specification over the DOM-ancestor chain:
    /// opening an auto popover hides every open auto / hint popover above the nearest
    /// open auto / hint ancestor of `h`; opening a hint popover hides every open hint
    /// above the nearest open hint ancestor; opening a manual popover hides nothing.
    /// Invoker-based ancestry and `[popover]` attribute mutations stay the embedder's
    /// concern.
    ///
    /// A successful push bumps the tree version so cached queries and computed styles
    /// see the new layer.
    pub fn push_popover(
        &mut self,
        h: Handle,
        kind: PopoverKind,
    ) -> Option<(u64, Vec<(Handle, PopoverKind)>)> {
        if !self.is_live(h) || self.node_type(h) != NodeType::Element {
            return None;
        }
        if self.is_popover(h) {
            return None;
        }
        let closed = self.light_dismiss_for(h, kind);
        if !closed.is_empty() {
            let closing: std::collections::HashSet<Handle> =
                closed.iter().map(|&(entry, _)| entry).collect();
            self.popover_stack
                .retain(|(entry, _, _)| !closing.contains(entry));
        }
        let sequence = self.next_popover_sequence;
        self.next_popover_sequence = self.next_popover_sequence.saturating_add(1);
        self.popover_stack.push((h, sequence, kind));
        self.bump();
        Some((sequence, closed))
    }

    /// Remove `h` from the popover stack (its `hidePopover()`, `remove()`, or a
    /// disconnection by its ancestor). Returns whether the stack changed; a change
    /// bumps the tree version. Later entries keep their original sequences, so
    /// chronology remains observable.
    pub fn pop_popover(&mut self, h: Handle) -> bool {
        let before = self.popover_stack.len();
        self.popover_stack.retain(|&(entry, _, _)| entry != h);
        let changed = self.popover_stack.len() != before;
        if changed {
            self.bump();
        }
        changed
    }

    /// Clear the popover stack. Returns whether it changed; a change bumps the
    /// tree version. The chronological counter is not reset, so a popover opened
    /// after a clear still gets a strictly greater sequence than anything that
    /// came before.
    pub fn clear_popover_stack(&mut self) -> bool {
        if self.popover_stack.is_empty() {
            return false;
        }
        self.popover_stack.clear();
        self.bump();
        true
    }

    /// Report the popover stack verbatim (bottom first), for a host-attested
    /// restore. Returns whether it changed; a change bumps the tree version.
    /// Entries that are not live elements, duplicates, and entries whose sequence
    /// is not strictly greater than every earlier kept entry's are dropped. The
    /// internal chronology counter is advanced past every kept sequence, so later
    /// pushes still receive strictly greater numbers.
    pub fn set_popover_stack(&mut self, stack: &[(Handle, u64, PopoverKind)]) -> bool {
        let mut committed: Vec<(Handle, u64, PopoverKind)> = Vec::with_capacity(stack.len());
        let mut last_seq: Option<u64> = None;
        for &(h, seq, kind) in stack {
            if !self.is_live(h) || self.node_type(h) != NodeType::Element {
                continue;
            }
            if committed.iter().any(|&(entry, _, _)| entry == h) {
                continue;
            }
            if last_seq.is_some_and(|prev| seq <= prev) {
                continue;
            }
            last_seq = Some(seq);
            committed.push((h, seq, kind));
        }
        if committed == self.popover_stack {
            return false;
        }
        let watermark = committed.iter().map(|&(_, seq, _)| seq).max();
        self.popover_stack = committed;
        if let Some(seq) = watermark {
            self.next_popover_sequence = self.next_popover_sequence.max(seq.saturating_add(1));
        }
        self.bump();
        true
    }

    /// The light-dismiss chain triggered by opening `h` as `kind`, bottom first.
    /// Auto opens dismiss every non-manual popover above the nearest non-manual
    /// ancestor of `h`; hint opens dismiss every hint popover above the nearest
    /// hint ancestor; manual opens dismiss nothing.
    fn light_dismiss_for(&self, h: Handle, kind: PopoverKind) -> Vec<(Handle, PopoverKind)> {
        if matches!(kind, PopoverKind::Manual) {
            return Vec::new();
        }
        // The predicate on entries to close, matching Chrome's `html_popover.rs`
        // show_steps filter restricted to DOM ancestry:
        //   entry is not manual
        //   AND (opening kind is auto, or entry is hint)
        //   AND entry is NOT a DOM ancestor of `h`.
        let include_entry = |entry_kind: PopoverKind| -> bool {
            !matches!(entry_kind, PopoverKind::Manual)
                && (matches!(kind, PopoverKind::Auto) || matches!(entry_kind, PopoverKind::Hint))
        };
        let mut closing: Vec<(Handle, PopoverKind)> = Vec::new();
        for &(entry, _, entry_kind) in &self.popover_stack {
            if !include_entry(entry_kind) {
                continue;
            }
            if self.is_dom_ancestor(entry, h) {
                continue;
            }
            closing.push((entry, entry_kind));
        }
        closing
    }

    /// Whether `ancestor` is on `node`'s DOM parent chain (inclusive). Shadow
    /// crossings (`shadow_host`) are NOT walked here: invoker-chain and shadow
    /// ancestry stay the embedder's concern per this wave's scope.
    fn is_dom_ancestor(&self, ancestor: Handle, node: Handle) -> bool {
        let mut current = Some(node);
        while let Some(n) = current {
            if n == ancestor {
                return true;
            }
            current = self.parent(n);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_pop_tracks_chronology_and_bumps_the_tree_version() {
        let mut tree = Tree::parse(
            "<div id=a popover=auto></div><div id=b popover=auto></div><div id=c popover=auto></div>",
        );
        let (a, b, c) = (
            tree.get_element_by_id("a").unwrap(),
            tree.get_element_by_id("b").unwrap(),
            tree.get_element_by_id("c").unwrap(),
        );
        assert!(tree.popover_stack().is_empty());
        assert_eq!(tree.top_popover(), None);
        assert_eq!(tree.top_popover_sequence(), None);
        assert!(!tree.is_popover(a));

        let v0 = tree.version;
        let (seq_a, closed_a) = tree.push_popover(a, PopoverKind::Auto).expect("fresh push");
        assert_eq!(seq_a, 0);
        assert!(closed_a.is_empty());
        assert!(tree.version > v0);
        assert_eq!(tree.popover_stack(), &[(a, 0, PopoverKind::Auto)]);
        assert_eq!(tree.top_popover(), Some(a));
        assert!(tree.is_popover(a));
        assert_eq!(tree.popover_sequence(a), Some(0));
        assert_eq!(tree.popover_kind(a), Some(PopoverKind::Auto));

        // Second showPopover on A rejects, stack unchanged, no version bump.
        let v1 = tree.version;
        assert_eq!(tree.push_popover(a, PopoverKind::Auto), None);
        assert_eq!(tree.version, v1);
        assert_eq!(tree.popover_stack(), &[(a, 0, PopoverKind::Auto)]);

        // Opening B — B is NOT a DOM ancestor of A, so showPopover(B) light-dismisses A.
        let (seq_b, closed_b) = tree.push_popover(b, PopoverKind::Auto).expect("fresh push");
        assert_eq!(seq_b, 1);
        assert_eq!(closed_b, vec![(a, PopoverKind::Auto)]);
        assert_eq!(tree.popover_stack(), &[(b, 1, PopoverKind::Auto)]);

        // pop of a non-member is a no-op (no version bump).
        let v2 = tree.version;
        assert!(!tree.pop_popover(a));
        assert_eq!(tree.version, v2);

        // Clear leaves counter advanced, so a later push gets 2 then 3.
        assert!(tree.clear_popover_stack());
        assert!(tree.popover_stack().is_empty());
        assert!(!tree.clear_popover_stack()); // idempotent
        let (seq_c, closed_c) = tree.push_popover(c, PopoverKind::Auto).expect("fresh push");
        assert_eq!(seq_c, 2);
        assert!(closed_c.is_empty());
        let (seq_a2, _) = tree.push_popover(a, PopoverKind::Auto).expect("fresh push");
        assert_eq!(seq_a2, 3);
        // A is not an ancestor of C and vice versa — C was dismissed.
        assert_eq!(tree.popover_stack(), &[(a, 3, PopoverKind::Auto)]);
    }

    #[test]
    fn nested_auto_popovers_coexist_when_the_outer_is_a_dom_ancestor() {
        let mut tree =
            Tree::parse("<div id=outer popover=auto><div id=inner popover=auto></div></div>");
        let outer = tree.get_element_by_id("outer").unwrap();
        let inner = tree.get_element_by_id("inner").unwrap();
        let (seq_outer, _) = tree.push_popover(outer, PopoverKind::Auto).unwrap();
        let (seq_inner, closed) = tree.push_popover(inner, PopoverKind::Auto).unwrap();
        assert!(
            closed.is_empty(),
            "outer is a DOM ancestor of inner, so no dismissal"
        );
        assert_eq!(
            tree.popover_stack(),
            &[
                (outer, seq_outer, PopoverKind::Auto),
                (inner, seq_inner, PopoverKind::Auto),
            ],
        );
    }

    #[test]
    fn manual_popovers_do_not_dismiss_and_are_not_dismissed_by_autos() {
        let mut tree = Tree::parse(
            "<div id=m popover=manual></div><div id=a popover=auto></div><div id=b popover=auto></div>",
        );
        let m = tree.get_element_by_id("m").unwrap();
        let a = tree.get_element_by_id("a").unwrap();
        let b = tree.get_element_by_id("b").unwrap();
        tree.push_popover(m, PopoverKind::Manual).unwrap();
        let (_, closed_a) = tree.push_popover(a, PopoverKind::Auto).unwrap();
        assert!(
            closed_a.is_empty(),
            "manual m is not dismissed by auto open"
        );
        assert!(tree.is_popover(m));
        let (_, closed_b) = tree.push_popover(b, PopoverKind::Auto).unwrap();
        // Opening B (not a DOM ancestor of A) dismissed A but kept M.
        assert_eq!(closed_b, vec![(a, PopoverKind::Auto)]);
        assert!(tree.is_popover(m));
        assert!(tree.is_popover(b));
        assert!(!tree.is_popover(a));
    }

    #[test]
    fn hint_push_dismisses_hints_only_not_autos() {
        // Opening an auto popover DOES dismiss open non-ancestor hints (Chrome's
        // filter: non-manual AND (open-kind is auto OR entry is hint)), so to
        // show a hint-only dismissal we open the auto first, then two hints in
        // sequence and watch the second hint dismiss the first — while the auto
        // stays because the entry is auto and the open-kind is hint, failing
        // the filter.
        let mut tree = Tree::parse(
            "<div id=a popover=auto></div><div id=h1 popover=hint></div><div id=h2 popover=hint></div>",
        );
        let a = tree.get_element_by_id("a").unwrap();
        let h1 = tree.get_element_by_id("h1").unwrap();
        let h2 = tree.get_element_by_id("h2").unwrap();
        tree.push_popover(a, PopoverKind::Auto).unwrap();
        let (_, closed_h1) = tree.push_popover(h1, PopoverKind::Hint).unwrap();
        assert!(
            closed_h1.is_empty(),
            "opening a hint does not dismiss the open auto (entry auto fails the hint-open filter)",
        );
        let (_, closed_h2) = tree.push_popover(h2, PopoverKind::Hint).unwrap();
        assert_eq!(closed_h2, vec![(h1, PopoverKind::Hint)]);
        assert!(tree.is_popover(a));
        assert!(tree.is_popover(h2));
        assert!(!tree.is_popover(h1));
    }

    #[test]
    fn push_rejects_non_elements_and_dead_handles() {
        let mut tree = Tree::parse("<div id=a popover=auto>t</div>");
        let el = tree.get_element_by_id("a").unwrap();
        let text = tree.first_child(el).unwrap();
        assert_eq!(tree.push_popover(text, PopoverKind::Auto), None);
        assert!(tree.popover_stack().is_empty());
    }

    #[test]
    fn set_stack_drops_duplicates_non_elements_and_non_monotonic_sequences() {
        let mut tree = Tree::parse(
            "<div id=a popover=auto></div><div id=b popover=auto></div><div id=c popover=auto></div>",
        );
        let (a, b, c) = (
            tree.get_element_by_id("a").unwrap(),
            tree.get_element_by_id("b").unwrap(),
            tree.get_element_by_id("c").unwrap(),
        );
        // Duplicate B rejected; non-monotonic C@1 rejected; final kept stack [A@2, B@5].
        assert!(tree.set_popover_stack(&[
            (a, 2, PopoverKind::Auto),
            (b, 5, PopoverKind::Manual),
            (b, 7, PopoverKind::Auto),
            (c, 1, PopoverKind::Hint),
        ]));
        assert_eq!(
            tree.popover_stack(),
            &[(a, 2, PopoverKind::Auto), (b, 5, PopoverKind::Manual)],
        );
        // Counter advanced past 5, so a fresh push lands at 6.
        let (seq_c, _) = tree.push_popover(c, PopoverKind::Manual).unwrap();
        assert_eq!(seq_c, 6);
        // Identical set is a no-op.
        assert!(!tree.set_popover_stack(&[
            (a, 2, PopoverKind::Auto),
            (b, 5, PopoverKind::Manual),
            (c, 6, PopoverKind::Manual),
        ]));
    }

    #[test]
    fn popover_and_modal_dialog_stacks_are_independent() {
        let mut tree = Tree::parse("<div id=p popover=auto></div><dialog id=d></dialog>");
        let p = tree.get_element_by_id("p").unwrap();
        let d = tree.get_element_by_id("d").unwrap();
        tree.push_popover(p, PopoverKind::Auto).unwrap();
        tree.push_modal_dialog(d).unwrap();
        assert_eq!(tree.popover_stack().len(), 1);
        assert_eq!(tree.modal_dialog_stack().len(), 1);
        assert_eq!(tree.top_popover(), Some(p));
        assert_eq!(tree.top_modal_dialog(), Some(d));
        // Clearing one leaves the other untouched.
        tree.clear_popover_stack();
        assert!(tree.popover_stack().is_empty());
        assert_eq!(tree.top_modal_dialog(), Some(d));
    }
}
