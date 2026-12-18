//! Owned evidence from the native painter's schedule for one layout snapshot.
//!
//! This is deliberately a single-document producer primitive. It does not claim
//! browser paint parity, visibility, compositor layers, or frame provenance.
use crate::layout::paint::PaintNode;
use crate::Fragment;
use std::collections::HashMap;

/// One fragment in the native back-to-front schedule. Indices refer to the
/// originating snapshot's fragments and remain valid only for that snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaintStackItem {
    pub fragment_index: usize,
    /// Paint-tree parent; this can differ from layout ancestry after promotion.
    pub paint_parent: Option<usize>,
    /// Fragment index of the nearest native context, including itself.
    pub context: usize,
    pub creates_context: bool,
    /// Clip-only ancestors replayed by the painter for a promoted participant.
    pub replayed_clips: Vec<usize>,
    /// Native fragment z-index. Applicability to CSS is not inferred here.
    pub native_z_index: Option<i32>,
}

/// The exact native schedule, not proof of occlusion or browser paint parity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaintStack {
    pub items: Vec<PaintStackItem>,
}

pub(super) fn capture(root: &Fragment) -> PaintStack {
    let mut indices = HashMap::new();
    super::geometry::index_storage(root, &mut indices);
    let tree = PaintNode::new(root);
    let mut items = Vec::with_capacity(indices.len());
    collect(
        &tree,
        None,
        indices[&std::ptr::from_ref(root)],
        &indices,
        &mut items,
    );
    PaintStack { items }
}

fn collect(
    node: &PaintNode<'_>,
    parent: Option<usize>,
    inherited_context: usize,
    indices: &HashMap<*const Fragment, usize>,
    items: &mut Vec<PaintStackItem>,
) {
    let index = indices[&std::ptr::from_ref(node.fragment)];
    let creates_context = parent.is_none() || node.fragment.creates_stacking_context();
    let context = if creates_context {
        index
    } else {
        inherited_context
    };
    items.push(PaintStackItem {
        fragment_index: index,
        paint_parent: parent,
        context,
        creates_context,
        replayed_clips: node
            .clips
            .iter()
            .map(|f| indices[&std::ptr::from_ref(*f)])
            .collect(),
        native_z_index: node.fragment.z_index,
    });
    for child in &node.children {
        collect(child, Some(index), context, indices, items);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FragmentContent, NodeId};

    fn fragment(id: u32, z: Option<i32>) -> Fragment {
        let mut f = Fragment::new(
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
        );
        f.is_positioned = true;
        f.z_index = z;
        f
    }

    #[test]
    fn schedule_records_promoted_and_atomic_contexts() {
        let mut root = fragment(0, None);
        let mut auto = fragment(1, None);
        auto.clip = Some(crate::layout::fragment::ClipRect {
            x: 0.0,
            y: 0.0,
            width: 5.0,
            height: 5.0,
            radii: crate::BorderRadii::ZERO,
        });
        auto.children.push(fragment(2, Some(100)));
        root.children = vec![auto, fragment(3, Some(1))];
        let stack = capture(&root);
        assert_eq!(
            stack
                .items
                .iter()
                .map(|x| x.fragment_index)
                .collect::<Vec<_>>(),
            [0, 1, 3, 2]
        );
        let promoted = stack.items.iter().find(|x| x.fragment_index == 2).unwrap();
        assert_eq!(promoted.paint_parent, Some(0));
        assert_eq!(promoted.context, 2);
        assert_eq!(promoted.native_z_index, Some(100));
        assert_eq!(promoted.replayed_clips, [1]);
        root.children[0].establishes_stacking_context = true;
        let atomic = capture(&root);
        let child = atomic
            .items
            .iter()
            .find(|x| x.native_z_index == Some(100))
            .unwrap();
        assert_ne!(child.paint_parent, Some(0));
        assert!(
            atomic
                .items
                .iter()
                .position(|x| x.native_z_index == Some(100))
                < atomic
                    .items
                    .iter()
                    .position(|x| x.native_z_index == Some(1))
        );
    }
}
