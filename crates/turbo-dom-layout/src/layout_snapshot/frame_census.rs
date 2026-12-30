//! Snapshot accessors over the host-attested frame census
//! (miaskiewicz/turbo-dom#670 wave 5: frame-aware layer + visibility).
//!
//! turbo-dom owns the live census on the `Tree`; the layout snapshot captures
//! an `Arc<FrameCensus>` of it at build time (see `live.rs`) so a layout
//! consumer observes exactly one point in time. These accessors are thin
//! typed views on that capture: the full identity surface stays in turbo-dom.

use super::LayoutSnapshot;
use turbo_dom::{FrameCensus, FrameCensusEntry, FrameEpoch, FrameId, FrameStatus};

/// A read-only typed placeholder for a frame whose live content is not
/// accessible at capture time. See [`LayoutSnapshot::frame_placeholder`].
#[derive(Debug, Clone, PartialEq)]
pub struct FramePlaceholder<'a> {
    pub frame_id: FrameId,
    pub epoch: FrameEpoch,
    pub parent: Option<FrameId>,
    pub status: FrameStatus,
    pub origin: &'a turbo_dom::Origin,
}

impl LayoutSnapshot {
    /// The document's lifecycle epoch at capture time.
    #[must_use]
    pub fn frame_epoch(&self) -> FrameEpoch {
        self.frame_census().document_epoch
    }

    /// Every frame record captured in snapshot id order (root first).
    #[must_use]
    pub fn frame_entries(&self) -> &[FrameCensusEntry] {
        &self.frame_census().entries
    }

    /// The root frame's captured record.
    #[must_use]
    pub fn root_frame_entry(&self) -> &FrameCensusEntry {
        self.frame_census().root_entry()
    }

    /// The captured record for a given frame id, if any.
    #[must_use]
    pub fn frame_entry(&self, id: FrameId) -> Option<&FrameCensusEntry> {
        self.frame_census().entry(id)
    }

    /// Captured frame ids that are not accessible: cross-origin, detached,
    /// navigating or removed — the kinds a paint/hit consumer must treat
    /// as opaque placeholders rather than live subtrees.
    #[must_use]
    pub fn frame_placeholders(&self) -> Vec<FramePlaceholder<'_>> {
        collect_placeholders(self.frame_census())
    }

    /// The captured placeholder for a given frame id, if the frame is in
    /// one of the inaccessible statuses (cross-origin / detached /
    /// navigating / removed). Returns `None` when the frame is accessible
    /// or when the id is unknown.
    #[must_use]
    pub fn frame_placeholder(&self, id: FrameId) -> Option<FramePlaceholder<'_>> {
        let entry = self.frame_census().entry(id)?;
        placeholder_for(entry)
    }

    /// Captured frame ids whose content fields are set (accessible).
    #[must_use]
    pub fn accessible_frames(&self) -> Vec<FrameId> {
        self.frame_census()
            .entries
            .iter()
            .filter(|e| e.status.is_accessible())
            .map(|e| e.frame_id)
            .collect()
    }

    /// The captured frame's content-origin mapped to root-viewport
    /// coordinates (the top-left of its content box in the root frame's
    /// coordinate space). `None` when the frame is not accessible or
    /// derivation has not populated its geometry.
    #[must_use]
    pub fn frame_root_viewport_coord(&self, id: FrameId) -> Option<[f64; 2]> {
        self.frame_census().entry(id)?.root_viewport_coord
    }

    /// The affine that maps a point in the given frame's scrolled content
    /// coordinates to root-viewport coordinates. `None` when the frame is
    /// not accessible or derivation has not run yet.
    #[must_use]
    pub fn frame_scroll_mapping(&self, id: FrameId) -> Option<[f64; 6]> {
        self.frame_census().entry(id)?.scroll_mapping
    }

    /// The iframe's embedding border geometry (widths + corner radii) as
    /// reported by the host. `None` for the root and for frames whose
    /// host has not reported a border.
    #[must_use]
    pub fn frame_embedding_border(
        &self,
        id: FrameId,
    ) -> Option<turbo_dom::FrameEmbeddingBorder> {
        self.frame_census().entry(id)?.embedding_border
    }

    /// The composed ancestor clip chain for the given frame in
    /// root-viewport coordinates, outermost first. Returns an empty slice
    /// for the root, a frame the host has not described, or an unknown
    /// id.
    #[must_use]
    pub fn frame_clip_chain(&self, id: FrameId) -> &[turbo_dom::FrameClip] {
        match self.frame_census().entry(id) {
            Some(e) => &e.clip_chain,
            None => &[],
        }
    }
}

fn placeholder_for(entry: &FrameCensusEntry) -> Option<FramePlaceholder<'_>> {
    if entry.status.is_accessible() {
        return None;
    }
    Some(FramePlaceholder {
        frame_id: entry.frame_id,
        epoch: entry.epoch,
        parent: entry.parent,
        status: entry.status,
        origin: &entry.origin,
    })
}

fn collect_placeholders(census: &FrameCensus) -> Vec<FramePlaceholder<'_>> {
    census.entries.iter().filter_map(placeholder_for).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::literal::{tree, Node};
    use crate::{
        build_cascade,
        layout_snapshot::{snapshot_html_live_tree_with_text, SnapshotInputs},
        style::TokenSet,
        Diagnostics, FontRegistry, ImageCtx, NoImages,
    };
    use std::sync::Arc;
    use turbo_dom::{FrameCensus, FrameCensusEntry, FrameClip, Origin, Tree};

    fn blank_snapshot() -> super::LayoutSnapshot {
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        let nodes = [Node::Text("ab".into())];
        snapshot_html_live_tree_with_text(
            &tree(&nodes).input(),
            &[],
            &build_cascade("", "", TokenSet::default()),
            &SnapshotInputs {
                width: 80.0,
                height: 40.0,
                fonts: &fonts,
                images: &images,
            },
            &mut Diagnostics::default(),
        )
        .unwrap()
    }

    #[test]
    fn default_snapshot_has_root_only_census() {
        let snap = blank_snapshot();
        assert_eq!(snap.frame_entries().len(), 1);
        assert_eq!(snap.root_frame_entry().frame_id, FrameId::root());
        assert_eq!(snap.frame_epoch(), FrameEpoch(0));
        assert!(snap.frame_placeholders().is_empty());
        assert_eq!(snap.accessible_frames(), vec![FrameId::root()]);
        assert!(snap.frame_placeholder(FrameId(42)).is_none());
        assert!(snap.frame_entry(FrameId::root()).is_some());
    }

    #[test]
    fn install_a_populated_census_and_read_it_back() {
        let mut tree = Tree::parse("<iframe id=a></iframe><iframe id=b></iframe>");
        let a = tree.get_element_by_id("a").unwrap();
        let b = tree.get_element_by_id("b").unwrap();
        let id_a = tree
            .register_frame(FrameId::root(), a, Origin::Opaque)
            .unwrap();
        let id_b = tree
            .register_frame(
                FrameId::root(),
                b,
                Origin::Tuple {
                    scheme: "https".into(),
                    host: "x.test".into(),
                    port: None,
                },
            )
            .unwrap();
        tree.update_frame(
            id_a,
            turbo_dom::FrameUpdate {
                status: Some(FrameStatus::Accessible),
                transform_from_root: Some(Some([1.0, 0.0, 0.0, 1.0, 10.0, 20.0])),
                scroll_offset: Some(Some([0.0, 0.0])),
                content_viewport_size: Some(Some([300.0, 200.0])),
                clip_chain: Some(vec![FrameClip {
                    rect: [0.0, 0.0, 300.0, 200.0],
                    from_scroll: false,
                    radii: [[0.0, 0.0]; 4],
                }]),
                ..turbo_dom::FrameUpdate::default()
            },
        );
        tree.update_frame(
            id_b,
            turbo_dom::FrameUpdate {
                status: Some(FrameStatus::CrossOrigin),
                ..turbo_dom::FrameUpdate::default()
            },
        );
        let mut snap = blank_snapshot();
        snap.set_frame_census(tree.frame_census());
        assert_eq!(snap.frame_entries().len(), 3);
        assert_eq!(snap.accessible_frames(), vec![FrameId::root(), id_a]);
        let placeholders = snap.frame_placeholders();
        assert_eq!(placeholders.len(), 1);
        assert_eq!(placeholders[0].frame_id, id_b);
        assert_eq!(placeholders[0].status, FrameStatus::CrossOrigin);
        assert!(placeholders[0].origin.is_tuple());
        assert!(snap.frame_placeholder(id_a).is_none());
        assert!(snap.frame_placeholder(id_b).is_some());
        assert!(snap.frame_epoch().0 > 0);
    }

    #[test]
    fn snapshot_exposes_derived_cross_frame_geometry() {
        // Nested two-level frame tree: outer at (40, 60) + translate(20, 10)
        // in root, inner at (5, 5) inside outer. Derivation composes.
        let mut tree = Tree::parse("<iframe id=a></iframe><iframe id=b></iframe>");
        let a = tree.get_element_by_id("a").unwrap();
        let b = tree.get_element_by_id("b").unwrap();
        let outer = tree
            .register_frame(FrameId::root(), a, Origin::Opaque)
            .unwrap();
        let inner = tree.register_frame(outer, b, Origin::Opaque).unwrap();
        tree.update_frame(
            outer,
            turbo_dom::FrameUpdate {
                status: Some(FrameStatus::Accessible),
                scroll_offset: Some(Some([0.0, 0.0])),
                content_viewport_size: Some(Some([400.0, 300.0])),
                local_embedding_rect: Some(Some([40.0, 60.0, 400.0, 300.0])),
                local_transform: Some(Some([1.0, 0.0, 0.0, 1.0, 20.0, 10.0])),
                ..turbo_dom::FrameUpdate::default()
            },
        );
        tree.update_frame(
            inner,
            turbo_dom::FrameUpdate {
                status: Some(FrameStatus::Accessible),
                scroll_offset: Some(Some([0.0, 0.0])),
                content_viewport_size: Some(Some([100.0, 100.0])),
                local_embedding_rect: Some(Some([5.0, 5.0, 100.0, 100.0])),
                ..turbo_dom::FrameUpdate::default()
            },
        );
        tree.derive_frame_geometry();
        let mut snap = blank_snapshot();
        snap.set_frame_census(tree.frame_census());
        // Outer content origin in root viewport = (40 + 20, 60 + 10) = (60, 70).
        assert_eq!(snap.frame_root_viewport_coord(outer), Some([60.0, 70.0]));
        // Inner content origin = outer + (5, 5) = (65, 75).
        assert_eq!(snap.frame_root_viewport_coord(inner), Some([65.0, 75.0]));
        // Inner clip chain: outer's clip + inner's clip.
        assert_eq!(snap.frame_clip_chain(inner).len(), 2);
        // Scroll mapping: same as transform_from_root when scroll is zero.
        let sm = snap.frame_scroll_mapping(inner).unwrap();
        assert!((sm[4] - 65.0).abs() < 1e-9);
        assert!((sm[5] - 75.0).abs() < 1e-9);
    }

    #[test]
    fn placeholder_covers_every_non_accessible_status() {
        let mut census = FrameCensus::new();
        for (id, status) in [
            (1u64, FrameStatus::CrossOrigin),
            (2, FrameStatus::Detached),
            (3, FrameStatus::Navigating),
            (4, FrameStatus::Removed),
        ] {
            census.entries.push(FrameCensusEntry {
                frame_id: FrameId(id),
                epoch: FrameEpoch(id),
                parent: Some(FrameId::root()),
                origin: Origin::Opaque,
                status,
                transform_from_root: None,
                scroll_offset: None,
                content_viewport_size: None,
                clip_chain: Vec::new(),
                local_embedding_rect: None,
                local_transform: None,
                embedding_border: None,
                root_viewport_coord: None,
                scroll_mapping: None,
            });
        }
        let mut snap = blank_snapshot();
        snap.set_frame_census(Arc::new(census));
        let placeholders = snap.frame_placeholders();
        assert_eq!(placeholders.len(), 4);
        for ph in &placeholders {
            assert!(!ph.status.is_accessible());
            assert_eq!(ph.parent, Some(FrameId::root()));
        }
        // The root is accessible and never a placeholder.
        assert!(snap.frame_placeholder(FrameId::root()).is_none());
        assert_eq!(snap.accessible_frames(), vec![FrameId::root()]);
    }
}
