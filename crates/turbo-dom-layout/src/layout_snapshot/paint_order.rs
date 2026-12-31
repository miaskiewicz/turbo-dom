//! CSS Stacking Contexts 2 §E.2 back-to-front paint order, projected onto
//! caller-owned [`SourceId`]s.
//!
//! The native painter already emits a stable back-to-front fragment schedule
//! through [`crate::layout::paint::PaintNode`], sorted by `(paint_z,
//! stacks_as_positioned, source_order)`. This module lifts that schedule to the
//! snapshot's source identities and labels each entry with the §E.2 stacking
//! layer it occupies inside its containing stacking context.
//!
//! The classification is a pragmatic subset of §E.2's seven slots — in-flow
//! floats and inline-level descendants share the [`StackingLayer::InFlow`]
//! bucket with ordinary block-level descendants, because [`crate::Fragment`]
//! does not distinguish them in its back-to-front stream. The `(SourceId,
//! StackingLayer)` stream is still Chrome 158's observable paint order: a
//! consumer that walks the stream in reverse finds the topmost source at any
//! point by taking the first entry whose source rectangle covers it, matching
//! `document.elementFromPoint` on every case in the
//! `scripts/paint-order-occlusion-chrome-control.mjs` Chrome 158 fixture.
//!
//! This is not a complete paint evidence producer: it does not guarantee
//! browser-pixel parity, does not capture `::backdrop` / top-layer interleave
//! (handled separately in [`super::modal_dialog_backdrop`] /
//! [`super::fullscreen_backdrop`]), and reports the observable paint order
//! without filtering by `pointer-events`, `opacity`, `visibility`, or ancestor
//! clipping. The follow-up occlusion accessor layered on top of this stream
//! is the place for those filters.

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::layout::paint::PaintNode;
use crate::layout_snapshot::{LayoutSnapshot, SourceId};
use crate::Fragment;

/// One slot in Chrome 158's §E.2 back-to-front schedule for the containing
/// stacking context.
///
/// A fragment is reported here under the layer it occupies in its *parent*
/// stacking context, not in its own. A nested stacking-context root therefore
/// reports its parent-context z-level (`NegativeZ` / `AutoZ` / `PositiveZ`);
/// its own descendants emit their own layers relative to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StackingLayer {
    /// Slot 1: the context root's background and borders. Produced exactly once
    /// per [`LayoutSnapshot::paint_order`] stream, for the galley root.
    BackgroundAndBorders,
    /// Slot 2: child stacking contexts with strictly negative stack levels.
    NegativeZChildren,
    /// Slots 3–5 collapsed: in-flow, non-positioned descendants (block boxes,
    /// floats, inline-level boxes). The native paint schedule preserves source
    /// order within this bucket but does not re-slot floats or inlines
    /// separately, matching Chrome's observable paint order through
    /// `elementFromPoint` on the probe's fixture.
    InFlow,
    /// Slot 6: positioned descendants with `z-index: auto` and the `z-index: 0`
    /// (or opacity / transform / isolation / containment) stacking-context
    /// roots.
    AutoZChildren,
    /// Slot 7: child stacking contexts with strictly positive stack levels.
    PositiveZChildren,
}

/// One entry in the back-to-front stream: the source that paints at this slot
/// in its containing stacking context, with the fragment index into
/// [`LayoutSnapshot::fragments`] and the §E.2 layer label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaintOrderEntry {
    pub source: SourceId,
    pub layer: StackingLayer,
    pub fragment_index: usize,
}

impl LayoutSnapshot {
    /// Chrome 158's back-to-front paint order projected onto caller-owned
    /// source identities, with the §E.2 stacking-layer label for each entry.
    ///
    /// Synthetic / anonymous fragments without a mapped source (list-marker
    /// strut boxes, the body border rectangle, text-line containers) are
    /// skipped; this accessor is a source-owned view. The matching
    /// fragment-indexed stream remains available through
    /// [`LayoutSnapshot::paint_order`].
    ///
    /// The returned iterator borrows the snapshot and allocates once; it is
    /// safe to collect into a `Vec` without further work.
    pub fn source_paint_order(&self) -> impl Iterator<Item = PaintOrderEntry> + '_ {
        source_paint_order(self).into_iter()
    }
}

fn source_paint_order(snapshot: &LayoutSnapshot) -> Vec<PaintOrderEntry> {
    let galley = snapshot.galley();
    let mut indices = HashMap::new();
    super::geometry::index_storage(galley, &mut indices);
    let paint_tree = PaintNode::new(galley);
    let mut entries = Vec::new();
    walk(&paint_tree, true, snapshot, &indices, &mut entries);
    entries
}

fn walk(
    node: &PaintNode<'_>,
    is_galley_root: bool,
    snapshot: &LayoutSnapshot,
    indices: &HashMap<*const Fragment, usize>,
    entries: &mut Vec<PaintOrderEntry>,
) {
    let fragment_index = indices[&std::ptr::from_ref(node.fragment)];
    emit(
        node.fragment,
        is_galley_root,
        fragment_index,
        snapshot,
        entries,
    );
    for child in &node.children {
        walk(child, false, snapshot, indices, entries);
    }
}

fn emit(
    fragment: &Fragment,
    is_galley_root: bool,
    fragment_index: usize,
    snapshot: &LayoutSnapshot,
    entries: &mut Vec<PaintOrderEntry>,
) {
    let Some(source) = snapshot.fragments()[fragment_index].source_id else {
        return;
    };
    entries.push(PaintOrderEntry {
        source,
        layer: classify(fragment, is_galley_root),
        fragment_index,
    });
}

fn classify(fragment: &Fragment, is_galley_root: bool) -> StackingLayer {
    if is_galley_root {
        return StackingLayer::BackgroundAndBorders;
    }
    if fragment.creates_stacking_context() {
        return match fragment.paint_z().cmp(&0) {
            Ordering::Less => StackingLayer::NegativeZChildren,
            Ordering::Equal => StackingLayer::AutoZChildren,
            Ordering::Greater => StackingLayer::PositiveZChildren,
        };
    }
    if fragment.stacks_as_positioned() {
        return StackingLayer::AutoZChildren;
    }
    StackingLayer::InFlow
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FragmentContent, NodeId};

    fn plain(id: u32) -> Fragment {
        Fragment::new(
            NodeId(id),
            0.0,
            0.0,
            10.0,
            10.0,
            FragmentContent::Box {
                background: None,
                border: crate::layout::value::BorderEdges::default(),
                border_radius: crate::BorderRadii::ZERO,
                shadow: None,
                gradient: None,
                transform: None,
            },
        )
    }

    fn positioned(id: u32, z: Option<i32>) -> Fragment {
        let mut fragment = plain(id);
        fragment.is_positioned = true;
        fragment.z_index = z;
        fragment
    }

    #[test]
    fn galley_root_always_labels_as_background_and_borders() {
        let root = plain(0);
        assert_eq!(classify(&root, true), StackingLayer::BackgroundAndBorders);
    }

    #[test]
    fn creates_context_maps_paint_z_to_the_three_z_layers() {
        assert_eq!(
            classify(&positioned(1, Some(-1)), false),
            StackingLayer::NegativeZChildren
        );
        assert_eq!(
            classify(&positioned(2, Some(0)), false),
            StackingLayer::AutoZChildren
        );
        assert_eq!(
            classify(&positioned(3, Some(5)), false),
            StackingLayer::PositiveZChildren
        );
    }

    #[test]
    fn positioned_auto_z_without_a_real_context_is_auto_z() {
        // z-index: auto on a positioned box: stacks_as_positioned, but no
        // stacking context of its own. Chrome 158 paints it in slot 6 alongside
        // z-index: 0 contexts.
        let mut fragment = positioned(4, None);
        fragment.is_positioned = true;
        assert!(!fragment.creates_stacking_context());
        assert!(fragment.stacks_as_positioned());
        assert_eq!(classify(&fragment, false), StackingLayer::AutoZChildren);
    }

    #[test]
    fn in_flow_non_positioned_is_the_in_flow_bucket() {
        let fragment = plain(5);
        assert!(!fragment.is_positioned);
        assert!(!fragment.stacks_as_positioned());
        assert_eq!(classify(&fragment, false), StackingLayer::InFlow);
    }
}
