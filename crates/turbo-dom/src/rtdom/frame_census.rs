//! The document's host-attested frame census with a monotonic lifecycle epoch
//! (miaskiewicz/turbo-dom#670 wave 5: frame-aware layer + visibility).
//!
//! A frame is a nested browsing context (an `<iframe>`, `<frame>`, `<embed>`
//! or `<object>` whose resource is a navigable) plus the top-level document
//! itself. Chrome 158 keeps a per-document record of every such frame: each
//! has an opaque identity, an origin, a lifecycle status (accessible,
//! cross-origin, detached, navigating or removed), and when accessible a
//! cached geometry (transform from the root frame, scroll offset of the
//! containing scroller chain, content viewport size and clip chain).
//!
//! turbo-dom records the SAME surface as a host-attested [`FrameCensus`] on
//! the [`Tree`]. A browserless parse or a static document has no frames
//! beyond the root entry; an embedder (turbo-dom-browser-env's native-side
//! bridge, or turbo-surf's real multi-process host) reports frames through
//! the fine-grained [`Tree::register_frame`] / [`Tree::update_frame`] /
//! [`Tree::navigate_frame`] / [`Tree::remove_frame`] API. The census is kept
//! in an [`Arc`] so a layout snapshot capture is cheap; every mutation bumps
//! the document's [`FrameEpoch`] and the tree version counter, so cached
//! queries and computed styles observe the change.
//!
//! Identity is stable across navigation and adoption: a navigation updates
//! status and origin on the SAME [`FrameId`] without renumbering it, and a
//! removed frame keeps its id reserved so a late host reference cannot alias
//! a later-registered frame.
//!
//! The root frame always exists. Its [`FrameId::root`] is handed out before
//! an embedder reports anything, so a static document's selector/layout path
//! can always ask `tree.frame_census().root_entry()`.
use std::sync::Arc;

use super::{Handle, NodeType, Tree};

/// The id of a frame. `0` is the document's root frame; later frames receive
/// strictly greater ids in registration order. A removed frame's id is NOT
/// reissued: Chrome keeps the id reserved so a late host reference cannot
/// alias a newer frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FrameId(pub u64);

impl FrameId {
    /// The root (top-level) frame's id. Always `FrameId(0)`.
    #[must_use]
    pub const fn root() -> Self {
        FrameId(0)
    }

    /// Is this the root frame?
    #[must_use]
    pub const fn is_root(self) -> bool {
        self.0 == 0
    }
}

/// A monotonic per-document counter advanced on every census mutation. A
/// snapshot capture records it alongside the census so a later consumer can
/// see that it observed state at exactly one point in time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FrameEpoch(pub u64);

impl FrameEpoch {
    /// The initial epoch: `0`. Fresh documents start here.
    #[must_use]
    pub const fn initial() -> Self {
        FrameEpoch(0)
    }
}

/// A frame's origin. Chrome's "tuple origin" (scheme / host / port) and
/// "opaque origin" (an unforgeable unit, e.g. for `data:` / sandboxed /
/// `about:blank` frames that inherit nothing) are the two kinds.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Origin {
    /// Scheme + host + optional default port. Chrome serializes
    /// `"https://example.test"` or `"https://example.test:8443"`.
    Tuple {
        scheme: String,
        host: String,
        port: Option<u16>,
    },
    /// An opaque origin: no scheme/host, never same-origin with any other
    /// value. Chrome assigns this to `data:` URLs, sandboxed documents
    /// without `allow-same-origin`, and inherits it from the opener on
    /// `about:blank` where applicable.
    Opaque,
}

impl Origin {
    /// Is this a tuple origin?
    #[must_use]
    pub const fn is_tuple(&self) -> bool {
        matches!(self, Origin::Tuple { .. })
    }

    /// Is this the opaque origin?
    #[must_use]
    pub const fn is_opaque(&self) -> bool {
        matches!(self, Origin::Opaque)
    }

    /// Would Chrome treat `self` and `other` as same-origin? Opaque origins
    /// are never same-origin with any value, including themselves.
    #[must_use]
    pub fn same_origin(&self, other: &Origin) -> bool {
        match (self, other) {
            (Origin::Opaque, _) | (_, Origin::Opaque) => false,
            (
                Origin::Tuple {
                    scheme: a_s,
                    host: a_h,
                    port: a_p,
                },
                Origin::Tuple {
                    scheme: b_s,
                    host: b_h,
                    port: b_p,
                },
            ) => a_s == b_s && a_h == b_h && a_p == b_p,
        }
    }
}

/// A frame's lifecycle status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FrameStatus {
    /// The frame is attached, loaded and same-origin with its parent: its
    /// content fields (transform, scroll, viewport, clip chain) are set.
    Accessible,
    /// The frame is attached but cross-origin with its parent (or with the
    /// root): the content fields are `None`. The frame still has an identity
    /// and a parent.
    CrossOrigin,
    /// The frame has been removed from the DOM but a host reference is still
    /// alive (`iframe.contentWindow` retained by a script). Content fields
    /// are cleared; the parent link is retained for provenance.
    Detached,
    /// The frame is between committing a navigation: its origin may have
    /// changed and content fields are cleared until the new document commits.
    Navigating,
    /// The frame has been fully torn down. The id is reserved forever (not
    /// reissued); no content fields are set.
    Removed,
}

impl FrameStatus {
    /// Are this status's content fields observable (set, not `None`)?
    #[must_use]
    pub const fn is_accessible(self) -> bool {
        matches!(self, FrameStatus::Accessible)
    }
}

/// One clip in the frame's ancestor clip chain, expressed in the root
/// frame's coordinates. Chrome reports every overflow / CSS `clip-path` /
/// `will-change: transform` cross-origin boundary along the chain; this
/// view records each rect plus whether the clip was contributed by an
/// ancestor scroll container (so a consumer can decide to re-solve under
/// a new scroll offset without re-reading the whole chain).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameClip {
    /// The clip rectangle `[x, y, width, height]` in root-frame coordinates.
    pub rect: [f64; 4],
    /// Is this clip's edge driven by an ancestor scroll container? When
    /// `true`, the consumer re-solves it under the current scroll offsets
    /// before use; when `false`, the clip is static (CSS `clip-path` or an
    /// `overflow: hidden` on a non-scrollable).
    pub from_scroll: bool,
}

/// One frame's census record. See [`FrameCensus`] for the collection.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameCensusEntry {
    /// The frame's stable id. `FrameId::root()` is the top-level document.
    pub frame_id: FrameId,
    /// The epoch the record was last updated at. Strictly monotonic over
    /// the lifetime of this document; a consumer may compare epochs to
    /// serialize observations without replaying the full record.
    pub epoch: FrameEpoch,
    /// The parent frame's id, or `None` for the root. A detached/removed
    /// frame retains the parent it was last attached to.
    pub parent: Option<FrameId>,
    /// The frame's origin. Chrome updates this on every navigation commit;
    /// a [`FrameStatus::Navigating`] record carries the PRE-navigation
    /// origin until the new document commits.
    pub origin: Origin,
    /// The frame's lifecycle status.
    pub status: FrameStatus,
    /// The frame's root-space 2D transform `[a, b, c, d, e, f]`, or `None`
    /// when the frame is not [`FrameStatus::Accessible`].
    pub transform_from_root: Option<[f64; 6]>,
    /// The frame's scroll offset `[x, y]` at capture time, or `None` when
    /// the frame is not [`FrameStatus::Accessible`].
    pub scroll_offset: Option<[f64; 2]>,
    /// The frame's content-viewport size `[width, height]` in CSS pixels,
    /// or `None` when the frame is not [`FrameStatus::Accessible`].
    pub content_viewport_size: Option<[f64; 2]>,
    /// The frame's ancestor clip chain in root-frame coordinates, outermost
    /// first. Empty for the root frame; empty for a non-accessible frame.
    pub clip_chain: Vec<FrameClip>,
}

impl FrameCensusEntry {
    fn root() -> Self {
        FrameCensusEntry {
            frame_id: FrameId::root(),
            epoch: FrameEpoch::initial(),
            parent: None,
            origin: Origin::Opaque,
            status: FrameStatus::Accessible,
            transform_from_root: Some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
            scroll_offset: Some([0.0, 0.0]),
            content_viewport_size: None,
            clip_chain: Vec::new(),
        }
    }

    fn clear_content(&mut self) {
        self.transform_from_root = None;
        self.scroll_offset = None;
        self.content_viewport_size = None;
        self.clip_chain.clear();
    }
}

/// A host-attested patch for one frame's content fields. Every field is
/// optional: a host that only knows the scroll offset leaves the rest
/// untouched. A field that is explicitly set to `None` CLEARS it on the
/// record; leaving the patch field at `None` LEAVES the record untouched.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrameUpdate {
    pub origin: Option<Origin>,
    pub status: Option<FrameStatus>,
    pub transform_from_root: Option<Option<[f64; 6]>>,
    pub scroll_offset: Option<Option<[f64; 2]>>,
    pub content_viewport_size: Option<Option<[f64; 2]>>,
    pub clip_chain: Option<Vec<FrameClip>>,
}

/// The whole document's frame census at one point in time.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameCensus {
    /// The document's monotonic lifecycle epoch at capture time.
    pub document_epoch: FrameEpoch,
    /// Every frame this document has ever registered, in id order. A
    /// removed frame stays in the collection with [`FrameStatus::Removed`]
    /// so a late reference is explicit rather than silently absent.
    pub entries: Vec<FrameCensusEntry>,
}

impl FrameCensus {
    /// A fresh census: root frame only, document epoch 0.
    #[must_use]
    pub fn new() -> Self {
        FrameCensus {
            document_epoch: FrameEpoch::initial(),
            entries: vec![FrameCensusEntry::root()],
        }
    }

    /// The root entry. Always present.
    #[must_use]
    pub fn root_entry(&self) -> &FrameCensusEntry {
        &self.entries[0]
    }

    /// The entry for `id`, if any.
    #[must_use]
    pub fn entry(&self, id: FrameId) -> Option<&FrameCensusEntry> {
        self.entries.iter().find(|e| e.frame_id == id)
    }

    /// The direct children of `parent`, in id order.
    #[must_use]
    pub fn children_of(&self, parent: FrameId) -> Vec<FrameId> {
        self.entries
            .iter()
            .filter(|e| e.parent == Some(parent))
            .map(|e| e.frame_id)
            .collect()
    }

    /// Every attached (not [`FrameStatus::Removed`]) frame, in id order.
    #[must_use]
    pub fn attached(&self) -> Vec<FrameId> {
        self.entries
            .iter()
            .filter(|e| e.status != FrameStatus::Removed)
            .map(|e| e.frame_id)
            .collect()
    }

    fn entry_mut(&mut self, id: FrameId) -> Option<&mut FrameCensusEntry> {
        self.entries.iter_mut().find(|e| e.frame_id == id)
    }
}

impl Default for FrameCensus {
    fn default() -> Self {
        FrameCensus::new()
    }
}

/// Reasons [`Tree::register_frame`] can reject a host-attested registration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameRegistrationError {
    /// The declared parent frame does not exist in this document.
    UnknownParent,
    /// The owner handle is not a live element (or `None` is given for a
    /// non-root registration without a representable owner).
    OwnerNotLive,
    /// The owner handle is already associated with a different frame id.
    OwnerAlreadyBound,
}

impl Tree {
    /// The document's current frame census. Cheap to clone (ref-counted);
    /// the layout snapshot capture holds a reference without copying.
    #[must_use]
    pub fn frame_census(&self) -> Arc<FrameCensus> {
        Arc::clone(&self.frame_census)
    }

    /// The document's current frame epoch (the census's `document_epoch`).
    #[must_use]
    pub fn frame_epoch(&self) -> FrameEpoch {
        self.frame_census.document_epoch
    }

    /// Register a new frame under `parent`, owned by the live element
    /// `owner` (the `<iframe>`/`<frame>`/`<embed>`/`<object>` element).
    /// Chrome's initial status is [`FrameStatus::Navigating`] when the host
    /// has not yet committed a document; the stub host moves it to
    /// [`FrameStatus::Accessible`] / [`FrameStatus::CrossOrigin`] through
    /// [`Tree::update_frame`] on the next tick.
    ///
    /// Returns the newly assigned [`FrameId`], or a [`FrameRegistrationError`].
    /// A successful registration bumps the tree version so cached queries
    /// and computed styles see the new census, and advances the document
    /// epoch by one.
    pub fn register_frame(
        &mut self,
        parent: FrameId,
        owner: Handle,
        origin: Origin,
    ) -> Result<FrameId, FrameRegistrationError> {
        if !self.is_live(owner) || self.node_type(owner) != NodeType::Element {
            return Err(FrameRegistrationError::OwnerNotLive);
        }
        if self.frame_owners.contains_key(&owner) {
            return Err(FrameRegistrationError::OwnerAlreadyBound);
        }
        let census = &*self.frame_census;
        if census.entry(parent).is_none() {
            return Err(FrameRegistrationError::UnknownParent);
        }
        let id = FrameId(self.next_frame_id);
        self.next_frame_id = self.next_frame_id.saturating_add(1);
        let epoch = self.advance_frame_epoch();
        let patch = Arc::make_mut(&mut self.frame_census);
        patch.document_epoch = epoch;
        patch.entries.push(FrameCensusEntry {
            frame_id: id,
            epoch,
            parent: Some(parent),
            origin,
            status: FrameStatus::Navigating,
            transform_from_root: None,
            scroll_offset: None,
            content_viewport_size: None,
            clip_chain: Vec::new(),
        });
        self.frame_owners.insert(owner, id);
        self.bump();
        Ok(id)
    }

    /// Apply `patch` to the entry for `id`. Returns whether anything
    /// changed; a change advances the document epoch, records the per-entry
    /// epoch, and bumps the tree version.
    ///
    /// Each patch field is `None` to leave the record untouched, or
    /// `Some(value)` to overwrite it (a `Some(None)` clears the field).
    /// A patch that moves the record to a non-accessible status clears the
    /// content fields the host did not explicitly carry over, matching
    /// Chrome's census semantics (cross-origin, detached, navigating and
    /// removed entries report `None` for transform / scroll / viewport
    /// and an empty clip chain).
    pub fn update_frame(&mut self, id: FrameId, patch: FrameUpdate) -> bool {
        if patch == FrameUpdate::default() {
            return false;
        }
        if self.frame_census.entry(id).is_none() {
            return false;
        }
        let epoch = self.advance_frame_epoch();
        let census = Arc::make_mut(&mut self.frame_census);
        census.document_epoch = epoch;
        let Some(entry) = census.entry_mut(id) else {
            return false;
        };
        apply_patch(entry, patch, epoch);
        self.bump();
        true
    }

    /// Start a navigation on `id`. Chrome moves the entry to
    /// [`FrameStatus::Navigating`] and clears content fields; the origin
    /// is updated ahead of the commit (the pre-navigation origin is no
    /// longer visible). Returns whether anything changed.
    pub fn navigate_frame(&mut self, id: FrameId, new_origin: Origin) -> bool {
        self.update_frame(
            id,
            FrameUpdate {
                origin: Some(new_origin),
                status: Some(FrameStatus::Navigating),
                transform_from_root: Some(None),
                scroll_offset: Some(None),
                content_viewport_size: Some(None),
                clip_chain: Some(Vec::new()),
            },
        )
    }

    /// Mark `id` as removed. The record stays in the census with
    /// [`FrameStatus::Removed`]; content fields clear. The owner binding
    /// (if any) is released so the owning element can be re-registered
    /// after the host rebuilds the frame.
    pub fn remove_frame(&mut self, id: FrameId) -> bool {
        if id.is_root() {
            return false;
        }
        if self.frame_census.entry(id).is_none() {
            return false;
        }
        self.frame_owners.retain(|_, v| *v != id);
        self.update_frame(
            id,
            FrameUpdate {
                origin: None,
                status: Some(FrameStatus::Removed),
                transform_from_root: Some(None),
                scroll_offset: Some(None),
                content_viewport_size: Some(None),
                clip_chain: Some(Vec::new()),
            },
        )
    }

    /// The frame id bound to the given owner element, if any.
    #[must_use]
    pub fn frame_id_for_owner(&self, owner: Handle) -> Option<FrameId> {
        self.frame_owners.get(&owner).copied()
    }

    /// The owner element bound to the given frame id, if any.
    #[must_use]
    pub fn owner_for_frame_id(&self, id: FrameId) -> Option<Handle> {
        self.frame_owners
            .iter()
            .find_map(|(&h, &v)| (v == id).then_some(h))
    }

    fn advance_frame_epoch(&mut self) -> FrameEpoch {
        self.next_frame_epoch = self.next_frame_epoch.saturating_add(1);
        FrameEpoch(self.next_frame_epoch)
    }
}

fn apply_patch(entry: &mut FrameCensusEntry, patch: FrameUpdate, epoch: FrameEpoch) {
    entry.epoch = epoch;
    let any_content = any_content_in_patch(&patch);
    if let Some(origin) = patch.origin {
        entry.origin = origin;
    }
    if let Some(status) = patch.status {
        entry.status = status;
        if !status.is_accessible() && !any_content {
            entry.clear_content();
        }
    }
    if let Some(tx) = patch.transform_from_root {
        entry.transform_from_root = tx;
    }
    if let Some(off) = patch.scroll_offset {
        entry.scroll_offset = off;
    }
    if let Some(vp) = patch.content_viewport_size {
        entry.content_viewport_size = vp;
    }
    if let Some(cc) = patch.clip_chain {
        entry.clip_chain = cc;
    }
}

fn any_content_in_patch(patch: &FrameUpdate) -> bool {
    patch.transform_from_root.is_some()
        || patch.scroll_offset.is_some()
        || patch.content_viewport_size.is_some()
        || patch.clip_chain.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Tree, Handle, Handle) {
        let tree = Tree::parse("<iframe id=a></iframe><iframe id=b></iframe>");
        let a = tree.get_element_by_id("a").unwrap();
        let b = tree.get_element_by_id("b").unwrap();
        (tree, a, b)
    }

    #[test]
    fn root_only_census_at_rest() {
        let tree = Tree::parse("<p>hi</p>");
        let census = tree.frame_census();
        assert_eq!(census.entries.len(), 1);
        assert_eq!(census.root_entry().frame_id, FrameId::root());
        assert_eq!(census.root_entry().status, FrameStatus::Accessible);
        assert_eq!(census.document_epoch, FrameEpoch::initial());
        assert_eq!(tree.frame_epoch(), FrameEpoch::initial());
        assert!(census.root_entry().parent.is_none());
        assert_eq!(census.attached(), vec![FrameId::root()]);
        assert!(census.children_of(FrameId::root()).is_empty());
    }

    #[test]
    fn register_assigns_monotonic_ids_and_bumps_epoch() {
        let (mut tree, a, b) = fixture();
        let v0 = tree.version;
        let id_a = tree
            .register_frame(FrameId::root(), a, Origin::Opaque)
            .unwrap();
        assert_eq!(id_a, FrameId(1));
        assert!(tree.version > v0);
        assert_eq!(tree.frame_epoch(), FrameEpoch(1));
        let id_b = tree
            .register_frame(
                FrameId::root(),
                b,
                Origin::Tuple {
                    scheme: "https".into(),
                    host: "a.test".into(),
                    port: None,
                },
            )
            .unwrap();
        assert_eq!(id_b, FrameId(2));
        assert_eq!(tree.frame_id_for_owner(a), Some(id_a));
        assert_eq!(tree.owner_for_frame_id(id_b), Some(b));
        let census = tree.frame_census();
        assert_eq!(census.entries.len(), 3);
        assert_eq!(census.entry(id_a).unwrap().status, FrameStatus::Navigating);
        assert_eq!(census.children_of(FrameId::root()), vec![id_a, id_b]);
    }

    #[test]
    fn register_rejects_dead_duplicate_or_unknown_parent() {
        let (mut tree, a, _b) = fixture();
        // A non-element owner (e.g. a text node within a non-empty iframe
        // wrapper) is rejected.
        let mut wrap_tree = Tree::parse("<section id=s>text</section>");
        let section = wrap_tree.get_element_by_id("s").unwrap();
        let text = wrap_tree.first_child(section).unwrap();
        assert_eq!(
            wrap_tree.register_frame(FrameId::root(), text, Origin::Opaque),
            Err(FrameRegistrationError::OwnerNotLive)
        );
        tree.register_frame(FrameId::root(), a, Origin::Opaque)
            .unwrap();
        assert_eq!(
            tree.register_frame(FrameId::root(), a, Origin::Opaque),
            Err(FrameRegistrationError::OwnerAlreadyBound)
        );
        // Unknown parent: owner is not yet bound, so the error is UnknownParent.
        let (mut tree2, c, _d) = fixture();
        assert_eq!(
            tree2.register_frame(FrameId(99), c, Origin::Opaque),
            Err(FrameRegistrationError::UnknownParent)
        );
    }

    #[test]
    fn update_patches_overwrite_only_set_fields_and_bump() {
        let (mut tree, a, _b) = fixture();
        let id = tree
            .register_frame(FrameId::root(), a, Origin::Opaque)
            .unwrap();
        let v0 = tree.version;
        // No-op patch does nothing.
        assert!(!tree.update_frame(id, FrameUpdate::default()));
        assert_eq!(tree.version, v0);
        // Accessible commit: sets all content fields.
        let patch = FrameUpdate {
            status: Some(FrameStatus::Accessible),
            transform_from_root: Some(Some([1.0, 0.0, 0.0, 1.0, 10.0, 20.0])),
            scroll_offset: Some(Some([0.0, 0.0])),
            content_viewport_size: Some(Some([400.0, 300.0])),
            clip_chain: Some(vec![FrameClip {
                rect: [0.0, 0.0, 400.0, 300.0],
                from_scroll: false,
            }]),
            ..FrameUpdate::default()
        };
        assert!(tree.update_frame(id, patch));
        let entry = tree.frame_census().entry(id).unwrap().clone();
        assert_eq!(entry.status, FrameStatus::Accessible);
        assert_eq!(entry.scroll_offset, Some([0.0, 0.0]));
        assert_eq!(entry.content_viewport_size, Some([400.0, 300.0]));
        assert_eq!(entry.clip_chain.len(), 1);
    }

    #[test]
    fn navigate_clears_content_and_commit_restores() {
        let (mut tree, a, _b) = fixture();
        let id = tree
            .register_frame(FrameId::root(), a, Origin::Opaque)
            .unwrap();
        tree.update_frame(
            id,
            FrameUpdate {
                status: Some(FrameStatus::Accessible),
                transform_from_root: Some(Some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0])),
                scroll_offset: Some(Some([0.0, 0.0])),
                content_viewport_size: Some(Some([200.0, 100.0])),
                clip_chain: Some(vec![FrameClip {
                    rect: [0.0, 0.0, 200.0, 100.0],
                    from_scroll: false,
                }]),
                ..FrameUpdate::default()
            },
        );
        let new_origin = Origin::Tuple {
            scheme: "https".into(),
            host: "b.test".into(),
            port: None,
        };
        assert!(tree.navigate_frame(id, new_origin.clone()));
        let entry = tree.frame_census().entry(id).unwrap().clone();
        assert_eq!(entry.status, FrameStatus::Navigating);
        assert_eq!(entry.origin, new_origin);
        assert!(entry.transform_from_root.is_none());
        assert!(entry.clip_chain.is_empty());
    }

    #[test]
    fn remove_marks_removed_and_releases_owner() {
        let (mut tree, a, _b) = fixture();
        let id = tree
            .register_frame(FrameId::root(), a, Origin::Opaque)
            .unwrap();
        assert!(tree.remove_frame(id));
        let census = tree.frame_census();
        assert_eq!(census.entry(id).unwrap().status, FrameStatus::Removed);
        assert_eq!(tree.frame_id_for_owner(a), None);
        // Owner can be re-registered: gets a NEW id (old one stays reserved).
        let id2 = tree
            .register_frame(FrameId::root(), a, Origin::Opaque)
            .unwrap();
        assert_ne!(id, id2);
        assert_eq!(id2.0, id.0 + 1);
    }

    #[test]
    fn remove_root_and_unknown_are_rejected() {
        let mut tree = Tree::parse("<p>x</p>");
        assert!(!tree.remove_frame(FrameId::root()));
        assert!(!tree.remove_frame(FrameId(42)));
        assert!(!tree.update_frame(FrameId(42), FrameUpdate::default()));
        // navigate_frame on an unknown id is also a no-op.
        assert!(!tree.navigate_frame(FrameId(99), Origin::Opaque));
    }

    #[test]
    fn cross_origin_registration_leaves_content_fields_clear() {
        let (mut tree, a, _b) = fixture();
        let id = tree
            .register_frame(
                FrameId::root(),
                a,
                Origin::Tuple {
                    scheme: "https".into(),
                    host: "x.test".into(),
                    port: None,
                },
            )
            .unwrap();
        tree.update_frame(
            id,
            FrameUpdate {
                status: Some(FrameStatus::CrossOrigin),
                ..FrameUpdate::default()
            },
        );
        let entry = tree.frame_census().entry(id).unwrap().clone();
        assert_eq!(entry.status, FrameStatus::CrossOrigin);
        assert!(entry.transform_from_root.is_none());
        assert!(entry.scroll_offset.is_none());
        assert!(entry.content_viewport_size.is_none());
        assert!(entry.clip_chain.is_empty());
    }

    #[test]
    fn origin_same_origin_rules() {
        let opaque = Origin::Opaque;
        let a = Origin::Tuple {
            scheme: "https".into(),
            host: "a.test".into(),
            port: None,
        };
        let a2 = Origin::Tuple {
            scheme: "https".into(),
            host: "a.test".into(),
            port: None,
        };
        let b = Origin::Tuple {
            scheme: "https".into(),
            host: "b.test".into(),
            port: None,
        };
        assert!(a.is_tuple());
        assert!(opaque.is_opaque());
        assert!(a.same_origin(&a2));
        assert!(!a.same_origin(&b));
        assert!(!opaque.same_origin(&opaque));
        assert!(!a.same_origin(&opaque));
        assert!(!FrameStatus::CrossOrigin.is_accessible());
    }

    #[test]
    fn nested_frames_and_children_of() {
        let (mut tree, a, b) = fixture();
        let id_a = tree
            .register_frame(FrameId::root(), a, Origin::Opaque)
            .unwrap();
        let id_b = tree
            .register_frame(id_a, b, Origin::Opaque)
            .unwrap();
        let census = tree.frame_census();
        assert_eq!(census.children_of(FrameId::root()), vec![id_a]);
        assert_eq!(census.children_of(id_a), vec![id_b]);
        assert_eq!(census.entry(id_b).unwrap().parent, Some(id_a));
    }

    #[test]
    fn frame_id_root_and_epoch_accessors() {
        let root = FrameId::root();
        assert!(root.is_root());
        assert!(!FrameId(5).is_root());
        let e = FrameEpoch::initial();
        assert_eq!(e, FrameEpoch(0));
        assert_eq!(FrameCensus::default().root_entry().frame_id, root);
    }

    #[test]
    fn apply_patch_handles_clears_and_no_status_change() {
        // Exercise the branches of apply_patch directly: no status in patch,
        // but content fields set; and a non-accessible status with nothing
        // else set (content clears).
        let mut e = FrameCensusEntry::root();
        e.status = FrameStatus::Accessible;
        apply_patch(
            &mut e,
            FrameUpdate {
                scroll_offset: Some(Some([1.0, 2.0])),
                ..FrameUpdate::default()
            },
            FrameEpoch(1),
        );
        assert_eq!(e.scroll_offset, Some([1.0, 2.0]));
        assert_eq!(e.status, FrameStatus::Accessible);
        apply_patch(
            &mut e,
            FrameUpdate {
                status: Some(FrameStatus::Detached),
                ..FrameUpdate::default()
            },
            FrameEpoch(2),
        );
        assert_eq!(e.status, FrameStatus::Detached);
        assert!(e.scroll_offset.is_none());
        assert!(e.clip_chain.is_empty());
    }
}
