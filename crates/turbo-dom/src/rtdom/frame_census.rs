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
    /// Per-corner elliptical radii `[top_left, top_right, bottom_right,
    /// bottom_left]` as `[rx, ry]` pairs in CSS pixels. All-zero means a
    /// sharp rectangular clip; a non-zero corner clips to the
    /// corresponding rounded rectangle (Chrome applies the iframe's own
    /// `border-radius` + any ancestor `clip-path: inset(... round ...)`
    /// where simple, miaskiewicz/turbo-dom#670).
    pub radii: [[f64; 2]; 4],
}

/// An iframe's used border geometry in CSS pixels: physical widths plus
/// per-corner radii. Chrome applies these as the clip edge at the
/// `<iframe>` boundary — a rounded iframe clips its content rectangle at
/// the border-radius corners, not at the padding box. A host that cannot
/// decompose the radii (unsupported shape — `clip-path: polygon(…)`,
/// `path()`) reports `radii: [[0.0, 0.0]; 4]` and the derivation falls
/// back to a sharp rectangular clip (miaskiewicz/turbo-dom#670).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FrameEmbeddingBorder {
    /// Border widths `[top, right, bottom, left]` in CSS pixels. `0.0`
    /// for a borderless iframe. Used to derive the content-box offset
    /// inside the iframe's border box.
    pub widths: [f64; 4],
    /// Corner radii `[top_left, top_right, bottom_right, bottom_left]`;
    /// each is an elliptical `[rx, ry]` pair in CSS pixels. All-zero
    /// means a sharp rectangular border and no rounded content clip.
    pub radii: [[f64; 2]; 4],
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
    /// The iframe's border-box rectangle in the PARENT frame's content
    /// coordinates, pre-transform and pre-scroll:
    /// `[x, y, width, height]`. `None` for the root and for frames the
    /// host has not yet observed. Set by the host to drive the derived
    /// [`transform_from_root`] / [`clip_chain`] / [`root_viewport_coord`]
    /// / [`scroll_mapping`] composition in [`Tree::derive_frame_geometry`].
    pub local_embedding_rect: Option<[f64; 4]>,
    /// The iframe element's own CSS `transform` matrix `[a, b, c, d, e, f]`
    /// applied around the iframe's top-left after the embedding translation.
    /// `None` = identity. Composes with every ancestor's transform in
    /// [`Tree::derive_frame_geometry`].
    pub local_transform: Option<[f64; 6]>,
    /// The iframe's used border geometry (widths + corner radii). Drives
    /// the content-box offset inside the border box and the local rounded
    /// clip in the derived chain.
    pub embedding_border: Option<FrameEmbeddingBorder>,
    /// The frame's content-origin `(0, 0)` mapped to root-viewport
    /// coordinates. `None` when no derivation has run OR the frame is
    /// not accessible. Derived from [`transform_from_root`] by
    /// [`Tree::derive_frame_geometry`].
    pub root_viewport_coord: Option<[f64; 2]>,
    /// The affine `[a, b, c, d, e, f]` that maps a point in this frame's
    /// scrolled content coordinates to root-viewport coordinates. Equals
    /// [`transform_from_root`] composed with the frame's `-scroll_offset`
    /// translation. `None` when no derivation has run.
    pub scroll_mapping: Option<[f64; 6]>,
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
            local_embedding_rect: None,
            local_transform: None,
            embedding_border: None,
            root_viewport_coord: Some([0.0, 0.0]),
            scroll_mapping: Some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
        }
    }

    fn clear_content(&mut self) {
        self.transform_from_root = None;
        self.scroll_offset = None;
        self.content_viewport_size = None;
        self.clip_chain.clear();
        self.root_viewport_coord = None;
        self.scroll_mapping = None;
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
    /// The iframe's border-box rect in the parent frame's content
    /// coordinates (`[x, y, width, height]`). Drives derivation in
    /// [`Tree::derive_frame_geometry`].
    pub local_embedding_rect: Option<Option<[f64; 4]>>,
    /// The iframe's own CSS `transform` matrix (identity when `None`).
    pub local_transform: Option<Option<[f64; 6]>>,
    /// The iframe's border widths + corner radii.
    pub embedding_border: Option<Option<FrameEmbeddingBorder>>,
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
            local_embedding_rect: None,
            local_transform: None,
            embedding_border: None,
            root_viewport_coord: None,
            scroll_mapping: None,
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
                ..FrameUpdate::default()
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
                ..FrameUpdate::default()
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

    /// Derive each accessible frame's [`transform_from_root`], [`clip_chain`],
    /// [`root_viewport_coord`] and [`scroll_mapping`] from the ancestor
    /// chain of host-reported [`local_embedding_rect`] / [`local_transform`]
    /// / [`embedding_border`] / [`scroll_offset`] inputs.
    ///
    /// The derivation is a bounded recompute: for every non-root entry
    /// that has `local_embedding_rect` set (and whose parent has a
    /// derived transform), it composes
    ///
    /// ```text
    /// F.transform_from_root = P.transform_from_root
    ///     * translate(-P.scroll)
    ///     * translate(F.local_embedding_rect.xy)
    ///     * F.local_transform
    ///     * translate(F.embedding_border.left, F.embedding_border.top)
    /// ```
    ///
    /// then sets `F.root_viewport_coord = (m.e, m.f)` and
    /// `F.scroll_mapping = F.transform_from_root * translate(-F.scroll)`.
    /// The clip chain is extended by one axial bounding-box clip around
    /// the iframe's content box (border radii carried for a rounded
    /// consumer); cross-origin frames still contribute a clip but do not
    /// introduce descent inside the frame. Entries whose
    /// `local_embedding_rect` is `None` are left untouched (the host-set
    /// values stand), matching the pre-derivation contract.
    ///
    /// Returns whether anything changed. A change bumps the tree version
    /// (so cached queries / cascades / layer stacks see the new values)
    /// and advances the document epoch.
    pub fn derive_frame_geometry(&mut self) -> bool {
        derive_frame_geometry_impl(self)
    }

    fn advance_frame_epoch(&mut self) -> FrameEpoch {
        self.next_frame_epoch = self.next_frame_epoch.saturating_add(1);
        FrameEpoch(self.next_frame_epoch)
    }
}

fn identity_matrix() -> [f64; 6] {
    [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
}

fn translate_matrix(tx: f64, ty: f64) -> [f64; 6] {
    [1.0, 0.0, 0.0, 1.0, tx, ty]
}

fn mat_mul(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    // 2D affine composed as a * b:
    //   | a0 a2 a4 |   | b0 b2 b4 |
    //   | a1 a3 a5 | * | b1 b3 b5 |
    //   | 0  0  1  |   | 0  0  1  |
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

fn apply_matrix(m: [f64; 6], p: [f64; 2]) -> [f64; 2] {
    [
        m[0] * p[0] + m[2] * p[1] + m[4],
        m[1] * p[0] + m[3] * p[1] + m[5],
    ]
}

// Snapshot of one entry's per-frame inputs; see `derive_frame_geometry_impl`.
struct DeriveRow {
    parent: Option<FrameId>,
    status: FrameStatus,
    scroll: Option<[f64; 2]>,
    local_rect: Option<[f64; 4]>,
    local_tx: Option<[f64; 6]>,
    border: Option<FrameEmbeddingBorder>,
}

// One frame's derived outputs; see `derive_frame_geometry_impl`.
#[derive(Clone)]
struct DeriveOut {
    transform: [f64; 6],
    clip_chain: Vec<FrameClip>,
    root_viewport_coord: [f64; 2],
    scroll_mapping: Option<[f64; 6]>,
}

fn derive_frame_geometry_impl(tree: &mut Tree) -> bool {
    use rustc_hash::{FxBuildHasher, FxHashMap};

    let n = tree.frame_census.entries.len();
    if n == 0 {
        return false;
    }
    let mut id_to_idx: FxHashMap<FrameId, usize> =
        FxHashMap::with_capacity_and_hasher(n, FxBuildHasher);
    for (i, e) in tree.frame_census.entries.iter().enumerate() {
        id_to_idx.insert(e.frame_id, i);
    }

    // Snapshot per-entry local inputs so the derivation does not aliased
    // borrow the entries we are about to mutate.
    let rows: Vec<DeriveRow> = tree
        .frame_census
        .entries
        .iter()
        .map(|e| DeriveRow {
            parent: e.parent,
            status: e.status,
            scroll: e.scroll_offset,
            local_rect: e.local_embedding_rect,
            local_tx: e.local_transform,
            border: e.embedding_border,
        })
        .collect();

    let mut derived: Vec<Option<DeriveOut>> = vec![None; n];
    for i in 0..n {
        derived[i] = derive_one_row(&rows, &derived, &id_to_idx, i);
    }

    let census = Arc::make_mut(&mut tree.frame_census);
    let mut changed = false;
    for (i, slot) in derived.into_iter().enumerate() {
        let Some(out) = slot else {
            continue;
        };
        if commit_derived(&mut census.entries[i], out) {
            changed = true;
        }
    }
    if changed {
        let new_epoch = FrameEpoch(tree.next_frame_epoch.saturating_add(1));
        tree.next_frame_epoch = new_epoch.0;
        let census = Arc::make_mut(&mut tree.frame_census);
        census.document_epoch = new_epoch;
        for entry in &mut census.entries {
            entry.epoch = new_epoch;
        }
        tree.bump();
    }
    changed
}

fn derive_one_row(
    rows: &[DeriveRow],
    derived: &[Option<DeriveOut>],
    id_to_idx: &rustc_hash::FxHashMap<FrameId, usize>,
    i: usize,
) -> Option<DeriveOut> {
    let row = &rows[i];
    if row.parent.is_none() {
        let scroll = row.scroll.unwrap_or([0.0, 0.0]);
        return Some(DeriveOut {
            transform: identity_matrix(),
            clip_chain: Vec::new(),
            root_viewport_coord: [0.0, 0.0],
            scroll_mapping: Some(translate_matrix(-scroll[0], -scroll[1])),
        });
    }
    let parent_idx = row.parent.and_then(|p| id_to_idx.get(&p).copied())?;
    let parent_out = derived[parent_idx].clone()?;
    let rect = row.local_rect?;
    let parent_scroll = rows[parent_idx].scroll.unwrap_or([0.0, 0.0]);
    let local_tx = row.local_tx.unwrap_or_else(identity_matrix);
    let border = row.border.unwrap_or_default();
    let m = compose_frame_matrix(parent_out.transform, parent_scroll, rect, local_tx, border);
    let local_clip = build_local_clip(m, rect, border);
    let mut chain = parent_out.clip_chain.clone();
    chain.push(local_clip);
    let self_scroll = row.scroll.unwrap_or([0.0, 0.0]);
    let scroll_mapping = if row.status.is_accessible() {
        Some(mat_mul(m, translate_matrix(-self_scroll[0], -self_scroll[1])))
    } else {
        None
    };
    Some(DeriveOut {
        transform: m,
        clip_chain: chain,
        root_viewport_coord: [m[4], m[5]],
        scroll_mapping,
    })
}

fn compose_frame_matrix(
    parent_tx: [f64; 6],
    parent_scroll: [f64; 2],
    rect: [f64; 4],
    local_tx: [f64; 6],
    border: FrameEmbeddingBorder,
) -> [f64; 6] {
    let mut m = parent_tx;
    m = mat_mul(m, translate_matrix(-parent_scroll[0], -parent_scroll[1]));
    m = mat_mul(m, translate_matrix(rect[0], rect[1]));
    m = mat_mul(m, local_tx);
    mat_mul(m, translate_matrix(border.widths[3], border.widths[0]))
}

fn build_local_clip(m: [f64; 6], rect: [f64; 4], border: FrameEmbeddingBorder) -> FrameClip {
    let content_w = (rect[2] - border.widths[1] - border.widths[3]).max(0.0);
    let content_h = (rect[3] - border.widths[0] - border.widths[2]).max(0.0);
    let corners = [
        apply_matrix(m, [0.0, 0.0]),
        apply_matrix(m, [content_w, 0.0]),
        apply_matrix(m, [content_w, content_h]),
        apply_matrix(m, [0.0, content_h]),
    ];
    let (min_x, max_x, min_y, max_y) = bbox(&corners);
    FrameClip {
        rect: [min_x, min_y, max_x - min_x, max_y - min_y],
        from_scroll: false,
        radii: border.radii,
    }
}

fn commit_derived(entry: &mut FrameCensusEntry, out: DeriveOut) -> bool {
    let mut changed = false;
    if entry.transform_from_root != Some(out.transform) {
        entry.transform_from_root = Some(out.transform);
        changed = true;
    }
    if entry.clip_chain != out.clip_chain {
        entry.clip_chain = out.clip_chain;
        changed = true;
    }
    if entry.root_viewport_coord != Some(out.root_viewport_coord) {
        entry.root_viewport_coord = Some(out.root_viewport_coord);
        changed = true;
    }
    if entry.scroll_mapping != out.scroll_mapping {
        entry.scroll_mapping = out.scroll_mapping;
        changed = true;
    }
    changed
}

fn bbox(pts: &[[f64; 2]; 4]) -> (f64, f64, f64, f64) {
    let (mut min_x, mut max_x) = (pts[0][0], pts[0][0]);
    let (mut min_y, mut max_y) = (pts[0][1], pts[0][1]);
    for p in pts.iter().skip(1) {
        if p[0] < min_x {
            min_x = p[0];
        }
        if p[0] > max_x {
            max_x = p[0];
        }
        if p[1] < min_y {
            min_y = p[1];
        }
        if p[1] > max_y {
            max_y = p[1];
        }
    }
    (min_x, max_x, min_y, max_y)
}

fn apply_patch(entry: &mut FrameCensusEntry, patch: FrameUpdate, epoch: FrameEpoch) {
    entry.epoch = epoch;
    let any_content = any_content_in_patch(&patch);
    let FrameUpdate {
        origin,
        status,
        transform_from_root,
        scroll_offset,
        content_viewport_size,
        clip_chain,
        local_embedding_rect,
        local_transform,
        embedding_border,
    } = patch;
    apply_identity_patch(entry, origin, status, any_content);
    apply_derived_patch(
        entry,
        transform_from_root,
        scroll_offset,
        content_viewport_size,
        clip_chain,
    );
    apply_local_patch(entry, local_embedding_rect, local_transform, embedding_border);
}

fn apply_identity_patch(
    entry: &mut FrameCensusEntry,
    origin: Option<Origin>,
    status: Option<FrameStatus>,
    any_content: bool,
) {
    if let Some(origin) = origin {
        entry.origin = origin;
    }
    if let Some(status) = status {
        entry.status = status;
        if !status.is_accessible() && !any_content {
            entry.clear_content();
        }
    }
}

#[allow(clippy::option_option)]
fn apply_derived_patch(
    entry: &mut FrameCensusEntry,
    transform_from_root: Option<Option<[f64; 6]>>,
    scroll_offset: Option<Option<[f64; 2]>>,
    content_viewport_size: Option<Option<[f64; 2]>>,
    clip_chain: Option<Vec<FrameClip>>,
) {
    if let Some(tx) = transform_from_root {
        entry.transform_from_root = tx;
    }
    if let Some(off) = scroll_offset {
        entry.scroll_offset = off;
    }
    if let Some(vp) = content_viewport_size {
        entry.content_viewport_size = vp;
    }
    if let Some(cc) = clip_chain {
        entry.clip_chain = cc;
    }
}

#[allow(clippy::option_option)]
fn apply_local_patch(
    entry: &mut FrameCensusEntry,
    local_embedding_rect: Option<Option<[f64; 4]>>,
    local_transform: Option<Option<[f64; 6]>>,
    embedding_border: Option<Option<FrameEmbeddingBorder>>,
) {
    if let Some(rect) = local_embedding_rect {
        entry.local_embedding_rect = rect;
    }
    if let Some(lt) = local_transform {
        entry.local_transform = lt;
    }
    if let Some(bd) = embedding_border {
        entry.embedding_border = bd;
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
                radii: [[0.0, 0.0]; 4],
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
                    radii: [[0.0, 0.0]; 4],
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

    fn accessible_commit(
        tree: &mut Tree,
        id: FrameId,
        rect: [f64; 4],
        local_tx: Option<[f64; 6]>,
        border: Option<FrameEmbeddingBorder>,
    ) {
        tree.update_frame(
            id,
            FrameUpdate {
                status: Some(FrameStatus::Accessible),
                scroll_offset: Some(Some([0.0, 0.0])),
                content_viewport_size: Some(Some([rect[2], rect[3]])),
                local_embedding_rect: Some(Some(rect)),
                local_transform: Some(local_tx),
                embedding_border: Some(border),
                ..FrameUpdate::default()
            },
        );
    }

    fn mat_close(a: [f64; 6], b: [f64; 6]) -> bool {
        a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 1e-9)
    }

    #[test]
    fn derive_plain_translate_composes_from_parent_scroll() {
        // One iframe at (10, 20) inside the root. No parent scroll, no local
        // transform, no border. transform_from_root = translate(10, 20).
        let (mut tree, a, _b) = fixture();
        let id = tree
            .register_frame(FrameId::root(), a, Origin::Opaque)
            .unwrap();
        accessible_commit(&mut tree, id, [10.0, 20.0, 400.0, 300.0], None, None);
        assert!(tree.derive_frame_geometry());
        let entry = tree.frame_census().entry(id).unwrap().clone();
        assert!(mat_close(
            entry.transform_from_root.unwrap(),
            [1.0, 0.0, 0.0, 1.0, 10.0, 20.0],
        ));
        assert_eq!(entry.root_viewport_coord, Some([10.0, 20.0]));
        assert!(mat_close(
            entry.scroll_mapping.unwrap(),
            [1.0, 0.0, 0.0, 1.0, 10.0, 20.0],
        ));
        assert_eq!(entry.clip_chain.len(), 1);
        assert_eq!(entry.clip_chain[0].rect, [10.0, 20.0, 400.0, 300.0]);
        assert!(!entry.clip_chain[0].from_scroll);
    }

    #[test]
    fn derive_nested_rotated_composes_transforms() {
        // Outer iframe rotated 90 degrees CW at (0, 0), inner iframe at
        // (10, 20) inside the outer. Final transform: rotate(90) *
        // translate(10, 20) = (-20, 10) in root coords.
        let (mut tree, a, b) = fixture();
        let outer = tree
            .register_frame(FrameId::root(), a, Origin::Opaque)
            .unwrap();
        let inner = tree.register_frame(outer, b, Origin::Opaque).unwrap();
        // rotate(90deg CW) matrix = [cos, sin, -sin, cos, 0, 0] = [0, 1, -1, 0, 0, 0]
        accessible_commit(
            &mut tree,
            outer,
            [0.0, 0.0, 400.0, 300.0],
            Some([0.0, 1.0, -1.0, 0.0, 0.0, 0.0]),
            None,
        );
        accessible_commit(&mut tree, inner, [10.0, 20.0, 100.0, 50.0], None, None);
        tree.derive_frame_geometry();
        let inner_e = tree.frame_census().entry(inner).unwrap().clone();
        let m = inner_e.transform_from_root.unwrap();
        // Content origin of the inner frame in root coords:
        // rotate(90) applied to (10, 20) = (-20, 10).
        assert!((m[4] - -20.0).abs() < 1e-9, "e = {}", m[4]);
        assert!((m[5] - 10.0).abs() < 1e-9, "f = {}", m[5]);
        assert_eq!(inner_e.root_viewport_coord, Some([m[4], m[5]]));
        // The clip chain now has two entries: the outer and the inner.
        assert_eq!(inner_e.clip_chain.len(), 2);
    }

    #[test]
    fn derive_accounts_for_parent_scroll() {
        let (mut tree, a, _b) = fixture();
        // Set the root's scroll_offset first; then iframe at (0, 0).
        tree.update_frame(
            FrameId::root(),
            FrameUpdate {
                scroll_offset: Some(Some([50.0, 80.0])),
                ..FrameUpdate::default()
            },
        );
        let id = tree
            .register_frame(FrameId::root(), a, Origin::Opaque)
            .unwrap();
        accessible_commit(&mut tree, id, [0.0, 0.0, 200.0, 100.0], None, None);
        tree.derive_frame_geometry();
        let m = tree
            .frame_census()
            .entry(id)
            .unwrap()
            .transform_from_root
            .unwrap();
        // Child content origin in root viewport = (0 - 50, 0 - 80).
        assert!((m[4] - -50.0).abs() < 1e-9);
        assert!((m[5] - -80.0).abs() < 1e-9);
    }

    #[test]
    fn derive_applies_embedding_border_to_content_box() {
        let (mut tree, a, _b) = fixture();
        let id = tree
            .register_frame(FrameId::root(), a, Origin::Opaque)
            .unwrap();
        // 10px uniform border, 20px radius top-left only.
        let border = FrameEmbeddingBorder {
            widths: [10.0, 10.0, 10.0, 10.0],
            radii: [[20.0, 20.0], [0.0; 2], [0.0; 2], [0.0; 2]],
        };
        accessible_commit(
            &mut tree,
            id,
            [0.0, 0.0, 400.0, 300.0],
            None,
            Some(border),
        );
        tree.derive_frame_geometry();
        let entry = tree.frame_census().entry(id).unwrap().clone();
        // Content origin = border-box origin + (border.left, border.top).
        assert_eq!(entry.root_viewport_coord, Some([10.0, 10.0]));
        // Clip rect: content box 380 x 280 at (10, 10).
        assert_eq!(entry.clip_chain[0].rect, [10.0, 10.0, 380.0, 280.0]);
        // Rounded corners carried through.
        assert_eq!(entry.clip_chain[0].radii[0], [20.0, 20.0]);
    }

    #[test]
    fn derive_cross_origin_keeps_mapping_but_no_scroll_mapping() {
        let (mut tree, a, _b) = fixture();
        let id = tree
            .register_frame(FrameId::root(), a, Origin::Opaque)
            .unwrap();
        tree.update_frame(
            id,
            FrameUpdate {
                status: Some(FrameStatus::CrossOrigin),
                local_embedding_rect: Some(Some([5.0, 5.0, 100.0, 100.0])),
                ..FrameUpdate::default()
            },
        );
        tree.derive_frame_geometry();
        let entry = tree.frame_census().entry(id).unwrap().clone();
        // Even though cross-origin, the transform is derived from the
        // observable iframe box in the parent.
        assert!(entry.transform_from_root.is_some());
        assert_eq!(entry.root_viewport_coord, Some([5.0, 5.0]));
        // scroll_mapping is None (we can't see inside a cross-origin frame).
        assert!(entry.scroll_mapping.is_none());
        // Clip chain still has the local iframe box so a hit-test outside
        // the cross-origin frame doesn't escape.
        assert_eq!(entry.clip_chain.len(), 1);
    }

    #[test]
    fn derive_no_local_leaves_host_set_fields_alone() {
        // A host that sets transform_from_root directly without providing
        // local_embedding_rect keeps its value (backward compat path).
        let (mut tree, a, _b) = fixture();
        let id = tree
            .register_frame(FrameId::root(), a, Origin::Opaque)
            .unwrap();
        tree.update_frame(
            id,
            FrameUpdate {
                status: Some(FrameStatus::Accessible),
                transform_from_root: Some(Some([1.0, 0.0, 0.0, 1.0, 7.0, 7.0])),
                scroll_offset: Some(Some([0.0, 0.0])),
                content_viewport_size: Some(Some([100.0, 100.0])),
                clip_chain: Some(vec![FrameClip {
                    rect: [0.0, 0.0, 100.0, 100.0],
                    from_scroll: false,
                    radii: [[0.0, 0.0]; 4],
                }]),
                ..FrameUpdate::default()
            },
        );
        assert!(!tree.derive_frame_geometry());
        let entry = tree.frame_census().entry(id).unwrap().clone();
        assert_eq!(
            entry.transform_from_root,
            Some([1.0, 0.0, 0.0, 1.0, 7.0, 7.0]),
        );
        assert_eq!(entry.clip_chain.len(), 1);
    }

    #[test]
    fn derive_root_only_is_idempotent() {
        // A root-only census derives to the same identity values; a
        // second call reports no change.
        let tree_arc = Tree::parse("<p>x</p>");
        let mut tree = tree_arc;
        assert!(!tree.derive_frame_geometry());
        let root = tree.frame_census().root_entry().clone();
        assert_eq!(root.root_viewport_coord, Some([0.0, 0.0]));
        assert_eq!(
            root.scroll_mapping,
            Some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
        );
    }

    #[test]
    fn derive_bumps_tree_version_and_epoch_on_change() {
        let (mut tree, a, _b) = fixture();
        let id = tree
            .register_frame(FrameId::root(), a, Origin::Opaque)
            .unwrap();
        accessible_commit(&mut tree, id, [10.0, 10.0, 100.0, 100.0], None, None);
        let v0 = tree.version;
        let e0 = tree.frame_epoch();
        assert!(tree.derive_frame_geometry());
        assert!(tree.version > v0);
        assert!(tree.frame_epoch().0 > e0.0);
    }
}
