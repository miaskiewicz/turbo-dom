//! The live-DOM style input ("surf mode"): style and lay out a live turbo-dom
//! [`Tree`] as an embedder composes it, without copying it into another tree.
//!
//! This is the input turbo-surf's CSSOM-View layout uses (getBoundingClientRect,
//! offset/client/scroll metrics, hit testing over the page's own document). The
//! embedder owns everything that needs its runtime — slot distribution, stylesheet
//! snapshots, selector matching with `:host`/`::slotted` scopes, CSSOM inline-style
//! overrides, inline-declaration parsing — and hands layout the results as data;
//! layout reads the [`Tree`] itself:
//!
//! - **composed children** come from the embedder's provider (`Fn(Handle) -> &[Handle]`),
//!   so slotted light children appear under their slot and shadow roots under their host;
//! - only elements and text are layout sources; comments, doctypes, processing
//!   instructions and document fragments are skipped (but still count against the node
//!   budget). Elements must be in the HTML or SVG namespace (SVG elements keep their local
//!   name in [`Tag::Html`]); the outermost `<svg>` of every composed SVG subtree is an SVG
//!   viewport;
//! - attributes are read by their **qualified** names, in attribute order;
//! - every source has a [`SourceId`] from the document number and its handle
//!   ([`source_id`]) and an index path over the kept composed children
//!   ([`SourceIdentity`]); text sources keep their original UTF-16 code units;
//! - styles come only from **pre-matched** declarations ([`PreMatched`], per rule, with the
//!   rule's shadow-scope depth), the presentational attribute hints and the inline style
//!   (optionally replaced by a CSSOM override when the element has a `style` attribute),
//!   resolved with [`resolve_matched_style`]; no marker classification.
//!
//! The work is split in two passes so a caller can capture a document's provenance
//! while it holds the DOM and lay it out later (on a cache miss): [`capture`] walks the
//! composed tree under the source budgets ([`MAX_NODES`], [`MAX_DEPTH`],
//! [`MAX_TEXT_BYTES`], [`MAX_ATTRIBUTE_BYTES`]) and records the identities, SVG viewports
//! and original text; [`snapshot`] styles the same composed tree (declaration budget
//! [`MAX_DECLARATIONS`]), runs the caller's post-cascade hook over the styled forest and
//! lays it out into a [`LayoutSnapshot`]. The tree must not change between the two.
//!
//! [`resolve_matched_style`]: crate::style::resolve_matched_style

mod capture;

#[path = "live/flex_witness.rs"]
pub(crate) mod flex_witness;
mod style;
pub mod svg_animated_length;
pub mod svg_baseline;
mod svg_cssom;
mod svg_ctm;
pub mod svg_foreignobject;
pub mod svg_filter_pass;
pub mod svg_matrix_ops;
pub mod svg_path_length;
pub mod svg_pattern_transform;
pub mod svg_smil;
pub mod svg_gradient;
mod svg_text;
pub mod svg_text_anchor;
mod svg_textpath;

use std::collections::HashMap;

use turbo_dom::{Handle, Tree};

use crate::layout_snapshot::{
    LayoutSnapshot, NativeTextOptions, SnapshotInputs, SourceId, SourceIdentity, SourceTextUnits,
    SvgSnapshotError,
};
use crate::style::{CascadeOrigin, Declaration};
use crate::{Diagnostics, StyledNode};

pub use capture::capture;

/// Layout sources (elements, text, and the skipped comments/doctypes/PIs) per capture.
pub const MAX_NODES: usize = 50_000;
/// The deepest composed path an element may have (the document's children are at 1).
pub const MAX_DEPTH: usize = 256;
/// Total text, in bytes of the lossy UTF-8 conversion of every text source.
pub const MAX_TEXT_BYTES: usize = 2_000_000;
/// Total attribute bytes (qualified name + value, the DOM's own `style` value).
pub const MAX_ATTRIBUTE_BYTES: usize = 2_000_000;
/// Pre-matched declarations, counted once per (rule, target, declaration).
pub const MAX_DECLARATIONS: usize = 500_000;

/// Why a live capture or layout failed. The messages are part of the contract: an
/// embedder surfaces them to page script as-is.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LiveError {
    #[error("native layout source exceeds node budget")]
    NodeBudget,
    #[error("native layout source exceeds depth budget")]
    DepthBudget,
    #[error("native layout source exceeds text budget")]
    TextBudget,
    #[error("native layout source exceeds attribute budget")]
    AttributeBudget,
    #[error("native layout attribute size overflow")]
    AttributeOverflow,
    #[error("native live layout does not yet support this element namespace")]
    Namespace,
    #[error("native scoped declaration budget exceeded")]
    DeclarationBudget,
    #[error("native stylesheet scope provenance missing")]
    MissingScope,
    /// An error from one of the embedder's callbacks, verbatim.
    #[error("{0}")]
    Embedder(String),
    #[error(transparent)]
    Snapshot(#[from] SvgSnapshotError),
}

/// The live source identity of `handle` in document number `document`: unique across
/// the documents of one embedder, stable while the node moves.
#[must_use]
pub fn source_id(document: u32, handle: Handle) -> SourceId {
    SourceId((u64::from(document) << 32) | u64::from(handle.raw()))
}

/// The document number of a [`source_id`].
#[must_use]
pub fn source_document(id: SourceId) -> u32 {
    (id.0 >> 32) as u32
}

/// The handle of a [`source_id`] (meaningful in its own document only).
#[must_use]
pub fn source_handle(id: SourceId) -> Handle {
    Handle::from_raw(id.0 as u32)
}

/// A live document as the embedder composes it.
#[derive(Clone, Copy)]
pub struct LiveTree<'a> {
    pub tree: &'a Tree,
    /// The embedder's document number ([`source_id`]).
    pub document: u32,
    /// The composed children of a node, in order (empty for a leaf). The walk starts
    /// at the document node.
    pub children: &'a dyn Fn(Handle) -> &'a [Handle],
}

/// What [`capture`] records about a live document.
#[derive(Debug, Clone, Default)]
pub struct LiveCapture {
    pub document: u32,
    /// The tree's version at capture time (an embedder's layout cache key).
    pub tree_version: u64,
    /// Every kept source with its composed index path (children before parents).
    pub identities: Vec<SourceIdentity>,
    /// The outermost `<svg>` element of each composed SVG subtree, in document order.
    pub svg_viewports: Vec<SourceId>,
    /// The outermost element of each composed `MathML` subtree, in document order. The
    /// style pass gives it placeholder box metrics (`display: inline-block`, `width: 0`,
    /// `height: 0`) and its descendants `display: none`, until the native `MathML` layout
    /// is implemented ([miaskiewicz/turbo-dom#376](https://github.com/miaskiewicz/turbo-dom/issues/376)).
    pub math_roots: Vec<SourceId>,
    /// Each text source's original UTF-16 code units.
    pub original_text: HashMap<SourceId, Vec<u16>>,
    /// The document is in quirks mode (BackCompat): viewport metrics address its body.
    pub quirks: bool,
    /// `document.body`, when it is an HTML `<body>` (not a `<frameset>`).
    pub body: Option<SourceId>,
}

impl LiveCapture {
    /// A capture with no sources (a disconnected or inert document).
    #[must_use]
    pub fn empty(document: u32, tree_version: u64) -> Self {
        LiveCapture {
            document,
            tree_version,
            ..LiveCapture::default()
        }
    }
}

/// One element a pre-matched rule applies to, with the rule's highest matching
/// selector specificity for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchedTarget {
    pub source: SourceId,
    pub specificity: (u32, u32, u32),
}

/// A rule the embedder matched against its own tree scopes: its declarations, the
/// elements it applies to and the shadow-scope depth of the tree it came from (0 for the
/// document).
#[derive(Debug, Clone, PartialEq)]
pub struct PreMatched {
    pub depth: u32,
    pub declarations: Vec<Declaration>,
    pub targets: Vec<MatchedTarget>,
}

/// The rules of one cascade origin in source order. `None` is a rule the embedder has
/// no scope provenance for ([`LiveError::MissingScope`]).
pub struct OriginRules<'a> {
    pub origin: CascadeOrigin,
    pub rules: Vec<Option<&'a PreMatched>>,
}

/// Everything [`snapshot`] styles a captured live tree with.
pub struct LiveStyle<'a> {
    pub tree: LiveTree<'a>,
    /// User-agent rules first, then author rules; a rule's order is its index within
    /// its origin.
    pub origins: &'a [OriginRules<'a>],
    /// The shadow-scope depth of the tree an element belongs to (presentational hints
    /// and the inline style take it).
    pub scope_depth: &'a dyn Fn(Handle) -> Result<u32, String>,
    /// A CSSOM inline-style override; it replaces the value of an existing `style`
    /// attribute only.
    pub inline_override: &'a dyn Fn(Handle) -> Option<&'a str>,
    /// Parse an inline style into declarations.
    pub inline_declarations: &'a dyn Fn(&str) -> Result<Vec<Declaration>, String>,
}

/// Physical scale for live HTML text and SVG viewports.
pub struct LiveOptions {
    pub layout_scale: f32,
}

/// Style the captured composed tree, hand the styled forest to `post_cascade` (it may
/// rewrite used styles, validate them or collect them; its error aborts the layout) and
/// lay it out with native text provenance.
///
/// # Errors
/// The declaration budget, a missing scope, an embedder callback's error, the hook's
/// error, or the snapshot's.
pub fn snapshot<T>(
    style: &LiveStyle,
    capture: &LiveCapture,
    options: &LiveOptions,
    post_cascade: impl FnOnce(&mut [StyledNode]) -> Result<T, String>,
    inputs: &SnapshotInputs,
    diagnostics: &mut Diagnostics,
) -> Result<(LayoutSnapshot, T), LiveError> {
    snapshot_with_stacking_contexts(
        style,
        capture,
        options,
        &[],
        post_cascade,
        inputs,
        diagnostics,
    )
}

/// Capture live layout with paint-source metadata from the same styled forest.
/// The host must independently own and validate all paint resources and retain
/// the same document epoch. Metadata does not prove browser or pixel parity.
///
/// # Errors
/// Returns the same styling and snapshot errors as [`snapshot`].
pub fn snapshot_with_paint<T>(
    style: &LiveStyle,
    capture: &LiveCapture,
    options: &LiveOptions,
    post_cascade: impl FnOnce(&mut [StyledNode]) -> Result<T, String>,
    inputs: &SnapshotInputs,
    diagnostics: &mut Diagnostics,
) -> Result<(LayoutSnapshot, T), LiveError> {
    snapshot_with_optional_layers(
        style,
        capture,
        options,
        &[],
        None,
        post_cascade,
        inputs,
        diagnostics,
        false,
        true,
    )
}

/// Lay out with per-element context evidence from the host's same canonical
/// presentation sample. IDs must name elements in this exact composed capture;
/// the caller preserves native owner/world identity and must not reenter guest JS.
/// This metadata is not inherited and does not create CSS declarations.
/// It is applied after the post-cascade hook so unit/zoom rewrites cannot erase it.
///
/// # Errors
/// The ordinary snapshot errors, or a foreign/stale/non-element context source.
pub fn snapshot_with_stacking_contexts<T>(
    style: &LiveStyle,
    capture: &LiveCapture,
    options: &LiveOptions,
    context_sources: &[SourceId],
    post_cascade: impl FnOnce(&mut [StyledNode]) -> Result<T, String>,
    inputs: &SnapshotInputs,
    diagnostics: &mut Diagnostics,
) -> Result<(LayoutSnapshot, T), LiveError> {
    snapshot_with_optional_layers(
        style,
        capture,
        options,
        context_sources,
        None,
        post_cascade,
        inputs,
        diagnostics,
        false,
        false,
    )
}

/// Layer ranks aligned with `LiveStyle::origins` and each origin's rule vector.
/// Each rank is the normal-order position within the rule's origin and scope;
/// `None` represents unlayered rules. Positions must come from the same layer
/// tree within each origin and scope. No position may equal `usize::MAX`.
pub struct LiveLayerPositions<'a> {
    pub origins: &'a [Vec<Option<usize>>],
    pub context_sources: &'a [SourceId],
}

/// Lay out a live tree with host-supplied cascade layer positions.
///
/// # Errors
/// Returns an error when positions do not match the origin/rule arrays, when
/// a source is invalid, or when styling, the post-cascade hook, or layout fails.
pub fn snapshot_with_layer_positions<T>(
    style: &LiveStyle,
    capture: &LiveCapture,
    options: &LiveOptions,
    layers: &LiveLayerPositions,
    post_cascade: impl FnOnce(&mut [StyledNode]) -> Result<T, String>,
    inputs: &SnapshotInputs,
    diagnostics: &mut Diagnostics,
) -> Result<(LayoutSnapshot, T), LiveError> {
    snapshot_with_optional_layers(
        style,
        capture,
        options,
        layers.context_sources,
        Some(layers.origins),
        post_cascade,
        inputs,
        diagnostics,
        false,
        false,
    )
}

/// Lay out with host-supplied layer positions and proven absence of generated content.
///
/// The proof and callback requirements are the same as for
/// [`snapshot_with_stacking_contexts_no_generated_content`]. Layer positions must
/// satisfy the contract of [`snapshot_with_layer_positions`].
///
/// # Errors
/// The ordinary snapshot errors, invalid layer positions, or invalid context sources.
pub fn snapshot_with_layer_positions_no_generated_content<T>(
    style: &LiveStyle,
    capture: &LiveCapture,
    options: &LiveOptions,
    layers: &LiveLayerPositions,
    post_cascade: impl FnOnce(&mut [StyledNode]) -> Result<T, String>,
    inputs: &SnapshotInputs,
    diagnostics: &mut Diagnostics,
) -> Result<(LayoutSnapshot, T), LiveError> {
    snapshot_with_optional_layers(
        style,
        capture,
        options,
        layers.context_sources,
        Some(layers.origins),
        post_cascade,
        inputs,
        diagnostics,
        true,
        false,
    )
}

/// Lay out a capture whose host has proven that no generated content can affect it.
///
/// The host must inspect all applicable UA, author, shadow, imported, adopted and
/// CSSOM-mutated stylesheets. Unknown or incomplete stylesheet evidence is not proof.
/// The proof applies only to this exact captured presentation. This entry point may
/// admit auto-height fixed containing blocks that the ordinary API rejects.
/// `post_cascade` must preserve the proof and must not reenter guest code or mutate
/// the captured DOM, stylesheets, or generated content before layout completes.
/// A retained snapshot and its collected styles describe that captured tree only.
/// The host must invalidate both when the live tree changes; comparing two old
/// values cannot prove the current tree is unchanged.
///
/// # Errors
/// The ordinary snapshot errors, or a foreign/stale/non-element context source.
pub fn snapshot_with_stacking_contexts_no_generated_content<T>(
    style: &LiveStyle,
    capture: &LiveCapture,
    options: &LiveOptions,
    context_sources: &[SourceId],
    post_cascade: impl FnOnce(&mut [StyledNode]) -> Result<T, String>,
    inputs: &SnapshotInputs,
    diagnostics: &mut Diagnostics,
) -> Result<(LayoutSnapshot, T), LiveError> {
    snapshot_with_optional_layers(
        style,
        capture,
        options,
        context_sources,
        None,
        post_cascade,
        inputs,
        diagnostics,
        true,
        false,
    )
}

const GRID_WITNESS_MAX_NODES: usize = 4096;
const GRID_WITNESS_MAX_DEPTH: usize = 128;
const GRID_WITNESS_MAX_PATH_UNITS: usize = 32768;

fn grid_identity_paths(
    capture: &LiveCapture,
) -> Option<std::collections::BTreeMap<&[usize], SourceId>> {
    use std::collections::{BTreeMap, BTreeSet};
    let mut ids = BTreeMap::new();
    let mut identity_units = 0usize;
    let mut unique = BTreeSet::new();
    for identity in &capture.identities {
        if identity.path.len() > GRID_WITNESS_MAX_DEPTH {
            return None;
        }
        identity_units = identity_units.checked_add(identity.path.len())?;
        if identity_units > GRID_WITNESS_MAX_PATH_UNITS {
            return None;
        }
        if !unique.insert(identity.id)
            || ids.insert(identity.path.as_slice(), identity.id).is_some()
        {
            return None;
        }
    }
    Some(ids)
}
fn grid_source_matches(
    node: &StyledNode,
    path: &[usize],
    capture: &LiveCapture,
    ids: &std::collections::BTreeMap<&[usize], SourceId>,
    seen: usize,
) -> bool {
    if seen > GRID_WITNESS_MAX_NODES {
        return false;
    }
    let source = match node {
        StyledNode::Element(element) => element.source,
        StyledNode::Text(text) => text.source,
    };
    source.is_some_and(|source| ids.get(path).copied() == Some(source_id(capture.document, source)))
}
fn grid_witness_element(element: &crate::StyledElement) -> bool {
    let display = crate::layout::value::display_of(&element.style);
    matches!(
        display,
        crate::layout::value::Display::Grid | crate::layout::value::Display::InlineGrid
    ) || (display == crate::layout::value::Display::Flex
        && (crate::layout_snapshot::fixed_containing::safe_wrapping_flex_parent(element)
            || crate::layout_snapshot::fixed_containing::safe_multi_row_parent(element)
            || crate::layout_snapshot::fixed_containing::safe_multi_column_parent(element)))
        || (display == crate::layout::value::Display::InlineFlex
            && crate::layout_snapshot::fixed_containing::safe_inline_flex_parent(element))
        || crate::layout_snapshot::fixed_containing::vertical_fixed_leaf_owner(element)
}
fn enqueue_grid_children<'a>(
    element: &'a crate::StyledElement,
    path: &[usize],
    pending: &mut Vec<(&'a StyledNode, Vec<usize>)>,
    seen: usize,
    path_units: &mut usize,
) -> Option<()> {
    if element.children.len()
        > GRID_WITNESS_MAX_NODES.saturating_sub(seen.saturating_add(pending.len()))
    {
        return None;
    }
    let depth = path.len().checked_add(1)?;
    if !element.children.is_empty() && depth > GRID_WITNESS_MAX_DEPTH {
        return None;
    }
    *path_units = path_units.checked_add(depth.checked_mul(element.children.len())?)?;
    if *path_units > GRID_WITNESS_MAX_PATH_UNITS {
        return None;
    }
    for (index, child) in element.children.iter().enumerate() {
        let mut child_path = path.to_vec();
        child_path.push(index);
        pending.push((child, child_path));
    }
    Some(())
}

// Only the authoritative pre-hook live tree may authorize the grid path.
// A bounded exact witness rejects changed paths, styles, attributes and source IDs.
fn grid_capture_witness(styled: &[StyledNode], capture: &LiveCapture) -> Option<Vec<StyledNode>> {
    layout_capture_witness(styled, capture, grid_witness_element)
}

fn layout_capture_witness(
    styled: &[StyledNode],
    capture: &LiveCapture,
    admits: impl Fn(&crate::StyledElement) -> bool,
) -> Option<Vec<StyledNode>> {
    if capture.identities.len() > GRID_WITNESS_MAX_NODES || styled.len() > GRID_WITNESS_MAX_NODES {
        return None;
    }
    let ids = grid_identity_paths(capture)?;
    let mut pending: Vec<_> = styled
        .iter()
        .enumerate()
        .map(|(i, node)| (node, vec![i]))
        .collect();
    let mut seen = 0usize;
    let mut path_units = pending.len();
    let mut has_grid = false;
    while let Some((node, path)) = pending.pop() {
        seen += 1;
        if !grid_source_matches(node, &path, capture, &ids, seen) {
            return None;
        }
        if let StyledNode::Element(element) = node {
            has_grid |= admits(element);
            enqueue_grid_children(element, &path, &mut pending, seen, &mut path_units)?;
        }
    }
    has_grid.then(|| styled.to_vec())
}

// Only called after the bounded exact live witness succeeds. The token carries
// the source identity and full flat-tree path, including intervening text nodes.
fn stamp_source_order(nodes: &mut [StyledNode], document: u32) {
    fn walk(nodes: &mut [StyledNode], document: u32, path: &mut Vec<usize>) {
        for (index, node) in nodes.iter_mut().enumerate() {
            path.push(index);
            if let StyledNode::Element(element) = node {
                if let Some(source) = element.source {
                    element
                        .style
                        .set_native_source_order(source_id(document, source).0, path);
                }
                walk(&mut element.children, document, path);
            }
            path.pop();
        }
    }
    walk(nodes, document, &mut Vec::new());
}

fn styled_snapshot_input(
    style: &LiveStyle,
    capture: &LiveCapture,
    layers: Option<&[Vec<Option<usize>>]>,
) -> Result<Vec<StyledNode>, LiveError> {
    let styled = if let Some(layers) = layers {
        style::style_with_layers(style, capture, Some(layers))?
    } else {
        style::style(style, capture)?
    };
    if crate::style::has_variable_failure(&styled) {
        return Err(LiveError::Snapshot(
            crate::layout_snapshot::SnapshotError::VariableComputation.into(),
        ));
    }
    Ok(styled)
}

#[allow(clippy::too_many_arguments)]
fn snapshot_with_optional_layers<T>(
    style: &LiveStyle,
    capture: &LiveCapture,
    options: &LiveOptions,
    context_sources: &[SourceId],
    layers: Option<&[Vec<Option<usize>>]>,
    post_cascade: impl FnOnce(&mut [StyledNode]) -> Result<T, String>,
    inputs: &SnapshotInputs,
    diagnostics: &mut Diagnostics,
    no_generated_content: bool,
    capture_paint: bool,
) -> Result<(LayoutSnapshot, T), LiveError> {
    let contexts = validated_contexts(style, capture, context_sources)?;
    let mut styled = styled_snapshot_input(style, capture, layers)?;
    let mut grid_witness = no_generated_content
        .then(|| grid_capture_witness(&styled, capture))
        .flatten();
    if let Some(before) = grid_witness.as_mut() {
        stamp_source_order(before, capture.document);
        stamp_source_order(&mut styled, capture.document);
    }

    let mut flex_witness = (no_generated_content && grid_witness.is_none())
        .then(|| layout_capture_witness(&styled, capture, flex_witness::has_flex))
        .flatten();
    // Keep the caller's collected styles and the eventual snapshot on the same
    // private source token. The exact pre/post comparison still gates authority.
    if let Some(before) = flex_witness.as_mut() {
        stamp_source_order(before, capture.document);
        stamp_source_order(&mut styled, capture.document);
    }
    let collected = post_cascade(&mut styled).map_err(LiveError::Embedder)?;
    let grid_live_evidence = grid_witness
        .as_ref()
        .is_some_and(|before| *before == styled);

    let flex_verified = flex_witness::unchanged(
        grid_witness
            .as_ref()
            .or(flex_witness.as_ref())
            .map(Vec::as_slice),
        &styled,
    );

    mark_contexts(&mut styled, capture.document, &contexts);

    let flex_allocation_witness = flex_verified
        .then(|| flex_witness::Witness::from_verified(&styled))
        .flatten()
        .map(std::sync::Arc::new);
    let original: Vec<_> = capture
        .original_text
        .iter()
        .map(|(&source_id, units)| SourceTextUnits { source_id, units })
        .collect();
    let options = NativeTextOptions {
        original_text: &original,
        svg_viewports: &capture.svg_viewports,
        layout_scale: options.layout_scale,
    };
    let mut snapshot = crate::layout_snapshot::snapshot_html_styled_tree_with_native_text_evidence(
        &styled,
        &capture.identities,
        &options,
        inputs,
        diagnostics,
        (
            no_generated_content,
            grid_live_evidence,
            flex_allocation_witness,
        ),
    )?;
    if capture_paint {
        snapshot.capture_paint_metadata(&styled, &capture.identities, inputs.width);
    }
    // The host-attested modal-dialog stack with chronology (#670): snapshot it
    // once from the live tree so a later mutation never silently moves it.
    snapshot.set_modal_dialog_stack(
        style
            .tree
            .tree
            .modal_dialog_stack()
            .iter()
            .map(|&(handle, seq)| (source_id(style.tree.document, handle), seq))
            .collect(),
    );
    // The host-attested popover stack with chronology (#670 wave 4): same
    // one-time capture pattern as the modal-dialog stack; the kind rides
    // alongside the sequence as a `u8` (0 auto, 1 manual, 2 hint).
    snapshot.set_popover_stack(
        style
            .tree
            .tree
            .popover_stack()
            .iter()
            .map(|&(handle, seq, kind)| {
                (source_id(style.tree.document, handle), seq, kind as u8)
            })
            .collect(),
    );
    // Same one-time capture for the host-attested frame census (#670 wave 5).
    snapshot.set_frame_census(style.tree.tree.frame_census());
    snapshot.certify_svg_without_css_box(svg_cssom::classify(&style.tree, capture, &styled));
    snapshot.set_svg_text_simple(svg_text::collect(
        style,
        capture,
        &styled,
        inputs.fonts,
        options.layout_scale,
    ));
    snapshot.set_svg_ctm(svg_ctm::collect(&style.tree, capture, &styled));
    snapshot.set_svg_animated_lengths(svg_animated_length::collect(style, capture, &styled));
    snapshot.set_svg_path_length(svg_path_length::collect(&style.tree, capture, &styled));
    snapshot.set_svg_pattern_transform(svg_pattern_transform::collect(
        &style.tree,
        capture,
        &styled,
    ));
    snapshot.set_svg_baseline_shift(svg_baseline::collect(&style.tree, capture, &styled));
    snapshot.set_svg_foreign_object(svg_foreignobject::collect(&style.tree, capture, &styled));
    let filter_passes = svg_filter_pass::collect(&style.tree, capture, &styled);
    snapshot.set_svg_filter_pass(filter_passes.admitted, filter_passes.rejected);
    snapshot.set_svg_text_anchor(svg_text_anchor::collect(
        style,
        capture,
        &styled,
        inputs.fonts,
    ));
    snapshot.set_svg_smil(svg_smil::collect(&style.tree, capture, &styled));
    snapshot.set_svg_gradients(svg_gradient::collect(style, capture, &styled));
    Ok((snapshot, collected))
}

fn validated_contexts(
    style: &LiveStyle,
    capture: &LiveCapture,
    sources: &[SourceId],
) -> Result<std::collections::HashSet<SourceId>, LiveError> {
    let contexts: std::collections::HashSet<_> = sources.iter().copied().collect();
    if contexts.is_empty() {
        return Ok(contexts);
    }
    if style.tree.document != capture.document || style.tree.tree.version != capture.tree_version {
        return Err(invalid_context());
    }
    let identities: std::collections::HashSet<_> = capture
        .identities
        .iter()
        .map(|identity| identity.id)
        .collect();
    for &source in &contexts {
        if source_document(source) != capture.document
            || !identities.contains(&source)
            || style.tree.tree.node_type(source_handle(source))
                != turbo_dom::rtdom::tree::NodeType::Element
        {
            return Err(invalid_context());
        }
    }
    Ok(contexts)
}

fn invalid_context() -> LiveError {
    LiveError::Embedder("native stacking context source does not match the live capture".into())
}

fn mark_contexts(
    nodes: &mut [StyledNode],
    document: u32,
    contexts: &std::collections::HashSet<SourceId>,
) {
    if contexts.is_empty() {
        return;
    }
    for node in nodes {
        let StyledNode::Element(element) = node else {
            continue;
        };
        if element
            .source
            .is_some_and(|handle| contexts.contains(&source_id(document, handle)))
        {
            element.style = element.style.clone().with_stacking_context();
        }
        mark_contexts(&mut element.children, document, contexts);
    }
}

#[cfg(test)]
mod chrome_tests;
#[cfg(test)]
mod flex_allocation_probe_tests;
#[cfg(test)]
#[path = "live/flex_css64_native_tests.rs"]
pub(crate) mod flex_css64_native_tests;
#[cfg(test)]
mod flex_forced_minimum_probe_tests;
#[cfg(test)]
mod flex_intrinsic_wpt_tests;
#[cfg(test)]
mod list_marker_chrome_tests;
#[cfg(test)]
mod modal_dialog_tests;
#[cfg(test)]
mod popover_tests;
#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod witness_identity_controls {
    use super::*;

    #[test]
    fn extracted_source_guard_rejects_missing_stale_and_over_budget_identity() {
        let capture = LiveCapture::empty(0, 0);
        let path = [0];
        let ids = std::collections::BTreeMap::from([(path.as_slice(), SourceId(1))]);
        let mut text = crate::StyledText {
            text: "x".into(),
            source: Some(Handle::from_raw(1)),
        };
        assert!(grid_source_matches(
            &StyledNode::Text(text.clone()),
            &path,
            &capture,
            &ids,
            1
        ));
        assert!(!grid_source_matches(
            &StyledNode::Text(text.clone()),
            &path,
            &capture,
            &ids,
            4097
        ));
        text.source = Some(Handle::from_raw(2));
        assert!(!grid_source_matches(
            &StyledNode::Text(text.clone()),
            &path,
            &capture,
            &ids,
            1
        ));
        text.source = None;
        assert!(!grid_source_matches(
            &StyledNode::Text(text),
            &path,
            &capture,
            &ids,
            1
        ));
    }

    #[test]
    fn extracted_identity_map_rejects_duplicate_sources_paths_and_depth() {
        let first = SourceIdentity {
            id: SourceId(1),
            path: vec![0],
        };
        let mut capture = LiveCapture::empty(0, 0);
        capture.identities.push(first.clone());
        assert_eq!(
            grid_identity_paths(&capture).unwrap().get(&[0][..]),
            Some(&SourceId(1))
        );
        capture.identities.push(SourceIdentity {
            id: SourceId(1),
            path: vec![1],
        });
        assert!(grid_identity_paths(&capture).is_none());
        capture.identities[1] = SourceIdentity {
            id: SourceId(2),
            path: vec![0],
        };
        assert!(grid_identity_paths(&capture).is_none());
        capture.identities[1] = SourceIdentity {
            id: SourceId(2),
            path: vec![0; 129],
        };
        assert!(grid_identity_paths(&capture).is_none());
        capture.identities = vec![first];
        assert!(grid_identity_paths(&capture).is_some());
    }
}
