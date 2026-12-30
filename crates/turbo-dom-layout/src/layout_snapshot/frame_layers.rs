//! Bounded host-fed frame coordination for owned layer evidence.
//!
//! This joins host-supplied records; it does not inspect a live frame tree, execute
//! guest script, verify host revision labels, or derive cross-frame transforms.
use super::{LayerContextReason, LayerItem, LayerStackSnapshot};
use std::collections::{BTreeMap, BTreeSet};

const MAX_FRAMES: usize = 1024;
const MAX_FRAME_DEPTH: usize = 64;
const MAX_ITEMS: usize = 100_000;

/// The host's access classification, not a page-script access grant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum FrameAccess {
    SameOrigin,
    CrossOrigin,
    Unknown,
}

/// Why the host could not capture a frame. A placeholder is not an empty document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum FrameUnavailable {
    AccessDenied,
    Detached,
    Navigating,
    ProducerUnsupported,
    /// A capturable frame outside the requested content scope.
    NotCapturedForScope,
}

/// Owned frame content supplied by the host.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum FrameLayerContent {
    Captured(LayerStackSnapshot),
    Unavailable(FrameUnavailable),
}

/// Host-provided frame record. IDs and revisions must come from the same capture epoch.
/// `embedding_source_id` identifies a source in the parent document; its existence,
/// ancestry, origin classification and live freshness cannot be checked by this seam.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct FrameLayerRecord {
    pub frame_id: u64,
    pub parent_frame_id: Option<u64>,
    pub embedding_source_id: Option<u64>,
    pub document_id: Option<u64>,
    pub revision: Option<u64>,
    pub access: FrameAccess,
    pub content: FrameLayerContent,
}

/// Select all frames, or one frame with optional descendants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum FrameLayerScope {
    RootWithFrames,
    Frame {
        frame_id: u64,
        include_descendants: bool,
    },
}

/// Metadata for an ancestor excluded from the selected frame's content.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct FrameAncestor {
    pub frame_id: u64,
    pub parent_frame_id: Option<u64>,
    pub embedding_source_id: Option<u64>,
    pub document_id: Option<u64>,
    pub revision: Option<u64>,
    pub access: FrameAccess,
    pub unavailable_reason: Option<FrameUnavailable>,
}

/// Frame tree assembled from host inputs. Ordering is parent-before-child, with
/// siblings sorted by frame ID. Local quads remain in each document's coordinates.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct FrameLayerSnapshot {
    pub schema_version: u32,
    pub snapshot_id: u64,
    pub root_frame_id: u64,
    pub selected_frame_id: u64,
    pub ancestors: Vec<FrameAncestor>,
    pub frames: Vec<FrameLayerRecord>,
    /// A host must still validate capture freshness against its live revision authority.
    pub live_revision_validation_available: bool,
    /// Frame embedding transforms, clips, and root coordinate mapping are not supplied.
    pub root_coordinate_mapping_available: bool,
}

/// A malformed, incoherent, or over-budget host input.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FrameLayerError {
    #[error("frame input is empty or exceeds the frame budget")]
    FrameBudget,
    #[error("duplicate frame ID {0}")]
    DuplicateFrame(u64),
    #[error("duplicate document ID {0}")]
    DuplicateDocument(u64),
    #[error("frame tree must have exactly one root")]
    InvalidRoot,
    #[error("frame {0} has invalid parent or embedding metadata")]
    InvalidParent(u64),
    #[error("two frames use the same parent embedding source")]
    DuplicateEmbedding,
    #[error("frame tree is cyclic or exceeds the depth budget")]
    InvalidTree,
    #[error("frame {0} has incomplete or inconsistent capture identity")]
    IdentityMismatch(u64),
    #[error("frame {0} contains invalid fragment references")]
    InvalidLayerReferences(u64),
    #[error("frame {0} is not in this capture")]
    MissingFrame(u64),
    #[error("layer items exceed the capture budget")]
    ItemBudget,
}

/// Join bounded host frame records after validating their supplied identities.
///
/// The snapshot ID, frame ID, document ID, and revision of every captured layer
/// must match its frame record. This checks internal consistency only: the host
/// must separately obtain a coherent frame tree and reject stale live revisions.
/// Unavailable frames remain explicit. No network, page JS, or live DOM is read.
pub fn coordinate_frame_layers(
    snapshot_id: u64,
    records: Vec<FrameLayerRecord>,
    scope: FrameLayerScope,
) -> Result<FrameLayerSnapshot, FrameLayerError> {
    validate_frame_budget(&records)?;
    let mut frames = BTreeMap::new();
    let mut documents = BTreeSet::new();
    let mut embeddings = BTreeSet::new();
    let mut roots = Vec::new();
    let mut item_count = 0usize;
    for frame in records {
        register_frame_identity(&frame, &frames, &mut documents, &mut embeddings, &mut roots)?;
        validate_frame_content(snapshot_id, &frame, &mut item_count)?;
        frames.insert(frame.frame_id, frame);
    }
    if roots.len() != 1 {
        return Err(FrameLayerError::InvalidRoot);
    }
    let root = roots[0];
    validate_frame_tree(&frames, root)?;
    let (selected, include_descendants) = match scope {
        FrameLayerScope::RootWithFrames => (root, true),
        FrameLayerScope::Frame {
            frame_id,
            include_descendants,
        } => (frame_id, include_descendants),
    };
    if !frames.contains_key(&selected) {
        return Err(FrameLayerError::MissingFrame(selected));
    }
    let ancestors = frame_ancestors(&frames, selected);
    let ordered = order_selected_frames(frames, selected, include_descendants);
    Ok(FrameLayerSnapshot {
        schema_version: 1,
        snapshot_id,
        root_frame_id: root,
        selected_frame_id: selected,
        ancestors,
        frames: ordered,
        live_revision_validation_available: false,
        root_coordinate_mapping_available: false,
    })
}

/// Host enumeration entry. Available frames must supply document and revision IDs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostFrameDescriptor {
    pub frame_id: u64,
    pub parent_frame_id: Option<u64>,
    pub embedding_source_id: Option<u64>,
    pub document_id: Option<u64>,
    pub revision: Option<u64>,
    pub access: FrameAccess,
    /// `None` requests a native capture; `Some` emits an explicit placeholder.
    pub unavailable: Option<FrameUnavailable>,
}

/// Trusted host boundary for capture; implementations must not run guest callbacks.
///
/// `epoch` must change monotonically for every change that can affect the frame tree,
/// access, document identity, styles, layout, scroll, or capture-relevant content.
/// It must not be reused after navigation, wraparound or a reset. Equality checks
/// cannot compensate for a host that omits state changes or returns forged records.
pub trait FrameLayerHost {
    type Error;

    fn epoch(&mut self) -> Result<u64, Self::Error>;
    fn frame_tree(&mut self) -> Result<Vec<HostFrameDescriptor>, Self::Error>;
    fn capture_frame(
        &mut self,
        snapshot_id: u64,
        frame: &HostFrameDescriptor,
        max_items: usize,
    ) -> Result<LayerStackSnapshot, Self::Error>;
}

/// An error from the host, a malformed capture, or a changing host epoch.
#[derive(Debug)]
pub enum HostFrameCaptureError<E> {
    Host(E),
    Invalid(FrameLayerError),
    StaleEpoch { before: u64, after: u64 },
}

/// Layer evidence with the host's epoch observed before and after the capture.
/// It remains immutable evidence, not a promise that the host has not since changed.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct HostFrameLayerSnapshot {
    pub host_epoch: u64,
    pub layers: FrameLayerSnapshot,
}

/// Capture a host frame tree without guest script execution.
///
/// The trusted host supplies frame authority and real native snapshots. The
/// adapter validates the topology before capture, captures only the requested
/// scope, and compares a host-owned epoch around enumeration and capture. It
/// rejects host identity mismatches and never turns a host error into an empty
/// frame. A stable epoch is useful only if the host implements the full epoch
/// contract; cross-frame mapping and live post-return freshness remain unavailable.
pub fn capture_host_frame_layers<H: FrameLayerHost>(
    host: &mut H,
    snapshot_id: u64,
    scope: FrameLayerScope,
    max_items_per_frame: usize,
) -> Result<HostFrameLayerSnapshot, HostFrameCaptureError<H::Error>> {
    let (before, descriptors) = read_host_tree(host)?;
    validate_host_frame_budget::<H::Error>(&descriptors)?;
    let mut planned = plan_host_frames::<H::Error>(&descriptors)?;
    let plan = coordinate_frame_layers(snapshot_id, planned.clone(), scope)
        .map_err(HostFrameCaptureError::Invalid)?;
    capture_planned_frames(
        host,
        snapshot_id,
        &descriptors,
        &plan,
        &mut planned,
        max_items_per_frame,
    )?;
    let after = host.epoch().map_err(HostFrameCaptureError::Host)?;
    if before != after {
        return Err(HostFrameCaptureError::StaleEpoch { before, after });
    }
    let layers = coordinate_frame_layers(snapshot_id, planned, scope)
        .map_err(HostFrameCaptureError::Invalid)?;
    Ok(HostFrameLayerSnapshot {
        host_epoch: before,
        layers,
    })
}

/// Host-certified mapping of one child document into its parent document.
/// The matrix is CSS affine order `[a,b,c,d,e,f]`. It must include the host's
/// embedding border, transform and scroll offsets; this API cannot verify them.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct HostFrameTransform {
    pub snapshot_id: u64,
    pub host_epoch: u64,
    pub child_frame_id: u64,
    pub child_document_id: u64,
    pub child_revision: u64,
    pub parent_frame_id: u64,
    pub parent_document_id: u64,
    pub parent_revision: u64,
    pub embedding_source_id: u64,
    pub child_document_to_parent_document: [f64; 6],
}

/// Geometry derived from host transforms, without clip or visibility evidence.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct HostFrameProjection {
    pub frame_id: u64,
    pub root_document_quad: [[f64; 2]; 4],
    /// Values are mathematical results of host inputs, not verified browser geometry.
    pub host_transforms_verified: bool,
    /// A projected quad does not prove which pixels survive clips or occlusion.
    pub clipping_and_visibility_available: bool,
}

/// A projection cannot be produced without a complete, matching finite frame chain.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FrameProjectionError {
    #[error("frame {0} does not have captured layer evidence")]
    FrameNotCaptured(u64),
    #[error("frame {0} lacks document identity or revision")]
    MissingIdentity(u64),
    #[error("frame {0} is missing from the selected frame chain")]
    IncompleteChain(u64),
    #[error("frame {0} has no supplied transform")]
    MissingTransform(u64),
    #[error("frame {0} has duplicate supplied transforms")]
    DuplicateTransform(u64),
    #[error("frame {0} has stale or foreign transform identity")]
    TransformIdentity(u64),
    #[error("a supplied transform is outside the projected frame chain")]
    UnexpectedTransform,
    #[error("non-finite coordinates or transform")]
    NonFinite,
    #[error("transform input exceeds the frame budget")]
    TransformBudget,
}

impl HostFrameLayerSnapshot {
    /// Project a captured frame's document quad into root-document coordinates.
    ///
    /// Every supplied child-to-parent transform is checked against this capture's
    /// snapshot, host epoch, frame/document/revision and embedding IDs. Equality
    /// checks only join host-provided labels: the caller remains responsible for
    /// correct matrices and current native state. This does not apply clips,
    /// derive viewport coordinates, or establish visibility or pixel coverage.
    pub fn project_document_quad_to_root(
        &self,
        frame_id: u64,
        quad: [[f64; 2]; 4],
        transforms: &[HostFrameTransform],
    ) -> Result<HostFrameProjection, FrameProjectionError> {
        self.project_document_quad_to_root_inner(frame_id, quad, transforms, false)
    }

    fn project_document_quad_to_root_inner(
        &self,
        frame_id: u64,
        mut quad: [[f64; 2]; 4],
        transforms: &[HostFrameTransform],
        allow_ancestor: bool,
    ) -> Result<HostFrameProjection, FrameProjectionError> {
        validate_projection_input(quad, transforms)?;
        if !projection_frame_available(self, frame_id, allow_ancestor) {
            return Err(FrameProjectionError::FrameNotCaptured(frame_id));
        }
        let metadata = projection_metadata(self);
        let supplied = projection_transforms(transforms)?;
        let mut current = frame_id;
        let mut depth = 0;
        while current != self.layers.root_frame_id {
            if depth >= MAX_FRAME_DEPTH {
                return Err(FrameProjectionError::IncompleteChain(current));
            }
            let (parent, transform) = projection_step(self, current, &metadata, &supplied)?;
            apply_frame_transform(&mut quad, transform)?;
            current = parent;
            depth += 1;
        }
        if supplied.len() != depth {
            return Err(FrameProjectionError::UnexpectedTransform);
        }
        Ok(HostFrameProjection {
            frame_id,
            root_document_quad: quad,
            host_transforms_verified: false,
            clipping_and_visibility_available: false,
        })
    }
}

/// Host-attested document-space viewport for one frame in the captured chain.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct HostFrameViewport {
    pub snapshot_id: u64,
    pub host_epoch: u64,
    pub frame_id: u64,
    pub document_id: u64,
    pub revision: u64,
    /// Effective viewport rectangle [x, y, width, height] in document CSS pixels.
    pub document_rect: [f64; 4],
}

/// Floating point intersection of host viewports and a native layout quad.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct HostFrameViewportIntersection {
    pub frame_id: u64,
    pub fragment_id: usize,
    /// Root-document CSS-pixel vertices. An empty vector denotes an empty intersection.
    pub root_document_polygon: Vec<[f64; 2]>,
    /// Host geometry and freshness are not independently verified.
    pub host_geometry_verified: bool,
    /// CSS clips, masks, occlusion and raster visibility are not included.
    pub pixel_visibility_available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FrameViewportIntersectionError {
    #[error(transparent)]
    Projection(#[from] FrameProjectionError),
    #[error("frame viewport input does not match the capture chain")]
    InvalidViewportChain,
    #[error("viewport, polygon or transform is invalid or ill-conditioned")]
    InvalidGeometry,
    #[error("fragment is missing or capture is incomplete")]
    FragmentUnavailable,
    #[error("polygon work budget exceeded")]
    WorkBudget,
}

fn frame_cross(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

fn frame_polygon_clip(
    mut polygon: Vec<[f64; 2]>,
    clip: [[f64; 2]; 4],
) -> Result<Vec<[f64; 2]>, FrameViewportIntersectionError> {
    let orientation = frame_cross(clip[0], clip[1], clip[2]);
    if !orientation.is_finite() || orientation == 0.0 {
        return Err(FrameViewportIntersectionError::InvalidGeometry);
    }
    let sign = orientation.signum();
    for i in 0..4 {
        if polygon.is_empty() {
            break;
        }
        let a = clip[i];
        let b = clip[(i + 1) % 4];
        polygon = clip_frame_edge(&polygon, a, b, sign)?;
    }
    Ok(polygon)
}

impl HostFrameLayerSnapshot {
    /// Intersect one captured native quad with host viewport rectangles along the
    /// frame chain. The host must attest effective scroll, embedding offsets,
    /// transforms and topology at this snapshot and epoch. Matching labels do not
    /// validate those facts. The polygon uses f64 arithmetic with inclusive edges;
    /// boundary rounding can differ from a browser. Zero-area and edge-only
    /// intersections return an empty polygon. It excludes ancestor CSS and
    /// overflow clips, effects, occlusion and raster pixels.
    pub fn intersect_native_quad_with_frame_viewports(
        &self,
        frame_id: u64,
        fragment_id: usize,
        transforms: &[HostFrameTransform],
        viewports: &[HostFrameViewport],
    ) -> Result<HostFrameViewportIntersection, FrameViewportIntersectionError> {
        validate_viewport_budget(self, transforms, viewports)?;
        let item = viewport_fragment(self, frame_id, fragment_id)?;
        let quad = item.document_quad.map(|p| p.map(f64::from));
        let projected = self.project_document_quad_to_root(frame_id, quad, transforms)?;
        let (metadata, inputs) = viewport_inputs(self, viewports, transforms)?;
        let chain = viewport_chain(self, frame_id, &metadata, &inputs, viewports)?;
        let polygon = projected.root_document_quad.to_vec();
        validate_projected_polygon(&polygon)?;
        let (polygon, empty_viewport) = clip_frame_viewports(self, polygon, &chain, transforms)?;
        let polygon = finish_viewport_polygon(polygon, empty_viewport)?;
        Ok(HostFrameViewportIntersection {
            frame_id,
            fragment_id,
            root_document_polygon: polygon,
            host_geometry_verified: false,
            pixel_visibility_available: false,
        })
    }
}

fn clip_frame_edge(
    polygon: &[[f64; 2]],
    a: [f64; 2],
    b: [f64; 2],
    sign: f64,
) -> Result<Vec<[f64; 2]>, FrameViewportIntersectionError> {
    let mut next = Vec::with_capacity(polygon.len() + 1);
    let mut previous = *polygon.last().unwrap();
    let mut previous_side = frame_cross(a, b, previous) * sign;
    for &point in polygon {
        let side = frame_cross(a, b, point) * sign;
        if !side.is_finite() || !previous_side.is_finite() {
            return Err(FrameViewportIntersectionError::InvalidGeometry);
        }
        if (side >= 0.0) != (previous_side >= 0.0) {
            let t = previous_side / (previous_side - side);
            let crossing = [
                previous[0] + t * (point[0] - previous[0]),
                previous[1] + t * (point[1] - previous[1]),
            ];
            if crossing.iter().any(|v| !v.is_finite()) {
                return Err(FrameViewportIntersectionError::InvalidGeometry);
            }
            next.push(crossing);
        }
        if side >= 0.0 {
            next.push(point);
        }
        previous = point;
        previous_side = side;
    }
    if next.len() > 260 {
        return Err(FrameViewportIntersectionError::WorkBudget);
    }

    Ok(next)
}

fn plan_host_frames<E>(
    descriptors: &[HostFrameDescriptor],
) -> Result<Vec<FrameLayerRecord>, HostFrameCaptureError<E>> {
    let mut planned = Vec::with_capacity(descriptors.len());
    for frame in descriptors {
        if frame.unavailable.is_none() && (frame.document_id.is_none() || frame.revision.is_none())
        {
            return Err(HostFrameCaptureError::Invalid(
                FrameLayerError::IdentityMismatch(frame.frame_id),
            ));
        }
        planned.push(FrameLayerRecord {
            frame_id: frame.frame_id,
            parent_frame_id: frame.parent_frame_id,
            embedding_source_id: frame.embedding_source_id,
            document_id: frame.document_id,
            revision: frame.revision,
            access: frame.access,
            content: FrameLayerContent::Unavailable(
                frame
                    .unavailable
                    .unwrap_or(FrameUnavailable::NotCapturedForScope),
            ),
        });
    }

    Ok(planned)
}

fn capture_planned_frames<H: FrameLayerHost>(
    host: &mut H,
    snapshot_id: u64,
    descriptors: &[HostFrameDescriptor],
    plan: &FrameLayerSnapshot,
    planned: &mut [FrameLayerRecord],
    max_items_per_frame: usize,
) -> Result<(), HostFrameCaptureError<H::Error>> {
    let indices: BTreeMap<_, _> = descriptors
        .iter()
        .enumerate()
        .map(|(index, frame)| (frame.frame_id, index))
        .collect();
    let mut remaining = MAX_ITEMS;
    for frame in &plan.frames {
        let index = indices[&frame.frame_id];
        let descriptor = &descriptors[index];
        if descriptor.unavailable.is_some() {
            continue;
        }
        let budget = remaining.min(max_items_per_frame).min(10_000);
        let capture = host
            .capture_frame(snapshot_id, descriptor, budget)
            .map_err(HostFrameCaptureError::Host)?;
        if capture.items.len() > budget {
            return Err(HostFrameCaptureError::Invalid(FrameLayerError::ItemBudget));
        }
        remaining -= capture.items.len();
        planned[index].content = FrameLayerContent::Captured(capture);
    }

    Ok(())
}

fn validate_frame_layer(
    snapshot_id: u64,
    frame: &FrameLayerRecord,
    layer: &LayerStackSnapshot,
) -> Result<(), FrameLayerError> {
    validate_layer_identity(snapshot_id, frame, layer)?;
    let mut fragments = BTreeMap::new();
    for (position, item) in layer.items.iter().enumerate() {
        let valid = |id: usize| id < layer.total_items;
        if !valid(item.fragment_id)
            || fragments
                .insert(item.fragment_id, (position, item))
                .is_some()
            || invalid_layer_item(item, layer.total_items)
        {
            return Err(FrameLayerError::InvalidLayerReferences(frame.frame_id));
        }
    }
    validate_layer_roots(frame, layer)?;
    validate_layer_links(frame, layer, &fragments)?;
    validate_layout_chains(frame, layer, &fragments)?;

    Ok(())
}

fn register_frame_identity(
    frame: &FrameLayerRecord,
    frames: &BTreeMap<u64, FrameLayerRecord>,
    documents: &mut BTreeSet<u64>,
    embeddings: &mut BTreeSet<(u64, u64)>,
    roots: &mut Vec<u64>,
) -> Result<(), FrameLayerError> {
    if frames.contains_key(&frame.frame_id) {
        return Err(FrameLayerError::DuplicateFrame(frame.frame_id));
    }
    if let Some(document) = frame.document_id {
        if !documents.insert(document) {
            return Err(FrameLayerError::DuplicateDocument(document));
        }
    }
    match (frame.parent_frame_id, frame.embedding_source_id) {
        (None, None) => roots.push(frame.frame_id),
        (Some(parent), Some(embedding)) => {
            if parent == frame.frame_id {
                return Err(FrameLayerError::InvalidParent(frame.frame_id));
            }
            if !embeddings.insert((parent, embedding)) {
                return Err(FrameLayerError::DuplicateEmbedding);
            }
        }
        _ => return Err(FrameLayerError::InvalidParent(frame.frame_id)),
    }

    Ok(())
}

fn validate_frame_tree(
    frames: &BTreeMap<u64, FrameLayerRecord>,
    root: u64,
) -> Result<(), FrameLayerError> {
    for frame in frames.values() {
        let mut current = frame.frame_id;
        let mut seen = BTreeSet::new();
        while current != root {
            if seen.len() >= MAX_FRAME_DEPTH || !seen.insert(current) {
                return Err(FrameLayerError::InvalidTree);
            }
            let item = frames
                .get(&current)
                .ok_or(FrameLayerError::InvalidParent(frame.frame_id))?;
            current = item
                .parent_frame_id
                .ok_or(FrameLayerError::InvalidParent(frame.frame_id))?;
        }
    }

    Ok(())
}

fn frame_ancestors(frames: &BTreeMap<u64, FrameLayerRecord>, selected: u64) -> Vec<FrameAncestor> {
    let mut ancestors = Vec::new();
    let mut parent = frames[&selected].parent_frame_id;
    while let Some(id) = parent {
        let frame = &frames[&id];
        ancestors.push(FrameAncestor {
            frame_id: id,
            parent_frame_id: frame.parent_frame_id,
            embedding_source_id: frame.embedding_source_id,
            document_id: frame.document_id,
            revision: frame.revision,
            access: frame.access,
            unavailable_reason: match &frame.content {
                FrameLayerContent::Captured(_) => None,
                FrameLayerContent::Unavailable(reason) => Some(*reason),
            },
        });
        parent = frame.parent_frame_id;
    }
    ancestors.reverse();

    ancestors
}

fn order_selected_frames(
    mut frames: BTreeMap<u64, FrameLayerRecord>,
    selected: u64,
    include_descendants: bool,
) -> Vec<FrameLayerRecord> {
    let mut children = BTreeMap::<u64, Vec<u64>>::new();
    if include_descendants {
        for (&child, frame) in &frames {
            if let Some(parent) = frame.parent_frame_id {
                children.entry(parent).or_default().push(child);
            }
        }
    }
    let mut ordered = Vec::new();
    let mut pending = vec![selected];
    while let Some(id) = pending.pop() {
        if let Some(list) = children.get(&id) {
            pending.extend(list.iter().rev().copied());
        }
        ordered.push(frames.remove(&id).expect("validated frame tree"));
    }

    ordered
}

fn validate_layer_identity(
    snapshot_id: u64,
    frame: &FrameLayerRecord,
    layer: &LayerStackSnapshot,
) -> Result<(), FrameLayerError> {
    if layer.schema_version != 1
        || layer.identity.snapshot_id != snapshot_id
        || layer.identity.frame_id != frame.frame_id
        || Some(layer.identity.document_id) != frame.document_id
        || Some(layer.identity.revision) != frame.revision
    {
        return Err(FrameLayerError::IdentityMismatch(frame.frame_id));
    }
    validate_layer_item_budget(layer)?;
    validate_layer_counts(frame, layer)?;

    Ok(())
}

fn validate_layer_roots(
    frame: &FrameLayerRecord,
    layer: &LayerStackSnapshot,
) -> Result<(), FrameLayerError> {
    // Every complete native capture has one shared layout/paint root.
    // A truncated capture may omit a root, but two distinct visible roots
    // (or differing visible layout and paint roots) cannot be repaired by
    // omitted items and must still fail closed.
    let mut layout_roots = layer
        .items
        .iter()
        .filter(|item| item.layout_parent.is_none());
    let layout_root = layout_roots.next().map(|item| item.fragment_id);
    let mut paint_roots = layer
        .items
        .iter()
        .filter(|item| item.paint_parent.is_none());
    let paint_root = paint_roots.next().map(|item| item.fragment_id);
    if layout_roots.next().is_some()
        || paint_roots.next().is_some()
        || layout_root
            .zip(paint_root)
            .is_some_and(|(layout, paint)| layout != paint)
        || (!layer.items_truncated
            && !layer.items.is_empty()
            && (layout_root.is_none() || paint_root.is_none()))
    {
        return Err(FrameLayerError::InvalidLayerReferences(frame.frame_id));
    }

    Ok(())
}

fn validate_layer_links(
    frame: &FrameLayerRecord,
    layer: &LayerStackSnapshot,
    fragments: &BTreeMap<usize, (usize, &LayerItem)>,
) -> Result<(), FrameLayerError> {
    for (position, item) in layer.items.iter().enumerate() {
        validate_layer_item_links(frame, layer, fragments, position, item)?;
    }

    Ok(())
}

fn validate_layout_chains(
    frame: &FrameLayerRecord,
    layer: &LayerStackSnapshot,
    fragments: &BTreeMap<usize, (usize, &LayerItem)>,
) -> Result<(), FrameLayerError> {
    // Layout parents need not precede children in paint order. Walk each
    // present chain once and tolerate omitted parents in truncated output.
    let mut resolved = BTreeSet::new();
    for item in &layer.items {
        let mut path = BTreeSet::new();
        let mut current = Some(item.fragment_id);
        while let Some(id) = current {
            if resolved.contains(&id) {
                break;
            }
            let Some((_, fragment)) = fragments.get(&id) else {
                break;
            };
            if !path.insert(id) {
                return Err(FrameLayerError::InvalidLayerReferences(frame.frame_id));
            }
            current = fragment.layout_parent;
        }
        resolved.extend(path);
    }

    Ok(())
}

fn invalid_item_geometry(item: &LayerItem, total: usize) -> bool {
    let valid = |id: usize| id < total;
    !valid(item.context_id)
        || !item.own_opacity.is_finite()
        || !item.effective_group_opacity.is_finite()
        || item.world_transform.iter().any(|value| !value.is_finite())
        || item
            .document_quad
            .iter()
            .flatten()
            .any(|value| !value.is_finite())
}

fn invalid_item_rects(item: &LayerItem, _total: usize) -> bool {
    item.document_bounds.iter().any(|value| !value.is_finite())
        || item
            .border_or_fragment_rect
            .iter()
            .any(|value| !value.is_finite())
        || item
            .content_rect
            .is_some_and(|rect| rect.iter().any(|value| !value.is_finite()))
        || [&item.self_clip, &item.descendant_overflow_clip]
            .into_iter()
            .flatten()
            .any(|clip| {
                clip.rect.iter().any(|value| !value.is_finite())
                    || clip.radii.iter().flatten().any(|value| !value.is_finite())
            })
}

fn invalid_item_references(item: &LayerItem, total: usize) -> bool {
    let valid = |id: usize| id < total;
    item.layout_parent
        .is_some_and(|id| !valid(id) || id == item.fragment_id)
        || item
            .paint_parent
            .is_some_and(|id| !valid(id) || id == item.fragment_id)
        || item.replayed_clip_fragments.iter().any(|id| !valid(*id))
        || (item.creates_context != (item.context_id == item.fragment_id))
}

fn invalid_item_style_context(item: &LayerItem, _total: usize) -> bool {
    (item.creates_context == item.context_reasons.is_empty())
        || (item.context_reasons.iter().any(|reason| {
            matches!(
                reason,
                LayerContextReason::FixedPosition
                    | LayerContextReason::StickyPosition
                    | LayerContextReason::Isolation
                    | LayerContextReason::Containment
                    | LayerContextReason::Filter
                    | LayerContextReason::BackdropFilter
                    | LayerContextReason::Perspective
                    | LayerContextReason::ClipPath
                    | LayerContextReason::MaskImage
                    | LayerContextReason::BlendMode
                    | LayerContextReason::WillChange
                    | LayerContextReason::PresentedStyle
                    | LayerContextReason::IndividualIdentityTransform
            )
        }) && (!item.native_style_context_reasons_available
            || !item
                .context_reasons
                .contains(&LayerContextReason::NativeContextFlag)))
        || (item.paint_parent.is_none() != item.context_reasons.contains(&LayerContextReason::Root))
        || (item
            .context_reasons
            .contains(&LayerContextReason::PositionedZIndex)
            != (item.native_positioned && item.native_z_index.is_some()))
}

fn invalid_item_native_style(item: &LayerItem, _total: usize) -> bool {
    (item.context_reasons.contains(&LayerContextReason::Opacity) != (item.own_opacity < 1.0))
        || item.native_top_layer.is_some_and(|top| {
            !item.native_style_context_reasons_available
                || top.ordinal >= 10_000
                || (top.host_ranks_applied && top.host_rank.is_none())
                || (top.is_backdrop == (top.owner_layout_node_id == item.layout_node_id))
        })
        || matches!(&item.native_z_index_style, super::LayerNativeZIndexStyle::Value(value) if value.len() > 128)
        || (matches!(
            item.native_visibility,
            super::LayerNativeVisibility::Unavailable
        ) == item.native_style_context_reasons_available)
}

fn invalid_item_context_flags(item: &LayerItem, _total: usize) -> bool {
    (matches!(
        item.native_z_index_style,
        super::LayerNativeZIndexStyle::Unavailable
    ) == item.native_style_context_reasons_available)
        || (matches!(
            item.native_z_index_applicability,
            super::LayerNativeZIndexApplicability::Unavailable
        ) == item.native_style_context_reasons_available)
        || (item
            .context_reasons
            .contains(&LayerContextReason::NativeInFlowZIndex)
            && (item.native_positioned
                || item.native_z_index.is_none()
                || !item
                    .context_reasons
                    .contains(&LayerContextReason::NativeContextFlag)))
        || (!item.creates_context && item.paint_parent.is_none())
        || item
            .context_reasons
            .iter()
            .enumerate()
            .any(|(i, reason)| item.context_reasons[..i].contains(reason))
}

fn invalid_layer_item(item: &LayerItem, total: usize) -> bool {
    invalid_item_geometry(item, total)
        || invalid_item_rects(item, total)
        || invalid_item_references(item, total)
        || invalid_item_style_context(item, total)
        || invalid_item_native_style(item, total)
        || invalid_item_context_flags(item, total)
}

type FrameMetadata = (Option<u64>, Option<u64>, Option<u64>, Option<u64>);
fn validate_frame_content(
    snapshot_id: u64,
    frame: &FrameLayerRecord,
    item_count: &mut usize,
) -> Result<(), FrameLayerError> {
    if let FrameLayerContent::Captured(ref layer) = frame.content {
        validate_frame_layer(snapshot_id, frame, layer)?;
        *item_count = item_count
            .checked_add(layer.items.len())
            .ok_or(FrameLayerError::ItemBudget)?;
        if *item_count > MAX_ITEMS {
            return Err(FrameLayerError::ItemBudget);
        }
    } else if frame.document_id.is_some() != frame.revision.is_some() {
        return Err(FrameLayerError::IdentityMismatch(frame.frame_id));
    }

    Ok(())
}

fn read_host_tree<H: FrameLayerHost>(
    host: &mut H,
) -> Result<(u64, Vec<HostFrameDescriptor>), HostFrameCaptureError<H::Error>> {
    let before = host.epoch().map_err(HostFrameCaptureError::Host)?;
    let descriptors = host.frame_tree().map_err(HostFrameCaptureError::Host)?;
    let after_tree = host.epoch().map_err(HostFrameCaptureError::Host)?;
    if before != after_tree {
        return Err(HostFrameCaptureError::StaleEpoch {
            before,
            after: after_tree,
        });
    }

    Ok((before, descriptors))
}

fn validate_layer_item_budget(layer: &LayerStackSnapshot) -> Result<(), FrameLayerError> {
    if layer.items.len() > 10_000
        || layer.items.iter().any(|item| {
            item.source_ancestors.len() > 64
                || item.replayed_clip_fragments.len() > 64
                || item.context_reasons.len() > 19
        })
    {
        return Err(FrameLayerError::ItemBudget);
    }

    Ok(())
}

fn validate_layer_item_links(
    frame: &FrameLayerRecord,
    layer: &LayerStackSnapshot,
    fragments: &BTreeMap<usize, (usize, &LayerItem)>,
    position: usize,
    item: &LayerItem,
) -> Result<(), FrameLayerError> {
    validate_complete_layer_links(frame, layer, fragments, item)?;
    if let Some((_, context)) = fragments.get(&item.context_id) {
        if !context.creates_context {
            return Err(FrameLayerError::InvalidLayerReferences(frame.frame_id));
        }
    }
    if let Some((parent_position, parent)) = item.paint_parent.and_then(|id| fragments.get(&id)) {
        if *parent_position >= position
            || (!item.creates_context && item.context_id != parent.context_id)
        {
            return Err(FrameLayerError::InvalidLayerReferences(frame.frame_id));
        }
    }
    Ok(())
}

fn projection_metadata(snapshot: &HostFrameLayerSnapshot) -> BTreeMap<u64, FrameMetadata> {
    // Include selected-frame ancestors without exposing their document content.
    let mut metadata = BTreeMap::new();
    for frame in &snapshot.layers.ancestors {
        metadata.insert(
            frame.frame_id,
            (
                frame.parent_frame_id,
                frame.embedding_source_id,
                frame.document_id,
                frame.revision,
            ),
        );
    }
    for frame in &snapshot.layers.frames {
        metadata.insert(
            frame.frame_id,
            (
                frame.parent_frame_id,
                frame.embedding_source_id,
                frame.document_id,
                frame.revision,
            ),
        );
    }

    metadata
}

fn projection_transforms(
    transforms: &[HostFrameTransform],
) -> Result<BTreeMap<u64, &HostFrameTransform>, FrameProjectionError> {
    let mut supplied = BTreeMap::new();
    for transform in transforms {
        if supplied
            .insert(transform.child_frame_id, transform)
            .is_some()
        {
            return Err(FrameProjectionError::DuplicateTransform(
                transform.child_frame_id,
            ));
        }
        if transform
            .child_document_to_parent_document
            .iter()
            .any(|value| !value.is_finite())
        {
            return Err(FrameProjectionError::NonFinite);
        }
    }

    Ok(supplied)
}

fn projection_step<'a>(
    snapshot: &HostFrameLayerSnapshot,
    current: u64,
    metadata: &BTreeMap<u64, FrameMetadata>,
    supplied: &BTreeMap<u64, &'a HostFrameTransform>,
) -> Result<(u64, &'a HostFrameTransform), FrameProjectionError> {
    let &(parent, embedding, document, revision) = metadata
        .get(&current)
        .ok_or(FrameProjectionError::IncompleteChain(current))?;
    let parent = parent.ok_or(FrameProjectionError::IncompleteChain(current))?;
    let &(_, _, parent_document, parent_revision) = metadata
        .get(&parent)
        .ok_or(FrameProjectionError::IncompleteChain(parent))?;
    let (document, revision) = document
        .zip(revision)
        .ok_or(FrameProjectionError::MissingIdentity(current))?;
    let (parent_document, parent_revision) = parent_document
        .zip(parent_revision)
        .ok_or(FrameProjectionError::MissingIdentity(parent))?;
    let transform = supplied
        .get(&current)
        .ok_or(FrameProjectionError::MissingTransform(current))?;
    if (
        transform.snapshot_id,
        transform.host_epoch,
        transform.child_frame_id,
        transform.child_document_id,
        transform.child_revision,
        transform.parent_frame_id,
        transform.parent_document_id,
        transform.parent_revision,
        Some(transform.embedding_source_id),
    ) != (
        snapshot.layers.snapshot_id,
        snapshot.host_epoch,
        current,
        document,
        revision,
        parent,
        parent_document,
        parent_revision,
        embedding,
    ) {
        return Err(FrameProjectionError::TransformIdentity(current));
    }

    Ok((parent, transform))
}

fn apply_frame_transform(
    quad: &mut [[f64; 2]; 4],
    transform: &HostFrameTransform,
) -> Result<(), FrameProjectionError> {
    let [a, b, c, d, e, f] = transform.child_document_to_parent_document;
    for point in quad {
        let [x, y] = *point;
        *point = [a * x + c * y + e, b * x + d * y + f];
        if point.iter().any(|value| !value.is_finite()) {
            return Err(FrameProjectionError::NonFinite);
        }
    }

    Ok(())
}

type ViewportMetadata = (Option<u64>, Option<u64>, Option<u64>);
fn validate_frame_budget(records: &[FrameLayerRecord]) -> Result<(), FrameLayerError> {
    if records.is_empty() || records.len() > MAX_FRAMES {
        return Err(FrameLayerError::FrameBudget);
    }

    Ok(())
}

fn validate_host_frame_budget<E>(
    descriptors: &[HostFrameDescriptor],
) -> Result<(), HostFrameCaptureError<E>> {
    if descriptors.is_empty() || descriptors.len() > MAX_FRAMES {
        return Err(HostFrameCaptureError::Invalid(FrameLayerError::FrameBudget));
    }

    Ok(())
}

fn projection_frame_available(
    snapshot: &HostFrameLayerSnapshot,
    frame_id: u64,
    allow_ancestor: bool,
) -> bool {
    snapshot.layers.frames.iter().any(|frame| {
        frame.frame_id == frame_id && matches!(frame.content, FrameLayerContent::Captured(_))
    }) || (allow_ancestor
        && snapshot
            .layers
            .ancestors
            .iter()
            .any(|frame| frame.frame_id == frame_id))
}

fn validate_layer_counts(
    frame: &FrameLayerRecord,
    layer: &LayerStackSnapshot,
) -> Result<(), FrameLayerError> {
    if layer.total_items < layer.items.len()
        || layer.items_truncated != (layer.total_items > layer.items.len())
        || (layer.work_budget_exceeded && !layer.items.is_empty())
    {
        return Err(FrameLayerError::IdentityMismatch(frame.frame_id));
    }

    Ok(())
}

fn validate_complete_layer_links(
    frame: &FrameLayerRecord,
    layer: &LayerStackSnapshot,
    fragments: &BTreeMap<usize, (usize, &LayerItem)>,
    item: &LayerItem,
) -> Result<(), FrameLayerError> {
    if !layer.items_truncated
        && (!fragments.contains_key(&item.context_id)
            || item
                .layout_parent
                .is_some_and(|id| !fragments.contains_key(&id))
            || item
                .paint_parent
                .is_some_and(|id| !fragments.contains_key(&id))
            || item
                .replayed_clip_fragments
                .iter()
                .any(|id| !fragments.contains_key(id)))
    {
        return Err(FrameLayerError::InvalidLayerReferences(frame.frame_id));
    }

    Ok(())
}

fn viewport_fragment(
    snapshot: &HostFrameLayerSnapshot,
    frame_id: u64,
    fragment_id: usize,
) -> Result<&LayerItem, FrameViewportIntersectionError> {
    let frame = snapshot
        .layers
        .frames
        .iter()
        .find(|frame| frame.frame_id == frame_id)
        .ok_or(FrameViewportIntersectionError::FragmentUnavailable)?;
    let FrameLayerContent::Captured(stack) = &frame.content else {
        return Err(FrameViewportIntersectionError::FragmentUnavailable);
    };
    validate_viewport_stack(snapshot, frame, frame_id, stack)?;
    let mut found = stack
        .items
        .iter()
        .filter(|item| item.fragment_id == fragment_id);
    let item = found
        .next()
        .ok_or(FrameViewportIntersectionError::FragmentUnavailable)?;
    if found.next().is_some() {
        return Err(FrameViewportIntersectionError::FragmentUnavailable);
    }

    Ok(item)
}

type ViewportInputs<'a> = (
    BTreeMap<u64, ViewportMetadata>,
    BTreeMap<u64, &'a HostFrameViewport>,
);

fn viewport_inputs<'a>(
    snapshot: &HostFrameLayerSnapshot,
    viewports: &'a [HostFrameViewport],
    transforms: &[HostFrameTransform],
) -> Result<ViewportInputs<'a>, FrameViewportIntersectionError> {
    let mut metadata = BTreeMap::new();
    for a in &snapshot.layers.ancestors {
        if metadata
            .insert(a.frame_id, (a.parent_frame_id, a.document_id, a.revision))
            .is_some()
        {
            return Err(FrameViewportIntersectionError::InvalidViewportChain);
        }
    }
    for f in &snapshot.layers.frames {
        if metadata
            .insert(f.frame_id, (f.parent_frame_id, f.document_id, f.revision))
            .is_some()
        {
            return Err(FrameViewportIntersectionError::InvalidViewportChain);
        }
    }
    let mut inputs = BTreeMap::new();
    for viewport in viewports {
        if inputs.insert(viewport.frame_id, viewport).is_some() {
            return Err(FrameViewportIntersectionError::InvalidViewportChain);
        }
    }

    validate_viewport_transforms(transforms)?;
    Ok((metadata, inputs))
}

fn validate_viewport_transforms(
    transforms: &[HostFrameTransform],
) -> Result<(), FrameViewportIntersectionError> {
    for transform in transforms {
        let [a, b, c, d, _, _] = transform.child_document_to_parent_document;
        let scale = a.abs().max(b.abs()).max(c.abs()).max(d.abs());
        if scale == 0.0
            || !(a * d - b * c).is_finite()
            || (a * d - b * c).abs() <= 1e-12 * scale * scale
        {
            return Err(FrameViewportIntersectionError::InvalidGeometry);
        }
    }

    Ok(())
}

fn viewport_chain<'a>(
    snapshot: &HostFrameLayerSnapshot,
    frame_id: u64,
    metadata: &BTreeMap<u64, ViewportMetadata>,
    inputs: &BTreeMap<u64, &'a HostFrameViewport>,
    viewports: &[HostFrameViewport],
) -> Result<Vec<(u64, &'a HostFrameViewport)>, FrameViewportIntersectionError> {
    let mut current = frame_id;
    let mut chain = Vec::new();
    loop {
        if chain.len() > MAX_FRAME_DEPTH {
            return Err(FrameViewportIntersectionError::WorkBudget);
        }
        let &(parent, document, revision) = metadata
            .get(&current)
            .ok_or(FrameViewportIntersectionError::InvalidViewportChain)?;
        let viewport = inputs
            .get(&current)
            .ok_or(FrameViewportIntersectionError::InvalidViewportChain)?;
        if (
            viewport.snapshot_id,
            viewport.host_epoch,
            Some(viewport.document_id),
            Some(viewport.revision),
        ) != (
            snapshot.layers.snapshot_id,
            snapshot.host_epoch,
            document,
            revision,
        ) {
            return Err(FrameViewportIntersectionError::InvalidViewportChain);
        }
        chain.push((current, *viewport));
        if current == snapshot.layers.root_frame_id {
            break;
        }
        current = parent.ok_or(FrameViewportIntersectionError::InvalidViewportChain)?;
    }
    if chain.len() != viewports.len() {
        return Err(FrameViewportIntersectionError::InvalidViewportChain);
    }

    Ok(chain)
}

fn validate_projected_polygon(polygon: &[[f64; 2]]) -> Result<(), FrameViewportIntersectionError> {
    let mut turn = 0.0_f64;
    for i in 0..4 {
        let cross = frame_cross(polygon[i], polygon[(i + 1) % 4], polygon[(i + 2) % 4]);
        if !cross.is_finite() {
            return Err(FrameViewportIntersectionError::InvalidGeometry);
        }
        if cross != 0.0 {
            if turn != 0.0 && turn.signum() != cross.signum() {
                return Err(FrameViewportIntersectionError::InvalidGeometry);
            }
            turn = cross;
        }
    }
    if polygon
        .iter()
        .flatten()
        .any(|v| !v.is_finite() || v.abs() > 1e9)
    {
        return Err(FrameViewportIntersectionError::InvalidGeometry);
    }

    Ok(())
}

fn clip_frame_viewports(
    snapshot: &HostFrameLayerSnapshot,
    mut polygon: Vec<[f64; 2]>,
    chain: &[(u64, &HostFrameViewport)],
    transforms: &[HostFrameTransform],
) -> Result<(Vec<[f64; 2]>, bool), FrameViewportIntersectionError> {
    let mut empty_viewport = false;
    for (index, (id, viewport)) in chain.iter().enumerate() {
        let [x, y, w, h] = viewport.document_rect;
        validate_viewport_rect([x, y, w, h])?;
        if w == 0.0 || h == 0.0 {
            empty_viewport = true;
            continue;
        }
        let viewport_quad = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        let suffix: Vec<_> = chain[index..chain.len() - 1]
            .iter()
            .map(|(frame, _)| {
                transforms
                    .iter()
                    .find(|t| t.child_frame_id == *frame)
                    .cloned()
                    .ok_or(FrameViewportIntersectionError::InvalidViewportChain)
            })
            .collect::<Result<_, _>>()?;
        let clip = snapshot
            .project_document_quad_to_root_inner(*id, viewport_quad, &suffix, true)?
            .root_document_quad;
        if clip
            .iter()
            .flatten()
            .any(|v| !v.is_finite() || v.abs() > 1e9)
        {
            return Err(FrameViewportIntersectionError::InvalidGeometry);
        }
        polygon = frame_polygon_clip(polygon, clip)?;
    }

    Ok((polygon, empty_viewport))
}

fn validate_projection_input(
    quad: [[f64; 2]; 4],
    transforms: &[HostFrameTransform],
) -> Result<(), FrameProjectionError> {
    if transforms.len() > MAX_FRAMES {
        return Err(FrameProjectionError::TransformBudget);
    }
    if quad.iter().flatten().any(|value| !value.is_finite()) {
        return Err(FrameProjectionError::NonFinite);
    }

    Ok(())
}

fn validate_viewport_budget(
    snapshot: &HostFrameLayerSnapshot,
    transforms: &[HostFrameTransform],
    viewports: &[HostFrameViewport],
) -> Result<(), FrameViewportIntersectionError> {
    if transforms.len() > MAX_FRAME_DEPTH
        || viewports.len() > MAX_FRAME_DEPTH + 1
        || snapshot
            .layers
            .frames
            .len()
            .saturating_add(snapshot.layers.ancestors.len())
            > MAX_FRAMES
    {
        return Err(FrameViewportIntersectionError::WorkBudget);
    }

    Ok(())
}

fn finish_viewport_polygon(
    mut polygon: Vec<[f64; 2]>,
    empty_viewport: bool,
) -> Result<Vec<[f64; 2]>, FrameViewportIntersectionError> {
    // Zero-area intersections do not enclose a visible region, even if the
    // inclusive clipper retained repeated or collinear edge points.
    let area = if polygon.len() < 3 {
        0.0
    } else {
        (1..polygon.len() - 1)
            .map(|i| frame_cross(polygon[0], polygon[i], polygon[i + 1]))
            .sum::<f64>()
    };
    if !area.is_finite() {
        return Err(FrameViewportIntersectionError::InvalidGeometry);
    }
    if empty_viewport || area == 0.0 {
        polygon.clear();
    }

    Ok(polygon)
}

fn validate_viewport_stack(
    snapshot: &HostFrameLayerSnapshot,
    frame: &FrameLayerRecord,
    frame_id: u64,
    stack: &LayerStackSnapshot,
) -> Result<(), FrameViewportIntersectionError> {
    if stack.work_budget_exceeded
        || stack.items_truncated
        || stack.items.len() > 10_000
        || stack.total_items != stack.items.len()
        || stack.identity.snapshot_id != snapshot.layers.snapshot_id
        || stack.identity.frame_id != frame_id
        || Some(stack.identity.document_id) != frame.document_id
        || Some(stack.identity.revision) != frame.revision
    {
        return Err(FrameViewportIntersectionError::FragmentUnavailable);
    }

    Ok(())
}

fn validate_viewport_rect([x, y, w, h]: [f64; 4]) -> Result<(), FrameViewportIntersectionError> {
    if [x, y, w, h].iter().any(|v| !v.is_finite() || v.abs() > 1e9) || w < 0.0 || h < 0.0 {
        return Err(FrameViewportIntersectionError::InvalidGeometry);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout_snapshot::{LayerCapabilities, LayerCaptureIdentity, LayerUnavailable};

    fn captured(frame_id: u64, parent: Option<(u64, u64)>) -> FrameLayerRecord {
        let identity = LayerCaptureIdentity {
            snapshot_id: 7,
            frame_id,
            document_id: frame_id + 100,
            revision: 3,
        };
        let capabilities = LayerCapabilities {
            frame_tree: LayerUnavailable::HostFrameTreeRequired,
            revision_validation: LayerUnavailable::HostRevisionValidationRequired,
            content: LayerUnavailable::ContentNotCaptured,
            visibility: LayerUnavailable::VisibilityNotEstablished,
            hit_testing: LayerUnavailable::HitTestingNotCaptured,
            top_layer: LayerUnavailable::TopLayerNotCaptured,
            browser_paint_parity: LayerUnavailable::BrowserPaintParityNotEstablished,
            clip_geometry: LayerUnavailable::ClipGeometryNotCaptured,
        };
        FrameLayerRecord {
            frame_id,
            parent_frame_id: parent.map(|p| p.0),
            embedding_source_id: parent.map(|p| p.1),
            document_id: Some(frame_id + 100),
            revision: Some(3),
            access: FrameAccess::SameOrigin,
            content: FrameLayerContent::Captured(LayerStackSnapshot {
                schema_version: 1,
                identity,
                viewport_css_px: [400.0, 220.0],
                capabilities,
                total_items: 0,
                items_truncated: false,
                work_budget_exceeded: false,
                items: Vec::new(),
            }),
        }
    }

    fn unavailable(id: u64, parent: u64, source: u64) -> FrameLayerRecord {
        FrameLayerRecord {
            frame_id: id,
            parent_frame_id: Some(parent),
            embedding_source_id: Some(source),
            document_id: None,
            revision: None,
            access: FrameAccess::CrossOrigin,
            content: FrameLayerContent::Unavailable(FrameUnavailable::AccessDenied),
        }
    }

    #[test]
    fn full_and_selected_tree_keep_placeholders_and_ancestor_metadata() {
        let frames = vec![
            captured(3, Some((2, 20))),
            unavailable(4, 1, 11),
            captured(1, None),
            captured(2, Some((1, 10))),
        ];
        let all =
            coordinate_frame_layers(7, frames.clone(), FrameLayerScope::RootWithFrames).unwrap();
        assert_eq!(
            all.frames.iter().map(|f| f.frame_id).collect::<Vec<_>>(),
            [1, 2, 3, 4]
        );
        assert!(matches!(
            all.frames[3].content,
            FrameLayerContent::Unavailable(FrameUnavailable::AccessDenied)
        ));
        assert!(!all.root_coordinate_mapping_available && !all.live_revision_validation_available);
        let nested = coordinate_frame_layers(
            7,
            frames.clone(),
            FrameLayerScope::Frame {
                frame_id: 2,
                include_descendants: false,
            },
        )
        .unwrap();
        assert_eq!(
            nested.frames.iter().map(|f| f.frame_id).collect::<Vec<_>>(),
            [2]
        );
        assert_eq!(
            nested
                .ancestors
                .iter()
                .map(|f| f.frame_id)
                .collect::<Vec<_>>(),
            [1]
        );
        let nested = coordinate_frame_layers(
            7,
            frames,
            FrameLayerScope::Frame {
                frame_id: 2,
                include_descendants: true,
            },
        )
        .unwrap();
        assert_eq!(
            nested.frames.iter().map(|f| f.frame_id).collect::<Vec<_>>(),
            [2, 3]
        );
        assert_eq!(nested.frames[0].embedding_source_id, Some(10));
        let mut blocked_root = unavailable(1, 0, 0);
        blocked_root.parent_frame_id = None;
        blocked_root.embedding_source_id = None;
        let nested = coordinate_frame_layers(
            7,
            vec![blocked_root, captured(2, Some((1, 10)))],
            FrameLayerScope::Frame {
                frame_id: 2,
                include_descendants: false,
            },
        )
        .unwrap();
        assert_eq!(
            nested.ancestors[0].unavailable_reason,
            Some(FrameUnavailable::AccessDenied)
        );
    }

    #[test]
    fn rejects_foreign_stale_or_malformed_frame_records() {
        let root = captured(1, None);
        let mut stale = captured(2, Some((1, 10)));
        stale.revision = Some(4);
        assert!(matches!(
            coordinate_frame_layers(
                7,
                vec![root.clone(), stale],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::IdentityMismatch(2))
        ));
        let foreign = captured(2, Some((1, 10)));
        assert!(matches!(
            coordinate_frame_layers(
                8,
                vec![root.clone(), foreign],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::IdentityMismatch(1))
        ));
        assert!(matches!(
            coordinate_frame_layers(
                7,
                vec![root.clone(), root.clone()],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::DuplicateFrame(1))
        ));
        let mut duplicate_doc = captured(2, Some((1, 10)));
        duplicate_doc.document_id = root.document_id;
        assert!(matches!(
            coordinate_frame_layers(
                7,
                vec![root.clone(), duplicate_doc],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::DuplicateDocument(101))
        ));
        assert!(matches!(
            coordinate_frame_layers(
                7,
                vec![
                    root.clone(),
                    captured(2, Some((1, 10))),
                    captured(3, Some((1, 10)))
                ],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::DuplicateEmbedding)
        ));
        assert!(matches!(
            coordinate_frame_layers(
                7,
                vec![root.clone(), captured(2, Some((9, 10)))],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::InvalidParent(2))
        ));
        assert!(matches!(
            coordinate_frame_layers(
                7,
                vec![
                    root.clone(),
                    captured(2, Some((3, 10))),
                    captured(3, Some((2, 11)))
                ],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::InvalidTree)
        ));
        assert!(matches!(
            coordinate_frame_layers(
                7,
                vec![root],
                FrameLayerScope::Frame {
                    frame_id: 9,
                    include_descendants: false
                }
            ),
            Err(FrameLayerError::MissingFrame(9))
        ));
    }
    #[cfg(feature = "serde")]
    #[test]
    fn serialization_preserves_unavailable_frames_and_scope() {
        let output = coordinate_frame_layers(
            7,
            vec![captured(1, None), unavailable(2, 1, 10)],
            FrameLayerScope::RootWithFrames,
        )
        .unwrap();
        let value = serde_json::to_value(output).unwrap();
        assert_eq!(value["schema_version"], 1);
        assert_eq!(value["frames"][1]["access"], "cross_origin");
        assert_eq!(
            value["frames"][1]["content"]["unavailable"],
            "access_denied"
        );
        assert_eq!(value["root_coordinate_mapping_available"], false);
    }
    #[test]
    fn bounds_and_inconsistent_item_counts_fail_closed() {
        let mut records = vec![captured(1, None)];
        records.extend((2..=1025).map(|id| unavailable(id, 1, id)));
        assert!(matches!(
            coordinate_frame_layers(7, records, FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::FrameBudget)
        ));
        let mut frame = captured(1, None);
        if let FrameLayerContent::Captured(ref mut layer) = frame.content {
            layer.total_items = 1;
        }
        assert!(matches!(
            coordinate_frame_layers(7, vec![frame], FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::IdentityMismatch(1))
        ));
    }
    #[test]
    fn rejects_invalid_fragment_joins_and_accepts_truncated_references() {
        use crate::layout_snapshot::{LayerFragmentKind, LayerItem};
        let item = LayerItem {
            fragment_id: 0,
            layout_node_id: 0,
            source_id: None,
            source_ancestors: vec![],
            source_ancestors_truncated: false,
            layout_parent: None,
            paint_parent: Some(1),
            context_id: 1,
            creates_context: false,
            context_reasons: vec![],
            native_style_context_reasons_available: false,
            native_positioned: false,
            native_visibility: super::super::LayerNativeVisibility::Unavailable,
            native_top_layer: None,
            own_opacity: 1.0,
            effective_group_opacity: 1.0,
            native_z_index: None,
            native_z_index_style: super::super::LayerNativeZIndexStyle::Unavailable,
            native_z_index_applicability: super::super::LayerNativeZIndexApplicability::Unavailable,
            kind: LayerFragmentKind::BorderBox,
            border_or_fragment_rect: [0.0; 4],
            content_rect: None,
            document_quad: [[0.0; 2]; 4],
            document_bounds: [0.0; 4],
            world_transform: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            self_clip: None,
            descendant_overflow_clip: None,
            replayed_clip_fragments: vec![],
            replayed_clips_truncated: false,
        };
        let mut frame = captured(1, None);
        if let FrameLayerContent::Captured(ref mut layer) = frame.content {
            layer.total_items = 2;
            layer.items_truncated = true;
            layer.items.push(item.clone());
        }
        assert!(
            coordinate_frame_layers(7, vec![frame.clone()], FrameLayerScope::RootWithFrames)
                .is_ok()
        );
        if let FrameLayerContent::Captured(ref mut layer) = frame.content {
            layer.items[0].context_id = 2;
        }
        assert!(matches!(
            coordinate_frame_layers(7, vec![frame.clone()], FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::InvalidLayerReferences(1))
        ));
        if let FrameLayerContent::Captured(ref mut layer) = frame.content {
            layer.items[0].context_id = 0;
            layer.items.push(item.clone());
            layer.items_truncated = false;
        }
        assert!(matches!(
            coordinate_frame_layers(7, vec![frame.clone()], FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::InvalidLayerReferences(1))
        ));
        let mut root = item.clone();
        root.fragment_id = 0;
        root.context_id = 0;
        root.creates_context = true;
        root.context_reasons = vec![LayerContextReason::Root];
        root.paint_parent = None;
        let mut child = item;
        child.fragment_id = 1;
        child.context_id = 0;
        child.paint_parent = Some(0);
        child.layout_parent = Some(0);
        if let FrameLayerContent::Captured(ref mut layer) = frame.content {
            layer.items = vec![root.clone(), child.clone()];
        }
        assert!(
            coordinate_frame_layers(7, vec![frame.clone()], FrameLayerScope::RootWithFrames)
                .is_ok()
        );
        if let FrameLayerContent::Captured(ref mut layer) = frame.content {
            layer.items[1].paint_parent = Some(1);
        }
        assert!(matches!(
            coordinate_frame_layers(7, vec![frame.clone()], FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::InvalidLayerReferences(1))
        ));
        if let FrameLayerContent::Captured(ref mut layer) = frame.content {
            layer.items = vec![root.clone(), child.clone()];
            layer.items[0].layout_parent = Some(1);
        }
        assert!(matches!(
            coordinate_frame_layers(7, vec![frame.clone()], FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::InvalidLayerReferences(1))
        ));
        if let FrameLayerContent::Captured(ref mut layer) = frame.content {
            layer.items = vec![root.clone(), child.clone()];
            layer.items[1].context_id = 1;
        }
        assert!(matches!(
            coordinate_frame_layers(7, vec![frame.clone()], FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::InvalidLayerReferences(1))
        ));
        if let FrameLayerContent::Captured(ref mut layer) = frame.content {
            layer.items = vec![root.clone(), child.clone()];
            layer.items[0].paint_parent = Some(1);
        }
        assert!(matches!(
            coordinate_frame_layers(7, vec![frame.clone()], FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::InvalidLayerReferences(1))
        ));
        rejects_disconnected_and_malformed_items(frame, root, child);
    }

    #[cfg(test)]
    fn rejects_disconnected_and_malformed_items(
        mut frame: FrameLayerRecord,
        root: LayerItem,
        child: LayerItem,
    ) {
        // A non-root with no layout parent is disconnected in a complete capture.
        if let FrameLayerContent::Captured(ref mut layer) = frame.content {
            layer.items = vec![root.clone(), child.clone()];
            layer.items[1].layout_parent = None;
        }
        assert!(matches!(
            coordinate_frame_layers(7, vec![frame.clone()], FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::InvalidLayerReferences(1))
        ));
        // Two independent layout/paint roots are not a valid single-document tree.
        if let FrameLayerContent::Captured(ref mut layer) = frame.content {
            let mut other_root = root.clone();
            other_root.fragment_id = 1;
            other_root.context_id = 1;
            layer.items = vec![root.clone(), other_root];
        }
        assert!(matches!(
            coordinate_frame_layers(7, vec![frame.clone()], FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::InvalidLayerReferences(1))
        ));
        // If both roots are visible they must match, even in a truncated capture.
        if let FrameLayerContent::Captured(ref mut layer) = frame.content {
            layer.total_items = 3;
            layer.items_truncated = true;
            layer.items = vec![root.clone(), child.clone()];
            layer.items[0].layout_parent = Some(2);
            layer.items[1].layout_parent = None;
        }
        assert!(matches!(
            coordinate_frame_layers(7, vec![frame.clone()], FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::InvalidLayerReferences(1))
        ));
        if let FrameLayerContent::Captured(ref mut layer) = frame.content {
            layer.total_items = 2;
            layer.items_truncated = false;
            layer.items = vec![root.clone(), child.clone()];
            layer.items[1].self_clip = Some(super::super::LayerClip {
                rect: [f32::NAN, 0.0, 1.0, 1.0],
                radii: [[0.0; 2]; 4],
            });
        }
        assert!(matches!(
            coordinate_frame_layers(7, vec![frame.clone()], FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::InvalidLayerReferences(1))
        ));
        if let FrameLayerContent::Captured(ref mut layer) = frame.content {
            layer.items = vec![root, child];
            layer.items[1].context_reasons = vec![super::super::LayerContextReason::Opacity; 20];
        }
        assert!(matches!(
            coordinate_frame_layers(7, vec![frame], FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::ItemBudget)
        ));
    }

    fn root_item() -> crate::layout_snapshot::LayerItem {
        crate::layout_snapshot::LayerItem {
            fragment_id: 0,
            layout_node_id: 0,
            source_id: None,
            source_ancestors: vec![],
            source_ancestors_truncated: false,
            layout_parent: None,
            paint_parent: None,
            context_id: 0,
            creates_context: true,
            context_reasons: vec![LayerContextReason::Root],
            native_style_context_reasons_available: false,
            native_positioned: false,
            native_visibility: super::super::LayerNativeVisibility::Unavailable,
            native_top_layer: None,
            own_opacity: 1.0,
            effective_group_opacity: 1.0,
            native_z_index: None,
            native_z_index_style: super::super::LayerNativeZIndexStyle::Unavailable,
            native_z_index_applicability: super::super::LayerNativeZIndexApplicability::Unavailable,
            kind: super::super::LayerFragmentKind::BorderBox,
            border_or_fragment_rect: [0.0; 4],
            content_rect: None,
            document_quad: [[0.0; 2]; 4],
            document_bounds: [0.0; 4],
            world_transform: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            self_clip: None,
            descendant_overflow_clip: None,
            replayed_clip_fragments: vec![],
            replayed_clips_truncated: false,
        }
    }

    fn frame_with_items(items: Vec<crate::layout_snapshot::LayerItem>) -> FrameLayerRecord {
        let mut frame = captured(1, None);
        if let FrameLayerContent::Captured(ref mut stack) = frame.content {
            stack.total_items = items.len();
            stack.items = items;
        }
        frame
    }

    #[test]
    fn malformed_parent_pairs_and_missing_host_identity_never_capture() {
        for (parent_frame_id, embedding_source_id) in
            [(Some(1), Some(10)), (Some(2), None), (None, Some(10))]
        {
            let mut frame = captured(1, None);
            frame.parent_frame_id = parent_frame_id;
            frame.embedding_source_id = embedding_source_id;
            assert_eq!(
                coordinate_frame_layers(7, vec![frame], FrameLayerScope::RootWithFrames),
                Err(FrameLayerError::InvalidParent(1))
            );
        }
        for missing_document in [true, false] {
            let mut root = descriptor(&captured(1, None));
            if missing_document {
                root.document_id = None;
            } else {
                root.revision = None;
            }
            let mut host = TestHost {
                descriptors: vec![root],
                ..Default::default()
            };
            assert!(matches!(
                capture_host_frame_layers(&mut host, 7, FrameLayerScope::RootWithFrames, 1),
                Err(HostFrameCaptureError::Invalid(
                    FrameLayerError::IdentityMismatch(1)
                ))
            ));
            assert!(host.calls.is_empty());
        }
    }

    #[test]
    fn native_context_claims_require_coherent_evidence() {
        use super::super::{
            LayerNativeVisibility, LayerNativeZIndexApplicability, LayerNativeZIndexStyle,
        };
        let mut native = root_item();
        native.native_style_context_reasons_available = true;
        native.native_visibility = LayerNativeVisibility::Visible;
        native.native_z_index_style = LayerNativeZIndexStyle::Absent;
        native.native_z_index_applicability = LayerNativeZIndexApplicability::DoesNotApply;
        native
            .context_reasons
            .push(LayerContextReason::NativeContextFlag);
        native
            .context_reasons
            .push(LayerContextReason::FixedPosition);
        assert!(coordinate_frame_layers(
            7,
            vec![frame_with_items(vec![native.clone()])],
            FrameLayerScope::RootWithFrames
        )
        .is_ok());

        let mut mutations: Vec<(&str, crate::layout_snapshot::LayerItem)> = Vec::new();
        let mut item = native.clone();
        item.native_style_context_reasons_available = false;
        mutations.push(("missing native provenance", item));
        let mut item = native.clone();
        item.context_reasons
            .retain(|reason| *reason != LayerContextReason::NativeContextFlag);
        mutations.push(("missing native context flag", item));
        let mut item = native.clone();
        item.native_z_index_style = LayerNativeZIndexStyle::Value("1".repeat(129));
        mutations.push(("oversized native style", item));
        let mut item = native.clone();
        item.context_reasons
            .push(LayerContextReason::NativeInFlowZIndex);
        mutations.push(("missing in-flow z index", item));
        let mut item = native.clone();
        item.context_reasons
            .push(LayerContextReason::NativeInFlowZIndex);
        item.native_z_index = Some(2);
        item.native_positioned = true;
        item.context_reasons
            .push(LayerContextReason::PositionedZIndex);
        mutations.push(("positioned box claims in-flow z index", item));
        let mut item = native.clone();
        item.context_reasons
            .push(LayerContextReason::NativeInFlowZIndex);
        item.native_z_index = Some(2);
        item.context_reasons.retain(|reason| {
            !matches!(
                reason,
                LayerContextReason::NativeContextFlag | LayerContextReason::FixedPosition
            )
        });
        mutations.push(("in-flow z index lacks native flag", item));
        for (case, item) in mutations {
            assert_eq!(
                coordinate_frame_layers(
                    7,
                    vec![frame_with_items(vec![item])],
                    FrameLayerScope::RootWithFrames
                ),
                Err(FrameLayerError::InvalidLayerReferences(1)),
                "{case}"
            );
        }
        native
            .context_reasons
            .push(LayerContextReason::NativeInFlowZIndex);
        native.native_z_index = Some(2);
        assert!(coordinate_frame_layers(
            7,
            vec![frame_with_items(vec![native])],
            FrameLayerScope::RootWithFrames
        )
        .is_ok());
    }

    #[test]
    fn top_layer_pairs_reject_incoherent_ownership_and_ranks() {
        use super::super::{
            LayerNativeTopLayerBox, LayerNativeVisibility, LayerNativeZIndexApplicability,
            LayerNativeZIndexStyle,
        };
        let mut root = root_item();
        root.native_style_context_reasons_available = true;
        root.native_visibility = LayerNativeVisibility::Visible;
        root.native_z_index_style = LayerNativeZIndexStyle::Absent;
        root.native_z_index_applicability = LayerNativeZIndexApplicability::DoesNotApply;
        let top = LayerNativeTopLayerBox {
            ordinal: 0,
            owner_layout_node_id: root.layout_node_id,
            is_backdrop: false,
            host_rank: Some(3),
            host_ranks_applied: true,
            backdrop_kind: None,
        };
        root.native_top_layer = Some(top);
        assert!(coordinate_frame_layers(
            7,
            vec![frame_with_items(vec![root.clone()])],
            FrameLayerScope::RootWithFrames
        )
        .is_ok());
        for bad in [
            LayerNativeTopLayerBox {
                ordinal: 10_000,
                ..top
            },
            LayerNativeTopLayerBox {
                host_rank: None,
                ..top
            },
            LayerNativeTopLayerBox {
                is_backdrop: true,
                ..top
            },
            LayerNativeTopLayerBox {
                owner_layout_node_id: 42,
                ..top
            },
        ] {
            let mut item = root.clone();
            item.native_top_layer = Some(bad);
            assert_eq!(
                coordinate_frame_layers(
                    7,
                    vec![frame_with_items(vec![item])],
                    FrameLayerScope::RootWithFrames
                ),
                Err(FrameLayerError::InvalidLayerReferences(1))
            );
        }
        // A backdrop points to a distinct owner; its own box is not the owner.
        root.native_top_layer = Some(LayerNativeTopLayerBox {
            owner_layout_node_id: 42,
            is_backdrop: true,
            ..top
        });
        assert!(coordinate_frame_layers(
            7,
            vec![frame_with_items(vec![root])],
            FrameLayerScope::RootWithFrames
        )
        .is_ok());
    }

    #[test]
    fn nonfinite_clip_radii_fail_without_poisoning_valid_capture() {
        let clip = super::super::LayerClip {
            rect: [0.0, 0.0, 20.0, 10.0],
            radii: [[2.0; 2]; 4],
        };
        let mut root = root_item();
        root.self_clip = Some(clip.clone());
        root.descendant_overflow_clip = Some(clip);
        assert!(coordinate_frame_layers(
            7,
            vec![frame_with_items(vec![root.clone()])],
            FrameLayerScope::RootWithFrames
        )
        .is_ok());
        for descendant in [false, true] {
            let mut item = root.clone();
            let target = if descendant {
                &mut item.descendant_overflow_clip
            } else {
                &mut item.self_clip
            };
            target.as_mut().unwrap().radii[3][1] = f32::INFINITY;
            assert_eq!(
                coordinate_frame_layers(
                    7,
                    vec![frame_with_items(vec![item])],
                    FrameLayerScope::RootWithFrames
                ),
                Err(FrameLayerError::InvalidLayerReferences(1))
            );
        }
    }

    #[test]
    fn projection_rejects_missing_chain_identity_and_overflow() {
        let result = HostFrameLayerSnapshot {
            host_epoch: 9,
            layers: coordinate_frame_layers(
                7,
                vec![captured(1, None), captured(2, Some((1, 10)))],
                FrameLayerScope::RootWithFrames,
            )
            .unwrap(),
        };
        let transform = HostFrameTransform {
            snapshot_id: 7,
            host_epoch: 9,
            child_frame_id: 2,
            child_document_id: 102,
            child_revision: 3,
            parent_frame_id: 1,
            parent_document_id: 101,
            parent_revision: 3,
            embedding_source_id: 10,
            child_document_to_parent_document: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        };
        let quad = [[1.0, 2.0]; 4];
        assert_eq!(
            result
                .project_document_quad_to_root(2, quad, std::slice::from_ref(&transform))
                .unwrap()
                .root_document_quad,
            quad
        );
        for (index, expected) in [(0, 1), (1, 2)] {
            for missing_document in [false, true] {
                let mut malformed = result.clone();
                let frame = &mut malformed.layers.frames[index];
                if missing_document {
                    frame.document_id = None;
                } else {
                    frame.revision = None;
                }
                assert_eq!(
                    malformed.project_document_quad_to_root(
                        2,
                        quad,
                        std::slice::from_ref(&transform)
                    ),
                    Err(FrameProjectionError::MissingIdentity(expected))
                );
            }
        }
        let mut missing = result.clone();
        missing.layers.frames[1].parent_frame_id = Some(99);
        assert_eq!(
            missing.project_document_quad_to_root(2, quad, std::slice::from_ref(&transform)),
            Err(FrameProjectionError::IncompleteChain(99))
        );
        let mut overflow = transform.clone();
        overflow.child_document_to_parent_document[0] = f64::MAX;
        assert_eq!(
            result.project_document_quad_to_root(2, [[2.0, 0.0]; 4], &[overflow]),
            Err(FrameProjectionError::NonFinite)
        );
        assert_eq!(
            result.project_document_quad_to_root(2, [[f64::NAN, 0.0]; 4], &[]),
            Err(FrameProjectionError::NonFinite)
        );
        assert_eq!(
            result.project_document_quad_to_root(2, quad, &vec![transform; MAX_FRAMES + 1]),
            Err(FrameProjectionError::TransformBudget)
        );
    }

    #[derive(Default)]
    struct TestHost {
        descriptors: Vec<HostFrameDescriptor>,
        calls: Vec<(u64, usize)>,
        generation: u64,
        mutate_tree: bool,
        mutate_capture: bool,
        bad_identity: bool,
        fail_capture: bool,
    }
    impl FrameLayerHost for TestHost {
        type Error = &'static str;
        fn epoch(&mut self) -> Result<u64, Self::Error> {
            Ok(self.generation)
        }
        fn frame_tree(&mut self) -> Result<Vec<HostFrameDescriptor>, Self::Error> {
            if self.mutate_tree {
                self.generation += 1;
            }
            Ok(self.descriptors.clone())
        }
        fn capture_frame(
            &mut self,
            snapshot_id: u64,
            frame: &HostFrameDescriptor,
            max_items: usize,
        ) -> Result<LayerStackSnapshot, Self::Error> {
            self.calls.push((frame.frame_id, max_items));
            if self.mutate_capture {
                self.generation += 1;
            }
            if self.fail_capture {
                return Err("capture failed");
            }
            let FrameLayerContent::Captured(mut capture) = captured(
                frame.frame_id,
                frame.parent_frame_id.zip(frame.embedding_source_id),
            )
            .content
            else {
                unreachable!()
            };
            capture.identity.snapshot_id = snapshot_id;
            if self.bad_identity {
                capture.identity.revision += 1;
            }
            Ok(capture)
        }
    }
    fn descriptor(frame: &FrameLayerRecord) -> HostFrameDescriptor {
        HostFrameDescriptor {
            frame_id: frame.frame_id,
            parent_frame_id: frame.parent_frame_id,
            embedding_source_id: frame.embedding_source_id,
            document_id: frame.document_id,
            revision: frame.revision,
            access: frame.access,
            unavailable: match &frame.content {
                FrameLayerContent::Captured(_) => None,
                FrameLayerContent::Unavailable(reason) => Some(*reason),
            },
        }
    }
    #[test]
    fn host_adapter_captures_only_selected_frames_in_tree_order() {
        let mut host = TestHost {
            generation: 9,
            descriptors: vec![
                descriptor(&captured(3, Some((2, 20)))),
                descriptor(&unavailable(4, 1, 11)),
                descriptor(&captured(1, None)),
                descriptor(&captured(2, Some((1, 10)))),
            ],
            ..Default::default()
        };
        let result = capture_host_frame_layers(
            &mut host,
            7,
            FrameLayerScope::Frame {
                frame_id: 2,
                include_descendants: true,
            },
            12,
        )
        .unwrap();
        assert_eq!(host.calls, [(2, 12), (3, 12)]);
        assert_eq!(result.host_epoch, 9);
        assert_eq!(
            result.layers.ancestors[0].unavailable_reason,
            Some(FrameUnavailable::NotCapturedForScope)
        );
        assert_eq!(
            result
                .layers
                .frames
                .iter()
                .map(|frame| frame.frame_id)
                .collect::<Vec<_>>(),
            [2, 3]
        );
        assert!(
            !result.layers.root_coordinate_mapping_available
                && !result.layers.live_revision_validation_available
        );
        host.calls.clear();
        let all =
            capture_host_frame_layers(&mut host, 7, FrameLayerScope::RootWithFrames, usize::MAX)
                .unwrap();
        assert_eq!(host.calls, [(1, 10_000), (2, 10_000), (3, 10_000)]);
        assert!(matches!(
            all.layers.frames[3].content,
            FrameLayerContent::Unavailable(FrameUnavailable::AccessDenied)
        ));
    }
    #[test]
    fn host_adapter_rejects_stale_epoch_bad_identities_and_host_errors() {
        let root = descriptor(&captured(1, None));
        let mut host = TestHost {
            descriptors: vec![root.clone()],
            mutate_tree: true,
            ..Default::default()
        };
        assert!(matches!(
            capture_host_frame_layers(&mut host, 7, FrameLayerScope::RootWithFrames, 1),
            Err(HostFrameCaptureError::StaleEpoch { .. })
        ));
        assert!(host.calls.is_empty());
        let mut host = TestHost {
            descriptors: vec![root.clone()],
            mutate_capture: true,
            ..Default::default()
        };
        assert!(matches!(
            capture_host_frame_layers(&mut host, 7, FrameLayerScope::RootWithFrames, 1),
            Err(HostFrameCaptureError::StaleEpoch { .. })
        ));
        let mut host = TestHost {
            descriptors: vec![root.clone()],
            bad_identity: true,
            ..Default::default()
        };
        assert!(matches!(
            capture_host_frame_layers(&mut host, 7, FrameLayerScope::RootWithFrames, 1),
            Err(HostFrameCaptureError::Invalid(
                FrameLayerError::IdentityMismatch(1)
            ))
        ));
        let mut host = TestHost {
            descriptors: vec![root.clone()],
            fail_capture: true,
            ..Default::default()
        };
        assert!(matches!(
            capture_host_frame_layers(&mut host, 7, FrameLayerScope::RootWithFrames, 1),
            Err(HostFrameCaptureError::Host("capture failed"))
        ));
        let mut host = TestHost {
            descriptors: vec![root.clone(), root],
            ..Default::default()
        };
        assert!(matches!(
            capture_host_frame_layers(&mut host, 7, FrameLayerScope::RootWithFrames, 1),
            Err(HostFrameCaptureError::Invalid(
                FrameLayerError::DuplicateFrame(1)
            ))
        ));
        assert!(host.calls.is_empty());
    }
    #[test]
    fn frame_viewport_polygon_tracks_chain_and_rejects_stale_geometry() {
        let mut host = TestHost {
            generation: 9,
            descriptors: vec![
                descriptor(&captured(1, None)),
                descriptor(&captured(2, Some((1, 10)))),
                descriptor(&captured(3, Some((2, 20)))),
            ],
            ..Default::default()
        };
        let mut result = capture_host_frame_layers(
            &mut host,
            7,
            FrameLayerScope::Frame {
                frame_id: 3,
                include_descendants: false,
            },
            10_000,
        )
        .unwrap();
        let (tree, snapshot, _) = crate::live::testing::layout(
            "<body style='margin:0'><div id=a style='width:10px;height:10px'></div></body>",
            "",
            (100.0, 100.0),
            Some(1.0),
        );
        let source = crate::live::testing::id(&tree, "#a").0;
        let stack = snapshot.capture_layer_stack(
            LayerCaptureIdentity {
                snapshot_id: 7,
                frame_id: 3,
                document_id: 103,
                revision: 3,
            },
            10_000,
        );
        let fragment = stack
            .items
            .iter()
            .find(|item| {
                item.source_id == Some(source)
                    && item.kind == super::super::LayerFragmentKind::BorderBox
            })
            .unwrap()
            .fragment_id;
        result.layers.frames[0].content = FrameLayerContent::Captured(stack);
        let transform = |child, parent, source, matrix| HostFrameTransform {
            snapshot_id: 7,
            host_epoch: 9,
            child_frame_id: child,
            child_document_id: child + 100,
            child_revision: 3,
            parent_frame_id: parent,
            parent_document_id: parent + 100,
            parent_revision: 3,
            embedding_source_id: source,
            child_document_to_parent_document: matrix,
        };
        let transforms = vec![
            transform(3, 2, 20, [1.0, 0.0, 0.0, 1.0, 10.0, 10.0]),
            transform(2, 1, 10, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
        ];
        let viewport = |frame_id, rect| HostFrameViewport {
            snapshot_id: 7,
            host_epoch: 9,
            frame_id,
            document_id: frame_id + 100,
            revision: 3,
            document_rect: rect,
        };
        let viewports = vec![
            viewport(3, [2.0, 2.0, 5.0, 5.0]),
            viewport(2, [0.0, 0.0, 100.0, 100.0]),
            viewport(1, [0.0, 0.0, 100.0, 100.0]),
        ];
        let intersection = result
            .intersect_native_quad_with_frame_viewports(3, fragment, &transforms, &viewports)
            .unwrap();
        assert_eq!(intersection.root_document_polygon.len(), 4);
        assert!(intersection
            .root_document_polygon
            .iter()
            .all(|p| p[0] >= 12.0 && p[0] <= 17.0 && p[1] >= 12.0 && p[1] <= 17.0));
        assert!(!intersection.host_geometry_verified && !intersection.pixel_visibility_available);
        let FrameLayerContent::Captured(ref mut stack) = result.layers.frames[0].content else {
            unreachable!()
        };
        let saved_quad = stack
            .items
            .iter()
            .find(|item| item.fragment_id == fragment)
            .unwrap()
            .document_quad;
        stack
            .items
            .iter_mut()
            .find(|item| item.fragment_id == fragment)
            .unwrap()
            .document_quad = [[1.0, 1.0]; 4];
        assert!(result
            .intersect_native_quad_with_frame_viewports(3, fragment, &transforms, &viewports)
            .unwrap()
            .root_document_polygon
            .is_empty());
        let FrameLayerContent::Captured(ref mut stack) = result.layers.frames[0].content else {
            unreachable!()
        };
        stack
            .items
            .iter_mut()
            .find(|item| item.fragment_id == fragment)
            .unwrap()
            .document_quad = saved_quad;
        stack.items_truncated = true;
        assert_eq!(
            result.intersect_native_quad_with_frame_viewports(3, fragment, &transforms, &viewports),
            Err(FrameViewportIntersectionError::FragmentUnavailable)
        );
        let FrameLayerContent::Captured(ref mut stack) = result.layers.frames[0].content else {
            unreachable!()
        };
        stack.items_truncated = false;
        let FrameLayerContent::Captured(ref mut stack) = result.layers.frames[0].content else {
            unreachable!()
        };
        stack.identity.revision += 1;
        assert_eq!(
            result.intersect_native_quad_with_frame_viewports(3, fragment, &transforms, &viewports),
            Err(FrameViewportIntersectionError::FragmentUnavailable)
        );
        let FrameLayerContent::Captured(ref mut stack) = result.layers.frames[0].content else {
            unreachable!()
        };
        stack.identity.revision -= 1;
        stack
            .items
            .iter_mut()
            .find(|item| item.fragment_id == fragment)
            .unwrap()
            .document_quad = [[0.0, 0.0], [10.0, 10.0], [0.0, 10.0], [10.0, 0.0]];
        assert_eq!(
            result.intersect_native_quad_with_frame_viewports(3, fragment, &transforms, &viewports),
            Err(FrameViewportIntersectionError::InvalidGeometry)
        );
        let FrameLayerContent::Captured(ref mut stack) = result.layers.frames[0].content else {
            unreachable!()
        };
        stack
            .items
            .iter_mut()
            .find(|item| item.fragment_id == fragment)
            .unwrap()
            .document_quad = saved_quad;
        let mut rotated = transforms.clone();
        rotated[1].child_document_to_parent_document = [0.0, 1.0, -1.0, 0.0, 100.0, 0.0];
        let rotated_result = result
            .intersect_native_quad_with_frame_viewports(3, fragment, &rotated, &viewports)
            .unwrap();
        assert_eq!(rotated_result.root_document_polygon.len(), 4);
        assert!(rotated_result
            .root_document_polygon
            .iter()
            .all(|p| p[0] >= 83.0 && p[0] <= 88.0 && p[1] >= 12.0 && p[1] <= 17.0));
        let mut reflected = transforms.clone();
        reflected[1].child_document_to_parent_document = [-1.0, 0.0, 0.0, 1.0, 50.0, 0.0];
        assert_eq!(
            result
                .intersect_native_quad_with_frame_viewports(3, fragment, &reflected, &viewports)
                .unwrap()
                .root_document_polygon
                .len(),
            4
        );
        let mut edge = viewports.clone();
        edge[2].document_rect = [17.0, 12.0, 10.0, 5.0];
        assert!(result
            .intersect_native_quad_with_frame_viewports(3, fragment, &transforms, &edge)
            .unwrap()
            .root_document_polygon
            .is_empty());
        let mut stale = viewports.clone();
        stale[0].revision += 1;
        assert_eq!(
            result.intersect_native_quad_with_frame_viewports(3, fragment, &transforms, &stale),
            Err(FrameViewportIntersectionError::InvalidViewportChain)
        );
        let mut disjoint = viewports.clone();
        disjoint[2].document_rect = [30.0, 30.0, 5.0, 5.0];
        assert!(result
            .intersect_native_quad_with_frame_viewports(3, fragment, &transforms, &disjoint)
            .unwrap()
            .root_document_polygon
            .is_empty());
        let mut zero = viewports.clone();
        zero[0].document_rect[2] = 0.0;
        assert!(result
            .intersect_native_quad_with_frame_viewports(3, fragment, &transforms, &zero)
            .unwrap()
            .root_document_polygon
            .is_empty());
        let mut singular = transforms.clone();
        singular[0].child_document_to_parent_document[0] = 0.0;
        assert_eq!(
            result.intersect_native_quad_with_frame_viewports(3, fragment, &singular, &viewports),
            Err(FrameViewportIntersectionError::InvalidGeometry)
        );
        let mut reparented = transforms.clone();
        reparented[0].parent_frame_id = 1;
        assert!(matches!(
            result.intersect_native_quad_with_frame_viewports(3, fragment, &reparented, &viewports),
            Err(FrameViewportIntersectionError::Projection(
                FrameProjectionError::TransformIdentity(3)
            ))
        ));
    }

    #[test]
    fn frame_polygon_clip_accepts_rotated_and_reversed_winding() {
        let polygon = vec![[-2.0, -2.0], [2.0, -2.0], [2.0, 2.0], [-2.0, 2.0]];
        let diamond = [[0.0, -1.0], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]];
        for clip in [diamond, [diamond[0], diamond[3], diamond[2], diamond[1]]] {
            let out = frame_polygon_clip(polygon.clone(), clip).unwrap();
            assert_eq!(out.len(), 4);
            assert!(out
                .iter()
                .all(|p| (p[0].abs() + p[1].abs() - 1.0).abs() < 1e-12));
        }
    }

    #[test]
    fn frame_projection_checks_chain_and_preserves_quad() {
        let mut host = TestHost {
            generation: 9,
            descriptors: vec![
                descriptor(&captured(3, Some((2, 20)))),
                descriptor(&captured(1, None)),
                descriptor(&captured(2, Some((1, 10)))),
            ],
            ..Default::default()
        };
        let result = capture_host_frame_layers(
            &mut host,
            7,
            FrameLayerScope::Frame {
                frame_id: 3,
                include_descendants: false,
            },
            12,
        )
        .unwrap();
        let child = HostFrameTransform {
            snapshot_id: 7,
            host_epoch: 9,
            child_frame_id: 3,
            child_document_id: 103,
            child_revision: 3,
            parent_frame_id: 2,
            parent_document_id: 102,
            parent_revision: 3,
            embedding_source_id: 20,
            child_document_to_parent_document: [2.0, 0.0, 0.0, 2.0, 10.0, 20.0],
        };
        let parent = HostFrameTransform {
            snapshot_id: 7,
            host_epoch: 9,
            child_frame_id: 2,
            child_document_id: 102,
            child_revision: 3,
            parent_frame_id: 1,
            parent_document_id: 101,
            parent_revision: 3,
            embedding_source_id: 10,
            child_document_to_parent_document: [0.0, 1.0, -1.0, 0.0, 100.0, 200.0],
        };
        let quad = [[0.0, 0.0], [1.0, 0.0], [1.0, 2.0], [0.0, 2.0]];
        let projected = result
            .project_document_quad_to_root(3, quad, &[parent.clone(), child.clone()])
            .unwrap();
        assert_eq!(
            projected.root_document_quad,
            [[80.0, 210.0], [80.0, 212.0], [76.0, 212.0], [76.0, 210.0]]
        );
        assert!(
            !projected.host_transforms_verified && !projected.clipping_and_visibility_available
        );
        assert_eq!(
            result.project_document_quad_to_root(3, quad, std::slice::from_ref(&child)),
            Err(FrameProjectionError::MissingTransform(2))
        );
        let mut stale = child.clone();
        stale.child_revision = 4;
        assert_eq!(
            result.project_document_quad_to_root(3, quad, &[stale, parent.clone()]),
            Err(FrameProjectionError::TransformIdentity(3))
        );
        assert_eq!(
            result.project_document_quad_to_root(3, quad, &[child.clone(), child.clone()]),
            Err(FrameProjectionError::DuplicateTransform(3))
        );
        let mut extra = child.clone();
        extra.child_frame_id = 999;
        assert_eq!(
            result.project_document_quad_to_root(3, quad, &[parent.clone(), child, extra]),
            Err(FrameProjectionError::UnexpectedTransform)
        );
        let mut bad = parent;
        bad.child_document_to_parent_document[0] = f64::NAN;
        assert_eq!(
            result.project_document_quad_to_root(3, quad, &[bad]),
            Err(FrameProjectionError::NonFinite)
        );
        assert_eq!(
            result.project_document_quad_to_root(1, quad, &[]),
            Err(FrameProjectionError::FrameNotCaptured(1))
        );
    }

    #[test]
    fn viewport_intersection_rejects_malformed_owned_capture_and_geometry() {
        let mut item = root_item();
        item.document_quad = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let result = HostFrameLayerSnapshot {
            host_epoch: 9,
            layers: coordinate_frame_layers(
                7,
                vec![frame_with_items(vec![item])],
                FrameLayerScope::RootWithFrames,
            )
            .unwrap(),
        };
        let viewport = HostFrameViewport {
            snapshot_id: 7,
            host_epoch: 9,
            frame_id: 1,
            document_id: 101,
            revision: 3,
            document_rect: [0.0, 0.0, 10.0, 10.0],
        };
        let intersect = |snapshot: &HostFrameLayerSnapshot| {
            snapshot.intersect_native_quad_with_frame_viewports(
                1,
                0,
                &[],
                std::slice::from_ref(&viewport),
            )
        };
        assert_eq!(
            intersect(&result).unwrap().root_document_polygon,
            [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]
        );
        let mut unavailable = result.clone();
        unavailable.layers.frames[0].content =
            FrameLayerContent::Unavailable(FrameUnavailable::Detached);
        assert_eq!(
            intersect(&unavailable),
            Err(FrameViewportIntersectionError::FragmentUnavailable)
        );
        assert_eq!(
            result.intersect_native_quad_with_frame_viewports(99, 0, &[], &[]),
            Err(FrameViewportIntersectionError::FragmentUnavailable)
        );
        for duplicate in [false, true] {
            let mut malformed = result.clone();
            if let FrameLayerContent::Captured(stack) = &mut malformed.layers.frames[0].content {
                if duplicate {
                    stack.items.push(stack.items[0].clone());
                    stack.total_items = 2;
                } else {
                    stack.identity.revision += 1;
                }
            }
            assert_eq!(
                intersect(&malformed),
                Err(FrameViewportIntersectionError::FragmentUnavailable)
            );
        }
        let ancestor = FrameAncestor {
            frame_id: 1,
            parent_frame_id: None,
            embedding_source_id: None,
            document_id: Some(101),
            revision: Some(3),
            access: FrameAccess::SameOrigin,
            unavailable_reason: None,
        };
        for count in [1, 2] {
            let mut malformed = result.clone();
            malformed.layers.ancestors = vec![ancestor.clone(); count];
            assert_eq!(
                intersect(&malformed),
                Err(FrameViewportIntersectionError::InvalidViewportChain)
            );
        }
        assert_eq!(
            result.intersect_native_quad_with_frame_viewports(
                1,
                0,
                &[],
                &[viewport.clone(), viewport.clone()]
            ),
            Err(FrameViewportIntersectionError::InvalidViewportChain)
        );
        for quad in [
            [[0.0, 0.0], [10.0, 10.0], [0.0, 10.0], [10.0, 0.0]],
            [[0.0, 0.0], [2e9, 0.0], [2e9, 10.0], [0.0, 10.0]],
        ] {
            let mut malformed = result.clone();
            if let FrameLayerContent::Captured(stack) = &mut malformed.layers.frames[0].content {
                stack.items[0].document_quad = quad;
            }
            assert_eq!(
                intersect(&malformed),
                Err(FrameViewportIntersectionError::InvalidGeometry)
            );
        }
        for rect in [
            [0.0, 0.0, -1.0, 10.0],
            [f64::INFINITY, 0.0, 10.0, 10.0],
            [2e9, 0.0, 10.0, 10.0],
        ] {
            let mut bad = viewport.clone();
            bad.document_rect = rect;
            assert_eq!(
                result.intersect_native_quad_with_frame_viewports(1, 0, &[], &[bad]),
                Err(FrameViewportIntersectionError::InvalidGeometry)
            );
        }
        let mut oversized = result.clone();
        oversized.layers.frames = vec![result.layers.frames[0].clone(); MAX_FRAMES + 1];
        assert_eq!(
            intersect(&oversized),
            Err(FrameViewportIntersectionError::WorkBudget)
        );
        assert_eq!(
            result.intersect_native_quad_with_frame_viewports(
                1,
                0,
                &[],
                &vec![viewport; MAX_FRAME_DEPTH + 2]
            ),
            Err(FrameViewportIntersectionError::WorkBudget)
        );
    }

    #[test]
    fn frame_tree_requires_one_root_and_paired_unavailable_identity() {
        assert_eq!(
            coordinate_frame_layers(
                7,
                vec![captured(1, None), captured(2, None)],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::InvalidRoot)
        );
        assert_eq!(
            coordinate_frame_layers(
                7,
                vec![captured(2, Some((3, 10))), captured(3, Some((2, 20)))],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::InvalidRoot)
        );
        let mut child = unavailable(2, 1, 10);
        child.document_id = Some(102);
        assert_eq!(
            coordinate_frame_layers(
                7,
                vec![captured(1, None), child],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::IdentityMismatch(2))
        );
    }

    #[test]
    fn aggregate_item_budget_applies_across_individually_valid_frames() {
        let mut records = Vec::new();
        for id in 1..=10 {
            let mut frame = captured(id, (id != 1).then_some((1, id + 10)));
            let root = root_item();
            let items = (0..10_000)
                .map(|fragment| {
                    let mut item = root.clone();
                    item.fragment_id = fragment;
                    if fragment != 0 {
                        item.layout_parent = Some(0);
                        item.paint_parent = Some(0);
                        item.creates_context = false;
                        item.context_reasons.clear();
                    }
                    item
                })
                .collect::<Vec<_>>();
            if let FrameLayerContent::Captured(stack) = &mut frame.content {
                stack.total_items = items.len();
                stack.items = items;
            }
            records.push(frame);
        }
        assert_eq!(
            coordinate_frame_layers(7, records.clone(), FrameLayerScope::RootWithFrames)
                .unwrap()
                .frames
                .len(),
            10
        );
        let mut extra = captured(11, Some((1, 99)));
        if let FrameLayerContent::Captured(stack) = &mut extra.content {
            stack.total_items = 1;
            stack.items.push(root_item());
        }
        records.push(extra);
        assert_eq!(
            coordinate_frame_layers(7, records, FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::ItemBudget)
        );
    }

    #[test]
    fn frame_join_checks_present_contexts_paint_order_and_layout_cycles() {
        let root = root_item();
        let mut child = root.clone();
        child.fragment_id = 1;
        child.creates_context = false;
        child.context_reasons.clear();
        child.layout_parent = Some(0);
        child.paint_parent = Some(0);
        let mut sibling = child.clone();
        sibling.fragment_id = 2;
        let valid = vec![root, child, sibling];
        assert!(coordinate_frame_layers(
            7,
            vec![frame_with_items(valid.clone())],
            FrameLayerScope::RootWithFrames
        )
        .is_ok());
        let mut bad_context = valid.clone();
        bad_context[2].context_id = 1;
        let mut bad_paint_order = valid.clone();
        bad_paint_order[1].paint_parent = Some(2);
        let mut cycle = valid.clone();
        cycle[1].layout_parent = Some(2);
        cycle[2].layout_parent = Some(1);
        for items in [bad_context, bad_paint_order, cycle] {
            assert_eq!(
                coordinate_frame_layers(
                    7,
                    vec![frame_with_items(items)],
                    FrameLayerScope::RootWithFrames
                ),
                Err(FrameLayerError::InvalidLayerReferences(1))
            );
        }
        // Missing parents are explicit omissions in a truncated capture.
        let mut truncated = frame_with_items(valid);
        if let FrameLayerContent::Captured(stack) = &mut truncated.content {
            stack.total_items = 4;
            stack.items_truncated = true;
            stack.items[1].layout_parent = Some(3);
        }
        assert!(
            coordinate_frame_layers(7, vec![truncated], FrameLayerScope::RootWithFrames).is_ok()
        );
    }

    #[test]
    fn host_adapter_rejects_empty_tree_and_capture_above_requested_limit() {
        struct OversizedHost;
        impl FrameLayerHost for OversizedHost {
            type Error = ();
            fn epoch(&mut self) -> Result<u64, ()> {
                Ok(1)
            }
            fn frame_tree(&mut self) -> Result<Vec<HostFrameDescriptor>, ()> {
                Ok(vec![descriptor(&captured(1, None))])
            }
            fn capture_frame(
                &mut self,
                _: u64,
                _: &HostFrameDescriptor,
                max_items: usize,
            ) -> Result<LayerStackSnapshot, ()> {
                assert_eq!(max_items, 0);
                let FrameLayerContent::Captured(stack) =
                    frame_with_items(vec![root_item()]).content
                else {
                    unreachable!()
                };
                Ok(stack)
            }
        }
        let mut empty = TestHost::default();
        assert!(matches!(
            capture_host_frame_layers(&mut empty, 7, FrameLayerScope::RootWithFrames, 0),
            Err(HostFrameCaptureError::Invalid(FrameLayerError::FrameBudget))
        ));
        assert!(empty.calls.is_empty());
        assert!(matches!(
            capture_host_frame_layers(&mut OversizedHost, 7, FrameLayerScope::RootWithFrames, 0),
            Err(HostFrameCaptureError::Invalid(FrameLayerError::ItemBudget))
        ));
    }

    #[test]
    fn projection_rejects_cyclic_owned_metadata_at_depth_limit() {
        let mut result = HostFrameLayerSnapshot {
            host_epoch: 9,
            layers: coordinate_frame_layers(
                7,
                vec![captured(1, None), captured(2, Some((1, 20)))],
                FrameLayerScope::RootWithFrames,
            )
            .unwrap(),
        };
        result.layers.root_frame_id = 99;
        result.layers.frames[0].parent_frame_id = Some(2);
        result.layers.frames[0].embedding_source_id = Some(10);
        let transforms = [
            HostFrameTransform {
                snapshot_id: 7,
                host_epoch: 9,
                child_frame_id: 1,
                child_document_id: 101,
                child_revision: 3,
                parent_frame_id: 2,
                parent_document_id: 102,
                parent_revision: 3,
                embedding_source_id: 10,
                child_document_to_parent_document: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            },
            HostFrameTransform {
                snapshot_id: 7,
                host_epoch: 9,
                child_frame_id: 2,
                child_document_id: 102,
                child_revision: 3,
                parent_frame_id: 1,
                parent_document_id: 101,
                parent_revision: 3,
                embedding_source_id: 20,
                child_document_to_parent_document: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            },
        ];
        assert_eq!(
            result.project_document_quad_to_root(1, [[0.0; 2]; 4], &transforms),
            Err(FrameProjectionError::IncompleteChain(1))
        );
    }

    #[test]
    fn viewport_chain_rejects_unused_attestation_and_ill_conditioned_geometry() {
        let mut root = root_item();
        root.document_quad = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let mut child = captured(2, Some((1, 10)));
        if let FrameLayerContent::Captured(stack) = &mut child.content {
            stack.total_items = 1;
            stack.items.push(root);
        }
        let result = HostFrameLayerSnapshot {
            host_epoch: 9,
            layers: coordinate_frame_layers(
                7,
                vec![captured(1, None), child],
                FrameLayerScope::RootWithFrames,
            )
            .unwrap(),
        };
        let transform = HostFrameTransform {
            snapshot_id: 7,
            host_epoch: 9,
            child_frame_id: 2,
            child_document_id: 102,
            child_revision: 3,
            parent_frame_id: 1,
            parent_document_id: 101,
            parent_revision: 3,
            embedding_source_id: 10,
            child_document_to_parent_document: [2.0, 0.0, 0.0, 2.0, 0.0, 0.0],
        };
        let viewport = HostFrameViewport {
            snapshot_id: 7,
            host_epoch: 9,
            frame_id: 1,
            document_id: 101,
            revision: 3,
            document_rect: [0.0, 0.0, 10.0, 10.0],
        };
        let mut child_viewport = viewport.clone();
        child_viewport.frame_id = 2;
        child_viewport.document_id = 102;
        let views = [viewport.clone(), child_viewport.clone()];
        assert!(result
            .intersect_native_quad_with_frame_viewports(
                2,
                0,
                std::slice::from_ref(&transform),
                &views
            )
            .is_ok());
        let mut extra = viewport.clone();
        extra.frame_id = 99;
        assert_eq!(
            result.intersect_native_quad_with_frame_viewports(
                2,
                0,
                std::slice::from_ref(&transform),
                &[viewport.clone(), child_viewport.clone(), extra]
            ),
            Err(FrameViewportIntersectionError::InvalidViewportChain)
        );
        child_viewport.document_rect[0] = 1e9;
        assert_eq!(
            result.intersect_native_quad_with_frame_viewports(
                2,
                0,
                std::slice::from_ref(&transform),
                &[viewport.clone(), child_viewport]
            ),
            Err(FrameViewportIntersectionError::InvalidGeometry)
        );
        let mut degenerate = viewport.clone();
        degenerate.frame_id = 2;
        degenerate.document_id = 102;
        degenerate.document_rect = [1e8, 0.0, 1e-12, 1.0];
        assert_eq!(
            result.intersect_native_quad_with_frame_viewports(
                2,
                0,
                std::slice::from_ref(&transform),
                &[viewport.clone(), degenerate]
            ),
            Err(FrameViewportIntersectionError::InvalidGeometry)
        );
        let mut overflow_result = result.clone();
        if let FrameLayerContent::Captured(stack) = &mut overflow_result.layers.frames[1].content {
            stack.items[0].document_quad = [[0.0, 0.0], [1e20, 0.0], [1e20, 1e20], [0.0, 1e20]];
        }
        let mut overflow = transform;
        overflow.child_document_to_parent_document = [1e150, 0.0, 0.0, 1e150, 0.0, 0.0];
        // Projection stays finite, but its cross product overflows.
        assert_eq!(
            overflow_result.intersect_native_quad_with_frame_viewports(2, 0, &[overflow], &views),
            Err(FrameViewportIntersectionError::InvalidGeometry)
        );
    }

    #[test]
    fn polygon_clip_bounds_many_distinct_viewport_edges() {
        let square = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        let mut polygon = square.to_vec();
        for step in 1..=64 {
            let angle = f64::from(step) * std::f64::consts::FRAC_PI_2 / 66.0;
            let (sin, cos) = angle.sin_cos();
            let clip = square.map(|[x, y]| [cos * x - sin * y, sin * x + cos * y]);
            polygon = frame_polygon_clip(polygon, clip).unwrap();
        }
        assert_eq!(polygon.len(), 260);
        let (sin, cos) = (65.0 * std::f64::consts::FRAC_PI_2 / 66.0).sin_cos();
        let clip = square.map(|[x, y]| [cos * x - sin * y, sin * x + cos * y]);
        assert_eq!(
            frame_polygon_clip(polygon, clip),
            Err(FrameViewportIntersectionError::WorkBudget)
        );
    }
    #[test]
    fn gap_frame_join_rejects_missing_replayed_clip_in_complete_capture() {
        let mut item = root_item();
        item.replayed_clip_fragments.push(99);
        assert_eq!(
            coordinate_frame_layers(
                7,
                vec![frame_with_items(vec![item.clone()])],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::InvalidLayerReferences(1))
        );
        item.replayed_clip_fragments.clear();
        assert!(coordinate_frame_layers(
            7,
            vec![frame_with_items(vec![item])],
            FrameLayerScope::RootWithFrames
        )
        .is_ok());
    }

    #[test]
    fn gap_polygon_clip_rejects_nonfinite_sides_and_crossing_overflow() {
        let square = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        assert_eq!(
            frame_polygon_clip(vec![[0.0, f64::INFINITY], [0.0, 0.0]], square),
            Err(FrameViewportIntersectionError::InvalidGeometry)
        );
        // Finite side products can still yield an overflowing edge delta.
        let narrow = [[0.0, 0.0], [1e-308, 0.0], [1e-308, 1e308], [0.0, 1e308]];
        assert_eq!(
            frame_polygon_clip(vec![[-1e308, -1e308], [1e308, 1e308]], narrow),
            Err(FrameViewportIntersectionError::InvalidGeometry)
        );
        assert_eq!(frame_polygon_clip(square.to_vec(), square).unwrap(), square);
    }
    #[test]
    fn frame_validation_preserves_error_priority() {
        let mut malformed = frame_with_items(vec![root_item()]);
        if let FrameLayerContent::Captured(stack) = &mut malformed.content {
            stack.identity.snapshot_id = 99;
            stack.items[0].own_opacity = f32::NAN;
        }
        assert_eq!(
            coordinate_frame_layers(7, vec![malformed], FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::IdentityMismatch(1))
        );
        let first = captured(1, None);
        let mut duplicate = first.clone();
        duplicate.document_id = Some(999);
        duplicate.parent_frame_id = Some(1);
        assert_eq!(
            coordinate_frame_layers(7, vec![first, duplicate], FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::DuplicateFrame(1))
        );
    }

    #[test]
    fn viewport_clipping_preserves_winding_and_inclusive_edges() {
        let square = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let clockwise = [square[0], square[3], square[2], square[1]];
        assert_eq!(
            frame_polygon_clip(square.to_vec(), clockwise).unwrap(),
            square
        );
        let touching = [[10.0, 0.0], [20.0, 0.0], [20.0, 10.0], [10.0, 10.0]];
        let clipped = frame_polygon_clip(square.to_vec(), touching).unwrap();
        assert!(!clipped.is_empty());
        assert!(finish_viewport_polygon(clipped, false).unwrap().is_empty());
    }
    fn reject_item_edit(edit: fn(&mut LayerItem)) {
        let mut item = root_item();
        edit(&mut item);
        assert_eq!(
            coordinate_frame_layers(
                7,
                vec![frame_with_items(vec![item])],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::InvalidLayerReferences(1))
        );
    }

    #[test]
    fn malformed_fragment_numbers_and_geometry_fail_closed() {
        let edits: [fn(&mut LayerItem); 10] = [
            |i| i.fragment_id = 1,
            |i| i.own_opacity = f32::NAN,
            |i| i.effective_group_opacity = f32::INFINITY,
            |i| i.world_transform[0] = f32::NAN,
            |i| i.document_bounds[0] = f32::NAN,
            |i| i.border_or_fragment_rect[0] = f32::INFINITY,
            |i| i.content_rect = Some([f32::NAN; 4]),
            |i| i.layout_parent = Some(0),
            |i| i.layout_parent = Some(1),
            |i| i.paint_parent = Some(1),
        ];
        for edit in edits {
            reject_item_edit(edit);
        }
    }

    #[test]
    fn malformed_context_and_native_style_claims_fail_closed() {
        use crate::layout_snapshot::{LayerNativeZIndexApplicability, LayerNativeZIndexStyle};
        let edits: [fn(&mut LayerItem); 5] = [
            |i| i.context_reasons.clear(),
            |i| i.own_opacity = 0.5,
            |i| i.native_z_index_style = LayerNativeZIndexStyle::Value("0".into()),
            |i| i.native_z_index_applicability = LayerNativeZIndexApplicability::Applies,
            |i| i.native_z_index_style = LayerNativeZIndexStyle::Value("1".repeat(129)),
        ];
        for edit in edits {
            reject_item_edit(edit);
        }
    }

    #[test]
    fn duplicate_fragments_and_incomplete_roots_fail_closed() {
        let mut a = root_item();
        let mut b = a.clone();
        assert_eq!(
            coordinate_frame_layers(
                7,
                vec![frame_with_items(vec![a.clone(), b.clone()])],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::InvalidLayerReferences(1))
        );
        b.fragment_id = 1;
        b.context_id = 1;
        b.layout_parent = Some(0);
        assert_eq!(
            coordinate_frame_layers(
                7,
                vec![frame_with_items(vec![a.clone(), b.clone()])],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::InvalidLayerReferences(1))
        );
        a.layout_parent = Some(1);
        b.layout_parent = Some(0);
        b.paint_parent = Some(0);
        b.creates_context = false;
        b.context_id = 0;
        b.context_reasons.clear();
        assert_eq!(
            coordinate_frame_layers(
                7,
                vec![frame_with_items(vec![a, b])],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::InvalidLayerReferences(1))
        );
    }

    fn reject_layer_edit(edit: fn(&mut LayerStackSnapshot)) {
        let mut frame = frame_with_items(vec![root_item()]);
        let FrameLayerContent::Captured(stack) = &mut frame.content else {
            panic!("capture")
        };
        edit(stack);
        assert_eq!(
            coordinate_frame_layers(7, vec![frame], FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::IdentityMismatch(1))
        );
    }

    #[test]
    fn layer_capture_identity_and_work_claims_are_checked_separately() {
        for edit in [
            |l: &mut LayerStackSnapshot| l.schema_version = 2,
            |l: &mut LayerStackSnapshot| l.identity.frame_id = 2,
            |l: &mut LayerStackSnapshot| l.identity.document_id = 999,
            |l: &mut LayerStackSnapshot| l.total_items = 0,
            |l: &mut LayerStackSnapshot| l.work_budget_exceeded = true,
        ] {
            reject_layer_edit(edit);
        }
        let mut empty = captured(1, None);
        let FrameLayerContent::Captured(stack) = &mut empty.content else {
            panic!("capture")
        };
        stack.work_budget_exceeded = true;
        assert!(coordinate_frame_layers(7, vec![empty], FrameLayerScope::RootWithFrames).is_ok());
    }

    #[test]
    fn per_item_and_capture_capacity_guards_are_independent() {
        let edits: [fn(&mut LayerItem); 2] = [
            |i| i.source_ancestors = vec![0; 65],
            |i| i.replayed_clip_fragments = vec![0; 65],
        ];
        for edit in edits {
            let mut item = root_item();
            edit(&mut item);
            assert_eq!(
                coordinate_frame_layers(
                    7,
                    vec![frame_with_items(vec![item])],
                    FrameLayerScope::RootWithFrames
                ),
                Err(FrameLayerError::ItemBudget)
            );
        }
        assert_eq!(
            coordinate_frame_layers(
                7,
                vec![captured(1, None); MAX_FRAMES + 1],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::FrameBudget)
        );
        let frame = frame_with_items(vec![root_item(); 10_001]);
        assert_eq!(
            coordinate_frame_layers(7, vec![frame], FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::ItemBudget)
        );
        let mut host = TestHost {
            descriptors: vec![descriptor(&captured(1, None)); MAX_FRAMES + 1],
            ..TestHost::default()
        };
        assert!(matches!(
            capture_host_frame_layers(&mut host, 7, FrameLayerScope::RootWithFrames, 0),
            Err(HostFrameCaptureError::Invalid(FrameLayerError::FrameBudget))
        ));
    }

    #[test]
    fn tree_depth_and_unrooted_cycles_fail_closed() {
        let mut records = vec![captured(1, None)];
        for id in 2..=67 {
            records.push(captured(id, Some((id - 1, id + 100))));
        }
        assert_eq!(
            coordinate_frame_layers(7, records, FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::InvalidTree)
        );
        assert_eq!(
            coordinate_frame_layers(
                7,
                vec![
                    captured(1, None),
                    captured(2, Some((3, 20))),
                    captured(3, Some((2, 30)))
                ],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::InvalidTree)
        );
    }

    #[test]
    fn clipper_rejects_degenerate_and_nonfinite_clip_edges() {
        let square = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        for clip in [
            [[0.0; 2]; 4],
            [
                [0.0, 0.0],
                [f64::MAX, 0.0],
                [f64::MAX, f64::MAX],
                [0.0, f64::MAX],
            ],
        ] {
            assert_eq!(
                frame_polygon_clip(square.to_vec(), clip),
                Err(FrameViewportIntersectionError::InvalidGeometry)
            );
        }
        assert_eq!(
            frame_polygon_clip(vec![[0.0, 0.0], [0.0, f64::INFINITY]], square),
            Err(FrameViewportIntersectionError::InvalidGeometry)
        );
    }

    #[test]
    fn native_top_layer_records_need_provenance_but_not_optional_host_ranks() {
        use crate::layout_snapshot::{
            LayerNativeTopLayerBox, LayerNativeVisibility, LayerNativeZIndexApplicability,
            LayerNativeZIndexStyle,
        };
        let mut item = root_item();
        let top = LayerNativeTopLayerBox {
            ordinal: 0,
            owner_layout_node_id: item.layout_node_id,
            is_backdrop: false,
            host_rank: None,
            host_ranks_applied: false,
            backdrop_kind: None,
        };
        item.native_top_layer = Some(top);
        assert_eq!(
            coordinate_frame_layers(
                7,
                vec![frame_with_items(vec![item.clone()])],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::InvalidLayerReferences(1))
        );
        item.native_style_context_reasons_available = true;
        item.native_visibility = LayerNativeVisibility::Visible;
        item.native_z_index_style = LayerNativeZIndexStyle::Value("0".into());
        item.native_z_index_applicability = LayerNativeZIndexApplicability::DoesNotApply;
        assert!(coordinate_frame_layers(
            7,
            vec![frame_with_items(vec![item])],
            FrameLayerScope::RootWithFrames
        )
        .is_ok());
    }

    #[test]
    fn paint_parent_context_must_match_only_for_non_context_children() {
        let root = root_item();
        let mut parent = root.clone();
        parent.fragment_id = 1;
        parent.context_id = 1;
        parent.layout_parent = Some(0);
        parent.paint_parent = Some(0);
        parent.own_opacity = 0.5;
        parent.context_reasons = vec![LayerContextReason::Opacity];
        let mut child = root.clone();
        child.fragment_id = 2;
        child.layout_parent = Some(0);
        child.paint_parent = Some(1);
        child.creates_context = false;
        child.context_reasons.clear();
        assert_eq!(
            coordinate_frame_layers(
                7,
                vec![frame_with_items(vec![
                    root.clone(),
                    parent.clone(),
                    child.clone()
                ])],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::InvalidLayerReferences(1))
        );
        child.creates_context = true;
        child.context_id = 2;
        child.own_opacity = 0.5;
        child.context_reasons = vec![LayerContextReason::Opacity];
        assert!(coordinate_frame_layers(
            7,
            vec![frame_with_items(vec![root, parent, child])],
            FrameLayerScope::RootWithFrames
        )
        .is_ok());
    }

    fn root_viewport_snapshot() -> HostFrameLayerSnapshot {
        HostFrameLayerSnapshot {
            host_epoch: 9,
            layers: coordinate_frame_layers(
                7,
                vec![frame_with_items(vec![root_item()])],
                FrameLayerScope::RootWithFrames,
            )
            .unwrap(),
        }
    }

    #[test]
    fn mutable_owned_viewport_capture_revalidates_each_identity_field() {
        let edits: [fn(&mut LayerStackSnapshot); 7] = [
            |s| s.work_budget_exceeded = true,
            |s| s.items = vec![root_item(); 10_001],
            |s| s.total_items = 2,
            |s| s.identity.snapshot_id = 99,
            |s| s.identity.frame_id = 99,
            |s| s.identity.document_id = 99,
            |s| s.identity.revision = 99,
        ];
        for edit in edits {
            let mut snapshot = root_viewport_snapshot();
            let FrameLayerContent::Captured(stack) = &mut snapshot.layers.frames[0].content else {
                panic!("capture")
            };
            edit(stack);
            assert_eq!(
                snapshot.intersect_native_quad_with_frame_viewports(1, 0, &[], &[]),
                Err(FrameViewportIntersectionError::FragmentUnavailable)
            );
        }
    }

    fn test_frame_transform() -> HostFrameTransform {
        HostFrameTransform {
            snapshot_id: 7,
            host_epoch: 9,
            child_frame_id: 2,
            child_document_id: 102,
            child_revision: 3,
            parent_frame_id: 1,
            parent_document_id: 101,
            parent_revision: 3,
            embedding_source_id: 10,
            child_document_to_parent_document: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        }
    }

    #[test]
    fn viewport_host_geometry_rejects_singular_overflow_and_out_of_budget_input() {
        let snapshot = root_viewport_snapshot();
        assert_eq!(
            snapshot.intersect_native_quad_with_frame_viewports(
                1,
                0,
                &vec![test_frame_transform(); MAX_FRAME_DEPTH + 1],
                &[]
            ),
            Err(FrameViewportIntersectionError::WorkBudget)
        );
        for matrix in [[0.0; 6], [1e200, 0.0, 0.0, 1e200, 0.0, 0.0]] {
            let mut t = test_frame_transform();
            t.child_document_to_parent_document = matrix;
            assert_eq!(
                validate_viewport_transforms(&[t]),
                Err(FrameViewportIntersectionError::InvalidGeometry)
            );
        }
        assert_eq!(
            validate_viewport_rect([0.0, 0.0, 1.0, -1.0]),
            Err(FrameViewportIntersectionError::InvalidGeometry)
        );
        assert_eq!(
            validate_projected_polygon(&[
                [2e9, 0.0],
                [2e9 + 1.0, 0.0],
                [2e9 + 1.0, 1.0],
                [2e9, 1.0]
            ]),
            Err(FrameViewportIntersectionError::InvalidGeometry)
        );
    }

    #[test]
    fn zero_height_viewport_has_no_visible_region() {
        let snapshot = root_viewport_snapshot();
        let viewport = HostFrameViewport {
            snapshot_id: 7,
            host_epoch: 9,
            frame_id: 1,
            document_id: 101,
            revision: 3,
            document_rect: [0.0, 0.0, 1.0, 0.0],
        };
        assert!(snapshot
            .intersect_native_quad_with_frame_viewports(1, 0, &[], &[viewport])
            .unwrap()
            .root_document_polygon
            .is_empty());
    }
    #[test]
    fn complete_layer_requires_a_paint_root_even_with_one_layout_root() {
        let mut a = root_item();
        a.own_opacity = 0.5;
        a.context_reasons = vec![LayerContextReason::Opacity];
        a.paint_parent = Some(1);
        let mut b = a.clone();
        b.fragment_id = 1;
        b.context_id = 1;
        b.layout_parent = Some(0);
        b.paint_parent = Some(0);
        assert_eq!(
            coordinate_frame_layers(
                7,
                vec![frame_with_items(vec![a, b])],
                FrameLayerScope::RootWithFrames
            ),
            Err(FrameLayerError::InvalidLayerReferences(1))
        );
    }
    #[test]
    fn empty_frame_capture_is_not_a_valid_root_tree() {
        assert_eq!(
            coordinate_frame_layers(7, Vec::new(), FrameLayerScope::RootWithFrames),
            Err(FrameLayerError::FrameBudget)
        );
    }

    #[test]
    fn defensive_complete_reference_guard_rejects_each_missing_target() {
        let frame = frame_with_items(vec![root_item()]);
        let FrameLayerContent::Captured(mut layer) = frame.content.clone() else {
            panic!("capture")
        };
        let root = root_item();
        let fragments = BTreeMap::from([(0, (0, &root))]);
        let edits: [fn(&mut LayerItem); 4] = [
            |i| i.context_id = 1,
            |i| i.layout_parent = Some(1),
            |i| i.paint_parent = Some(1),
            |i| i.replayed_clip_fragments.push(1),
        ];
        for edit in edits {
            let mut item = root.clone();
            edit(&mut item);
            assert_eq!(
                validate_complete_layer_links(&frame, &layer, &fragments, &item),
                Err(FrameLayerError::InvalidLayerReferences(1))
            );
        }
        // Truncated captures intentionally permit targets omitted from the map.
        layer.items_truncated = true;
        let mut item = root.clone();
        item.context_id = 1;
        item.layout_parent = Some(2);
        item.paint_parent = Some(3);
        item.replayed_clip_fragments.push(4);
        assert_eq!(
            validate_complete_layer_links(&frame, &layer, &fragments, &item),
            Ok(())
        );
    }
}
