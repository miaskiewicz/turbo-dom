//! Host-only access to the native documents behind DOM wrappers (feature
//! `host-internals`, doc-hidden).
//!
//! For embedders that implement native services over the live tree — turbo-surf's
//! native layout capture (`live_layout_dom.rs`) and compression-dictionary link
//! discovery (`compression_dictionary_dom.rs`). Nothing here is reachable from
//! page JavaScript; it only hands native handles and private records to Rust.
//!
//! The binding keeps one native document per V8 context and switches the
//! thread's *current* document when a callback enters through a node of another
//! context. The functions below follow the same model:
//!
//! 1. enter the document that owns a wrapper ([`enter_document_of`]) or a
//!    context ([`enter_context_document`]) — an RAII [`DocumentScope`];
//! 2. read the current document's [`Tree`] with [`with_tree`], translate
//!    wrappers to [`Handle`]s with [`handle_of`] and back with [`wrap`].
//!
//! Rules (all enforced by the binding's own callbacks the same way):
//! - `DocumentScope`s nest like a stack: drop them in reverse order of creation
//!   (ordinary lexical scoping does this).
//! - [`with_tree`]'s closure must not call back into the binding or V8 (the tree
//!   is borrowed for its duration); collect handles inside, act on them after.
//! - Handles are only meaningful for the document that was current when they
//!   were read; [`wrap`] and [`with_tree`] act on the current document.
use crate::browser_env::{
    collection_records, css_policy, dom_id_of, handle_of as binding_handle_of,
    is_connected as binding_is_connected, retire_custom_element_context, tagged_owner,
    with_tree as binding_with_tree, wrap as binding_wrap, DomContextId, DomScope, DOM,
    DOM_CONTEXTS, DOM_ID,
};

pub use super::storage_ownership::{collect_native_storage_if_needed, NativeStorageSweepReport};
pub use turbo_dom_parser::rtdom::tree::StorageCollectionOutcome;

#[path = "css_effect_lifecycle.rs"]
mod css_effect_lifecycle;
pub use css_effect_lifecycle::{
    css_effect_index_empty, css_effect_lifecycle, CssEffectKind, CssEffectLifecycle,
    CssEffectPhase, CssEffectSnapshot,
};

#[path = "presented_effects.rs"]
mod presented_effects;
pub use presented_effects::{
    sample_presented_effects, PresentedEffectsSnapshot, PresentedProperty, PresentedTarget,
    PresentedTargetState,
};

#[path = "cached_own_box.rs"]
mod cached_own_box;
pub use cached_own_box::{cached_own_box, CachedOwnBox};
#[path = "document_checkpoint_host.rs"]
mod document_checkpoint_host;
pub use crate::browser_env::drag_operation::{
    associate_drag_event, create_drag_operation, disassociate_drag_event, dispose_drag_operation,
    drag_verdict, set_drag_access, set_drag_drop_effect, set_drag_effect_allowed, DisposeOutcome,
    DragOperationError, DragOperationId, DragVerdict,
};
pub use crate::browser_env::drag_store::{
    DragAccess, DragData, DragError, DragLimits, DropEffect, EffectAllowed,
};
pub use document_checkpoint_host::{document_checkpoint, DocumentCheckpoint};

#[path = "selector_preparation.rs"]
mod selector_preparation;
pub use selector_preparation::{
    prepare_selector, selector_state_stamp, PreparedSelector, SelectorPreparationError,
    SelectorStateStamp,
};

pub use crate::browser_env::auxiliary_contexts::{
    commit_isolated_navigation as commit_isolated_auxiliary_navigation,
    commit_navigation as commit_auxiliary_navigation,
    document_fallback_base as auxiliary_document_fallback_base,
    document_url as auxiliary_document_url, identity as auxiliary_context_identity,
    initialize_document as initialize_auxiliary_document,
    initialize_root_document as initialize_root_auxiliary_document,
    initialize_root_utf16_source_positions as initialize_root_auxiliary_utf16_source_positions,
    initialize_utf16_source_positions as initialize_auxiliary_utf16_source_positions,
    install as install_auxiliary_context, install_nested as install_nested_auxiliary_source,
    is_closed as auxiliary_context_closed, open as open_auxiliary_context,
    open_hyperlink as open_auxiliary_hyperlink, opener as auxiliary_context_opener,
    retire as retire_auxiliary_context, run_init_scripts as run_auxiliary_init_scripts,
    set_ready_host as set_auxiliary_ready_host, sever_opener as sever_auxiliary_opener,
    try_initialize_utf16_source_positions as try_initialize_auxiliary_utf16_source_positions,
    AuxiliaryContextId, AuxiliaryHost, AuxiliaryIdentity, CloseHost, OpenHost, OpenRequest,
    OpenSource, ReadyAction as AuxiliaryReadyAction, ReadyHost as AuxiliaryReadyHost,
};
pub use crate::browser_env::auxiliary_window_proxy::{
    capture_exception as capture_auxiliary_window_exception,
    create_context as create_auxiliary_window_context,
    failed_access as auxiliary_window_failed_access,
    install_document as install_auxiliary_window_document_guard,
    install_host_hooks as install_auxiliary_window_hooks,
    is_window_context as is_auxiliary_window_context,
    synchronize_origins as synchronize_auxiliary_window_origins,
    template as auxiliary_window_template, HostHooks as AuxiliaryWindowHooks,
};
pub use crate::browser_env::document_stream::{
    set_frame_document_loader, FrameDocument, FrameDocumentLoader,
};
pub use crate::browser_env::frame_removal::{
    frame_host_still_in_removal, frame_hosts_in_removal_order, set_frame_removal_handler,
    set_frame_removal_interest, FrameRemovalHandler, FrameRemovalInterest, FrameRemovalScanError,
};
pub use crate::browser_env::hyperlink_activation::{
    hyperlink_activation_handled, set_hyperlink_activation_handler, HyperlinkActivationHandler,
};
pub use crate::browser_env::{
    host_composed_children, set_animation_presentation, AnimationPresentation,
};
/// Sequential keyboard focus navigation (Tab / Shift+Tab) as a trusted keydown's default action
/// (turbo-dom#605). See [`sequential_focus_navigation`].
pub use crate::browser_env::{
    sequential_focus_navigation, SequentialFocusOrigin, SequentialFocusStep,
};
pub use crate::css_snapshot::{RuleSnapshot, SheetSnapshot};
pub use turbo_dom_parser::rtdom::cascade::StylePolicy;
pub use turbo_dom_parser::rtdom::css_values::zoom_value;
pub use turbo_dom_parser::rtdom::tree::{Handle, Tree};

/// While alive, the binding's current document is the one that was entered;
/// dropping it restores the caller's document.
#[must_use = "the entered document is left again when the guard drops"]
pub struct DocumentScope {
    _scope: DomScope,
}

/// Enter the native document that owns `object` (a node or document wrapper).
/// Objects that are not native DOM wrappers enter the main document.
pub fn enter_document_of(scope: &mut v8::PinScope, object: v8::Local<v8::Object>) -> DocumentScope {
    DocumentScope {
        _scope: DomScope::for_object(scope, object),
    }
}

/// Enter the native document installed in `context`, if one was installed with
/// an independent document (`install_independent_*`).
pub fn enter_context_document(context: v8::Local<v8::Context>) -> Option<DocumentScope> {
    let id = context.get_slot::<DomContextId>()?;
    Some(DocumentScope {
        _scope: DomScope::enter(id.0),
    })
}

/// Read the current document's tree. `None` if no document is installed.
pub fn with_tree<R>(f: impl FnOnce(&Tree) -> R) -> Option<R> {
    binding_with_tree(f)
}

/// The native handle behind a node wrapper, or `None` for any other object.
pub fn handle_of(scope: &mut v8::PinScope, object: v8::Local<v8::Object>) -> Option<Handle> {
    binding_handle_of(scope, object)
}

/// The (identity-preserving) wrapper of `handle` in the current document.
pub fn wrap<'s>(scope: &mut v8::PinScope<'s, '_>, handle: Handle) -> v8::Local<'s, v8::Object> {
    binding_wrap(scope, handle)
}

/// Identity of the native document that owns `object`.
pub fn document_id_of(scope: &mut v8::PinScope, object: v8::Local<v8::Object>) -> u64 {
    dom_id_of(scope, object)
}

/// Identity of the current native document.
pub fn current_document_id() -> u64 {
    DOM_ID.with(|id| id.get())
}

/// Whether the current document is displayed in a browsing context (a live
/// window), as opposed to an inert or retired document.
pub fn is_browsing_context() -> bool {
    DOM.with(|state| {
        state
            .borrow()
            .as_ref()
            .is_some_and(|state| state.browsing_context)
    })
}

/// The V8 context the current document was installed in, while it is alive.
pub fn current_document_context<'s>(
    scope: &mut v8::PinScope<'s, '_>,
) -> Option<v8::Local<'s, v8::Context>> {
    DOM_CONTEXTS.with(|contexts| {
        contexts
            .borrow()
            .get(&current_document_id())
            .and_then(|context| context.to_local(scope))
    })
}

/// Retire a frame's document when its context goes away: its custom-element
/// registry is retired and the document stops being a browsing context.
pub fn retire_context(context: v8::Local<v8::Context>) {
    retire_custom_element_context(context);
    let Some(_document) = enter_context_document(context) else {
        return;
    };
    // Release the retired document's host drag operations (and their retained Files/wrappers)
    // without any guest callback (#597 A), while the document is entered so its id is current.
    crate::browser_env::drag_operation::retire_document(current_document_id());
    DOM.with(|state| {
        if let Some(state) = state.borrow_mut().as_mut() {
            state.pointer.touch = Default::default();
            state.browsing_context = false;
        }
    });
}

/// Whether `handle` is connected (shadow-including) in `tree`.
pub fn is_connected(tree: &Tree, handle: Handle) -> bool {
    binding_is_connected(tree, handle)
}

/// One live event listener the binding tracks: its event type, the three observable flags,
/// and how it was registered ([`ListenerSource`]). It deliberately carries NO callback, id,
/// signal or node — a read never exposes a listener's function identity/handle or source
/// text, and nothing here is reachable from page JS.
pub use crate::browser_env::{ListenerInfo, ListenerSource};

/// All LIVE event listeners registered on `handle`, one [`ListenerInfo`] per listener so the
/// caller can count them, across every event type. Listeners pending removal (removed, or an
/// aborted/once-consumed listener the binding has marked gone) are excluded. The result is
/// deterministic: sorted by event type, then by registration order within a type. Empty when
/// `handle` has no live listeners.
///
/// `handle` is read in whatever document the embedder resolved it in (e.g. via
/// [`handle_of`]); the binding's listener table is thread-wide, so a caller that wants a
/// single document/frame scopes the result with the handles it already resolves.
pub fn listeners_for(handle: Handle) -> Vec<ListenerInfo> {
    crate::browser_env::listeners_for_handle(handle)
}

/// The whole live listener table grouped by node handle: every handle with at least one live
/// listener maps to its [`ListenerInfo`]s (ordered as in [`listeners_for`]). A handle whose
/// listeners are all pending removal is absent. The caller scopes to a document/frame itself
/// using the handles it resolves (the table is thread-wide, not per document).
pub fn listeners_summary() -> std::collections::HashMap<Handle, Vec<ListenerInfo>> {
    crate::browser_env::listeners_summary_table()
}

/// The private interface record of a DOM wrapper (e.g. a document's
/// `cssHost`, whose `sheet`/`readAdopted`/`exportSheet` methods produce
/// [`SheetSnapshot`] JSON, and its `imageHost`, whose `setState(img, state)`
/// publishes an image's load state to the `HTMLImageElement` accessors and whose
/// `setLayoutQuery(query)` answers rendered images' boxes to `width` / `height` /
/// `x` / `y`; see the crate README "Image load state"). Page JS cannot reach it.
pub fn interface_record<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    object: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Value>> {
    collection_records::get(scope, object)
}

/// The host CSS policy applied to the current document (blocked sheets and
/// inline styles, CSSOM-applied inline overrides), cached per tree version.
pub fn cascade_policy(scope: &mut v8::PinScope) -> StylePolicy {
    css_policy::cascade_policy(scope)
}

/// Thread-wide invalidation revisions used by the binding's native cascade.
/// These conservatively include changes made in another document on the thread.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StyleRevisions {
    /// Stylesheets, rules, declarations, adoption and animation-model changes.
    pub cssom: u64,
    /// Selector state that need not change the native tree's version.
    pub live_state: u64,
}

/// Read cascade invalidation revisions without running guest JavaScript.
/// Hosts must also key cached results by owner document, tree version and any
/// relevant composition, viewport or presentation inputs.
#[must_use]
pub fn style_revisions() -> StyleRevisions {
    let (cssom, live_state) = crate::browser_env::host_style_revisions();
    StyleRevisions { cssom, live_state }
}

/// Why a native hover-chain commit was refused ([`commit_hover_chain`]).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HoverCommitError {
    /// No native document is installed in the current context, or the target document's tree
    /// is retired/unavailable. Nothing was committed.
    Unavailable,
    /// A chain entry is not a live node of the target physical document: it belongs to
    /// another document/realm, or is a stale/retired/forged wrapper. The hover chain is left
    /// unchanged (the commit is atomic — a rejected entry never partially commits).
    ForeignNode,
}

/// Commit a validated native hover chain for one physical document (turbo-dom#597). `chain`
/// is the embedder's current hit chain — the hovered element and its shadow-including
/// ancestors, in any order — supplied by Surf's own geometry/routing. An empty slice is a
/// valid commit that clears the hover state.
///
/// turbo-dom owns no cursor, pointer device, capture store or motion planner: it only
/// stores and matches the chain the host supplies. The committed state feeds the real
/// selector and style machinery — [`Tree::matches_scoped`], `query_selector(_all)` and the
/// native `getComputedStyle` cascade all see `:hover` consistently, and the live layout
/// input reads the same tree version — so a host can commit the chain *before* its trusted
/// boundary listeners run and have `matches(':hover')` and computed style agree. This call
/// never dispatches pointer/mouse events, runs no guest JavaScript and settles no
/// listener-driven mutations; boundary ordering stays with the embedder.
///
/// Every entry is validated against `document`'s physical document before any state change:
/// a node of another document/realm, or a stale/retired/forged wrapper, is rejected with
/// [`HoverCommitError::ForeignNode`] and the prior chain is kept (atomic, never partially
/// committed). Non-element and disconnected entries that pass ownership are dropped by the
/// tree. Returns whether the committed chain changed; an identical chain reports `false` and
/// avoids needless cache invalidation. Document retirement clears the chain with the rest of
/// the tree, so no guest callback is needed to release hover references.
pub fn commit_hover_chain(
    scope: &mut v8::PinScope,
    document: v8::Local<v8::Object>,
    chain: &[v8::Local<v8::Object>],
) -> Result<bool, HoverCommitError> {
    let target = document_id_of(scope, document);
    let _owner = enter_document_of(scope, document);
    // The entered document must be the one `document` names and own a live tree.
    if current_document_id() != target || with_tree(|_| ()).is_none() {
        return Err(HoverCommitError::Unavailable);
    }
    // Translate and validate every entry BEFORE mutating state, so a foreign/stale entry
    // leaves the prior chain untouched (atomic commit).
    let mut handles = Vec::with_capacity(chain.len());
    for &node in chain {
        if document_id_of(scope, node) != target {
            return Err(HoverCommitError::ForeignNode);
        }
        match handle_of(scope, node) {
            Some(handle) => handles.push(handle),
            None => return Err(HoverCommitError::ForeignNode),
        }
    }
    crate::browser_env::commit_hover_chain(&handles).ok_or(HoverCommitError::Unavailable)
}

/// Whether a live document or element has an active view transition. A document
/// conservatively reports any active transition in its tree, including detached
/// scoped roots. The caller must enter the object's document first. `None` means
/// unavailable, foreign, stale, forged, non-node, inert, or terminated. This
/// reads native state only; it never invokes page getters or guest JavaScript.
pub fn has_active_view_transition(
    scope: &mut v8::PinScope,
    object: v8::Local<v8::Object>,
) -> Option<bool> {
    if scope.is_execution_terminating()
        || tagged_owner(scope, object) != Some(Some(current_document_id()))
    {
        return None;
    }
    let handle = binding_handle_of(scope, object)?;
    DOM.with(|state| {
        let state = state.borrow();
        let state = state.as_ref()?;
        if !state.browsing_context || !state.view_transitions.ready || !state.tree.is_live(handle) {
            return None;
        }
        match state.tree.node_type_id(handle) {
            9 if handle == state.tree.root() => Some(!state.view_transitions.active.is_empty()),
            1 => Some(
                state
                    .view_transitions
                    .active
                    .iter()
                    .any(|(node, _)| *node == handle),
            ),
            _ => None,
        }
    })
}

/// Kind of native top-layer lifecycle entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeTopLayerKind {
    ModalDialog,
    Popover,
    Fullscreen,
}

/// Native top-layer membership from separate producer stacks. Cross-kind order,
/// backdrops and complete top-layer membership are not established.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeTopLayerMembership {
    pub modal_dialogs: Vec<Handle>,
    pub popovers: Vec<Handle>,
    pub fullscreen: Vec<Handle>,
    /// Back-to-front order among tracked kinds, when the sequence is certified.
    pub tracked_order: Option<Vec<(Handle, NativeTopLayerKind)>>,
    pub truncated: bool,
    pub membership_complete: bool,
    pub cross_kind_order_available: bool,
    pub backdrop_evidence_available: bool,
    pub paint_order_available: bool,
}

/// Read trusted per-kind membership for the current physical document. `None`
/// means the wrapper, active document or underlying membership is unavailable.
/// Entry counts are capped at 1,024; truncation is explicit. No guest code runs.
pub fn top_layer_membership(
    scope: &mut v8::PinScope,
    document: v8::Local<v8::Object>,
    max_entries: usize,
) -> Option<NativeTopLayerMembership> {
    if scope.is_execution_terminating()
        || tagged_owner(scope, document) != Some(Some(current_document_id()))
    {
        return None;
    }
    let handle = binding_handle_of(scope, document)?;
    DOM.with(|state| {
        let state = state.borrow();
        let state = state.as_ref()?;
        if !state.browsing_context
            || !state.popover.host_ready()
            || !state.tree.is_live(handle)
            || handle != state.tree.root()
            || state.tree.node_type_id(handle) != 9
        {
            return None;
        }
        let dialogs = state.dialog.host_modal_nodes();
        let mut popovers = state.popover.host_open_nodes();
        let fullscreen = state.tree.fullscreen_stack();
        let total = dialogs
            .len()
            .saturating_add(popovers.len())
            .saturating_add(fullscreen.len());
        let mut remaining = max_entries.min(1024);
        let mut ancestry_budget = 10_000usize;
        let mut copy = |nodes: &mut dyn Iterator<Item = Handle>| -> Option<Vec<Handle>> {
            let mut out = Vec::new();
            for node in nodes.take(remaining) {
                if !state.tree.is_live(node) {
                    return None;
                }
                let mut ancestor = Some(node);
                let mut connected = false;
                while let Some(current) = ancestor {
                    ancestry_budget = ancestry_budget.checked_sub(1)?;
                    if current == handle {
                        connected = true;
                        break;
                    }
                    ancestor = state
                        .tree
                        .parent(current)
                        .or_else(|| state.tree.shadow_host(current));
                }
                if !connected {
                    return None;
                }
                out.push(node);
            }
            remaining -= out.len();
            Some(out)
        };
        let modal_dialogs = copy(&mut dialogs.iter().copied())?;
        let popovers = copy(&mut popovers)?;
        let fullscreen = copy(&mut fullscreen.iter().copied())?;
        let truncated = total > max_entries.min(1024);
        let tracked_order = if state.top_layer_order_reliable && !truncated {
            Some(
                state
                    .top_layer_order
                    .iter()
                    .map(|(node, kind)| {
                        (
                            *node,
                            match kind {
                                0 => NativeTopLayerKind::ModalDialog,
                                1 => NativeTopLayerKind::Popover,
                                _ => NativeTopLayerKind::Fullscreen,
                            },
                        )
                    })
                    .collect(),
            )
        } else {
            None
        };
        let cross_kind_order_available = tracked_order.is_some();
        Some(NativeTopLayerMembership {
            modal_dialogs,
            popovers,
            fullscreen,
            tracked_order,
            truncated,
            membership_complete: false,
            cross_kind_order_available,
            backdrop_evidence_available: false,
            paint_order_available: false,
        })
    })
}

/// Candidate elements for a narrow top-layer proof. This is only a structural
/// filter: callers must separately reject authored/adopted CSS, active effects,
/// pending overlay transitions and unavailable source joins. No guest code runs.
/// The result is absent for a retired document, untracked producer, unsupported
/// element, shadow root or a document larger than 128 nodes.
pub fn restricted_top_layer_candidates(
    scope: &mut v8::PinScope,
    document: v8::Local<v8::Object>,
) -> Option<Vec<Handle>> {
    if scope.is_execution_terminating()
        || tagged_owner(scope, document) != Some(Some(current_document_id()))
    {
        return None;
    }
    let root = binding_handle_of(scope, document)?;
    DOM.with(|state| {
        let state = state.borrow();
        let state = state.as_ref()?;
        if !state.browsing_context
            || !state.popover.host_ready()
            || !state.view_transitions.ready
            || !state.view_transitions.active.is_empty()
            || state.activation.host_has_open_picker()
            || !state.tree.is_live(root)
            || root != state.tree.root()
            || state.tree.node_type_id(root) != 9
        {
            return None;
        }
        let tree = &state.tree;
        let mut pending = vec![root];
        let mut elements = Vec::new();
        let mut visited = 0usize;
        while let Some(node) = pending.pop() {
            visited += 1;
            if visited > 128 || !tree.is_live(node) || tree.shadow_root(node).is_some() {
                return None;
            }
            match tree.node_type_id(node) {
                1 => {
                    if tree.namespace_uri(node) != Some("http://www.w3.org/1999/xhtml")
                        || !matches!(
                            tree.local_name(node),
                            Some("html" | "head" | "body" | "div" | "span" | "dialog")
                        )
                        || tree.get_attribute(node, "is").is_some()
                    {
                        return None;
                    }
                    elements.push(node);
                }
                3 | 8 | 9 | 10 => {}
                _ => return None,
            }
            let mut child = tree.first_child(node);
            while let Some(current) = child {
                if visited + pending.len() >= 128 {
                    return None;
                }
                pending.push(current);
                child = tree.next_sibling(current);
            }
        }
        Some(elements)
    })
}

/// The native hover chain currently committed for `document`'s physical document, as live
/// node wrappers (turbo-dom#597). Host inspection only; reads no guest getters. `None` when
/// the document is unavailable/retired.
pub fn hover_chain<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
) -> Option<Vec<v8::Local<'s, v8::Object>>> {
    let target = document_id_of(scope, document);
    let _owner = enter_document_of(scope, document);
    if current_document_id() != target {
        return None;
    }
    let handles = crate::browser_env::current_hover_chain()?;
    Some(handles.into_iter().map(|h| wrap(scope, h)).collect())
}

/// Typed result writer for native setter/definer callbacks over the selected V8 ABI.
pub use crate::browser_env::mutation_result::NamedMutationResult;

#[path = "termination_recovery.rs"]
mod termination_recovery;
pub use termination_recovery::{recover_after_termination, TerminationRecoveryError};

/// Seed a live native document's Location, history and base from an absolute
/// HTTP(S) URL. Call before guest code; on failure discard the setup context.
pub fn seed_primary_document_location<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
    url: &str,
) -> bool {
    crate::browser_env::document_stream::seed_host_location(scope, document, url)
}

/// Compose an explicitly host-owned own `readyState` descriptor with guest stream
/// phases. Registration reads descriptors without invoking accessors. After host
/// document replacement, reads delegate to the captured host getter again. Later
/// author redefinitions remain authoritative. Nonconfigurable descriptors fail
/// without changing the document or descriptor.
pub fn register_document_stream_readiness<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
) -> Result<(), &'static str> {
    crate::browser_env::document_stream::register_readiness(scope, document)
}

pub use super::event_listeners::{set_window_unload_allowed, WindowUnloadAllowed};
