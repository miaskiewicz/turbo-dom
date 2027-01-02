//! Activation-gated behavior over the embedder's user activation: `showPicker()`, the
//! fullscreen API (a genuine per-document fullscreen stack in the top layer), the details
//! toggle event summary activation relies on, and the close watcher manager behind Esc
//! close requests and `closedby=any`/popover light dismiss.
//!
//! Activation itself belongs to the embedder: only it delivers trusted input. Without a
//! host (turbo-test's own runner) no input ever activates a window, so every gate reports
//! Chrome's refusal for a page nobody has interacted with.
use super::*;

/// What the embedder answers for a node document's window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActivationQuery {
    /// The window has transient activation.
    Transient,
    /// Consume transient activation across the window's frame tree.
    ConsumeTransient,
    /// The window has history-action activation.
    HistoryAction,
    /// Consume history-action activation across the window's frame tree.
    ConsumeHistoryAction,
    /// The window's frame is cross-origin to its top-level frame.
    CrossOriginFrame,
    /// The document's permissions policy enables `fullscreen`.
    FullscreenAllowed,
    /// The window has sticky activation (it has ever been activated): the autoplay policy
    /// of media `play()` (turbo-dom#323).
    Sticky,
}

/// Answers a query for the given Document object.
pub type ActivationHost = fn(&mut v8::PinScope, v8::Local<v8::Object>, ActivationQuery) -> bool;
struct HostSlot(ActivationHost);
struct Hook(v8::Weak<v8::Function>);
fn_slots!([Hook]);

/// Register the embedder's activation authority for a realm, before guest code runs.
pub fn set_activation_host(context: v8::Local<v8::Context>, host: ActivationHost) {
    context.set_slot(std::rc::Rc::new(HostSlot(host)));
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Watcher {
    Dialog(Handle),
    Popover(Handle),
}
impl Watcher {
    fn node(self) -> Handle {
        match self {
            Watcher::Dialog(node) | Watcher::Popover(node) => node,
        }
    }
}

struct FullscreenEntry {
    node: Handle,
    prefixed: bool,
}

/// https://html.spec.whatwg.org/#close-watcher-manager
struct Manager {
    groups: Vec<Vec<Watcher>>,
    allowed: usize,
    next_allows_new_group: bool,
    canceling: std::collections::HashSet<Watcher>,
    /// Each established watcher's identity: a node closed and reopened gets a new close
    /// watcher, which an earlier request no longer reaches (turbo-dom#150).
    ids: HashMap<Watcher, u64>,
    next_id: u64,
}
impl Default for Manager {
    fn default() -> Self {
        Self {
            groups: Vec::new(),
            allowed: 1,
            next_allows_new_group: true,
            canceling: Default::default(),
            ids: HashMap::new(),
            next_id: 0,
        }
    }
}

#[derive(Default)]
pub(super) struct State {
    fullscreen: Vec<FullscreenEntry>,
    /// Each details element's open state as of its last attribute change.
    details: HashMap<Handle, bool>,
    /// Pending details toggle tasks: the coalesced old state and the task id.
    details_tasks: HashMap<Handle, (bool, u64)>,
    next_task: u64,
    watchers: Manager,
    /// The document's open dialogs list, in opening order.
    open_dialogs: Vec<Handle>,
    dialog_pointerdown: Option<Handle>,
    popover_pointerdown: Option<Handle>,
    /// The control whose picker a successful showPicker() opened. No picker UI exists to
    /// dismiss it, so it stays open (`:open`) until another picker opens or the control
    /// leaves the document, as Chrome 156's headless pickers do (turbo-dom#188).
    open_picker: Option<Handle>,
}
impl State {
    pub(super) fn host_has_open_picker(&self) -> bool {
        self.open_picker.is_some()
    }

    pub(super) fn sweep_storage(&mut self, tree: &Tree) {
        self.fullscreen.retain(|entry| tree.is_live(entry.node));
        self.details.retain(|node, _| tree.is_live(*node));
        self.details_tasks.retain(|node, _| tree.is_live(*node));
        self.open_dialogs.retain(|node| tree.is_live(*node));
        self.open_picker = self.open_picker.filter(|node| tree.is_live(*node));
        for group in &mut self.watchers.groups {
            group.retain(|watcher| tree.is_live(watcher.node()));
        }
        self.watchers.groups.retain(|group| !group.is_empty());
        self.watchers
            .canceling
            .retain(|watcher| tree.is_live(watcher.node()));
        self.watchers
            .ids
            .retain(|watcher, _| tree.is_live(watcher.node()));
        for target in [&mut self.dialog_pointerdown, &mut self.popover_pointerdown] {
            if target.is_some_and(|node| !tree.is_live(node)) {
                *target = None;
            }
        }
    }
}

fn state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    DOM.with(|dom| dom.borrow_mut().as_mut().map(|dom| f(&mut dom.activation)))
}

fn html(tree: &Tree, node: Handle, name: &str) -> bool {
    tree.node_type_id(node) == 1
        && tree.namespace_id(node) == 0
        && tree.local_name(node) == Some(name)
}

fn document_object<'s>(scope: &mut v8::PinScope<'s, '_>) -> Option<v8::Local<'s, v8::Object>> {
    let root = with_tree(|tree| tree.root())?;
    Some(wrap(scope, root))
}

/// Ask the embedder about the current DOM's document. Absent a host nothing is active.
fn query(scope: &mut v8::PinScope, kind: ActivationQuery) -> bool {
    // Callers run inside a DOM scope: `dispatch` resolved its receiver's node and
    // `request_close` holds a watched one.
    let document = document_object(scope).expect("activation queries run inside a DOM scope");
    let host = document
        .get_creation_context(scope)
        .and_then(|context| context.get_slot::<HostSlot>().map(|slot| slot.0));
    match host {
        Some(host) => host(scope, document, kind),
        None => kind == ActivationQuery::FullscreenAllowed,
    }
}

/// Whether the current DOM's window has sticky activation (never, without a host).
pub(super) fn sticky_activation(scope: &mut v8::PinScope) -> bool {
    query(scope, ActivationQuery::Sticky)
}

fn fully_active() -> bool {
    DOM.with(|dom| {
        dom.borrow()
            .as_ref()
            .is_some_and(|dom| dom.browsing_context)
    })
}

/// Call the module's private JS hook in `node`'s realm.
fn hook<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    operation: &str,
    arguments: &[v8::Local<'s, v8::Value>],
) -> Option<v8::Local<'s, v8::Value>> {
    let context = scope.get_current_context();
    let document = document_object(scope)?;
    let context = document.get_creation_context(scope).unwrap_or(context);
    let function = context.get_slot::<Hook>()?;
    let function = function.0.to_local(scope)?;
    let mut values = vec![v8::String::new(scope, operation)?.into()];
    values.extend_from_slice(arguments);
    let receiver = v8::undefined(scope).into();
    v8::tc_scope!(let scope, scope);
    let result = function.call(scope, receiver, &values);
    if !scope.has_terminated() {
        if let Some(error) = scope.exception() {
            scope.reset();
            custom_elements::report_value(scope, error);
            return None;
        }
    }
    result.map(|value| v8::Local::new(scope, value))
}

// ---- Fullscreen ----

fn fullscreen_top() -> Option<Handle> {
    state(|state| state.fullscreen.last().map(|entry| entry.node)).flatten()
}

/// Report the fullscreen stack to the tree, where the selector engine matches
/// `:fullscreen` and `:-webkit-full-screen-ancestor` (miaskiewicz/turbo-dom#58),
/// and mirror the topmost entry into rtdom's fullscreen top-layer chronology
/// (miaskiewicz/turbo-dom#670). The top-layer entry is Chrome's document-level
/// `fullscreenElement`: strictly zero or one. A nested fullscreen (an iframe
/// chain) is modeled as a REPLACEMENT in the top-layer slot — the earlier
/// element's sequence is dropped and the new one gets a strictly greater one,
/// so chronology is still provable.
fn sync_fullscreen_tree() {
    DOM.with(|dom| {
        if let Some(dom) = dom.borrow_mut().as_mut() {
            let nodes: Vec<Handle> = dom
                .activation
                .fullscreen
                .iter()
                .map(|entry| entry.node)
                .collect();
            dom.tree.set_fullscreen_stack(&nodes);
            match nodes.last().copied() {
                Some(top) if !dom.tree.is_fullscreen_top_layer_element(top) => {
                    dom.tree.enter_fullscreen_top_layer(top);
                }
                None => {
                    dom.tree.exit_fullscreen_top_layer();
                }
                _ => {}
            }
            dom.reconcile_top_layer();
        }
    });
}

fn push_fullscreen(node: Handle, prefixed: bool) -> bool {
    let moved = state(|state| {
        state.fullscreen.iter().any(|entry| entry.node == node)
            && state
                .fullscreen
                .last()
                .is_some_and(|entry| entry.node != node)
    })
    .unwrap_or(false);
    let pushed = state(|state| {
        if state
            .fullscreen
            .last()
            .is_some_and(|entry| entry.node == node)
        {
            return false;
        }
        state.fullscreen.retain(|entry| entry.node != node);
        state.fullscreen.push(FullscreenEntry { node, prefixed });
        true
    })
    .unwrap_or(false);
    if moved {
        DOM.with(|dom| {
            if let Some(dom) = dom.borrow_mut().as_mut() {
                dom.top_layer_order_reliable = false;
            }
        });
    }
    sync_fullscreen_tree();
    pushed
}

/// Unfullscreen the document's fullscreen element; it leaves the top layer.
fn pop_fullscreen() -> Option<(Handle, bool)> {
    let popped = state(|state| {
        state
            .fullscreen
            .pop()
            .map(|entry| (entry.node, entry.prefixed))
    })
    .flatten();
    sync_fullscreen_tree();
    popped
}

/// The fullscreen element removing steps: a removed element leaves the top layer at once;
/// when it was the document's fullscreen element its change event targets the document.
fn disconnect_fullscreen(scope: &mut v8::PinScope, root: Handle, include_root: bool) {
    let removed = DOM.with(|dom| {
        let mut dom = dom.borrow_mut();
        let dom = dom.as_mut()?;
        let tree = &dom.tree;
        let inside = |node: Handle| {
            let (mut previous, mut current) = (None, Some(node));
            while let Some(node) = current {
                if node == root {
                    return include_root
                        || previous.is_some_and(|child| tree.parent(child) == Some(root));
                }
                previous = Some(node);
                current = tree.parent(node).or_else(|| tree.shadow_host(node));
            }
            false
        };
        let stack = &mut dom.activation.fullscreen;
        let top = stack
            .last()
            .filter(|entry| inside(entry.node))
            .map(|entry| entry.prefixed);
        stack.retain(|entry| !inside(entry.node));
        top
    });
    sync_fullscreen_tree();
    if let (Some(prefixed), Some(document)) = (removed, document_object(scope)) {
        let prefixed = v8::Boolean::new(scope, prefixed);
        hook(
            scope,
            "fullscreen-removed",
            &[document.into(), prefixed.into()],
        );
    }
}

// ---- Details toggle events ----

/// Wrapper creation observes a details element's open state before script can change it.
pub(super) fn observe(handle: Handle) {
    let open = with_tree(|tree| {
        html(tree, handle, "details").then(|| tree.get_attribute_ns(handle, None, "open").is_some())
    })
    .flatten();
    if let Some(open) = open {
        state(|state| {
            state.details.entry(handle).or_insert(open);
        });
    }
}

/// Details elements whose `open` attribute was set without the binding's attribute-change
/// steps (the parser, a clone's copied attributes): each new one (no queued toggle) runs the
/// attribute changed steps from "closed", queueing its toggle task (Chrome 156,
/// turbo-dom#131). `roots` and their descendants are walked, template contents included.
pub(super) fn created_details(scope: &mut v8::PinScope, roots: &[Handle]) {
    let mut stack = roots.iter().rev().copied().collect::<Vec<_>>();
    let mut contents = Vec::new();
    while let Some(node) = stack.pop() {
        if scope.is_execution_terminating() {
            return;
        }
        let Some((details, template, children)) = with_tree(|tree| {
            let element = tree.node_type_id(node) == 1;
            (
                element
                    && html(tree, node, "details")
                    && tree.get_attribute_ns(node, None, "open").is_some(),
                element && html(tree, node, "template"),
                tree.children(node),
            )
        }) else {
            return;
        };
        // The nodes are new: a recorded state came from wrapper creation after the parse.
        if details && state(|state| !state.details_tasks.contains_key(&node)).unwrap_or(false) {
            state(|state| state.details.insert(node, false));
            attribute_changed(scope, node, "open");
        }
        stack.extend(children.into_iter().rev());
        if template {
            let object = wrap(scope, node);
            if let Some(content) = template_contents::ensure(scope, object) {
                contents.push(content);
            }
        }
    }
    // Template contents belong to their template's inert document.
    for content in contents {
        let _owner = DomScope::for_object(scope, content);
        if let Some(handle) = handle_of(scope, content) {
            created_details(scope, &[handle]);
        }
    }
}

/// https://html.spec.whatwg.org/#the-details-element attribute changed steps for `open`.
pub(super) fn attribute_changed(scope: &mut v8::PinScope, handle: Handle, name: &str) {
    if name != "open" {
        return;
    }
    let open = with_tree(|tree| {
        html(tree, handle, "details").then(|| tree.get_attribute_ns(handle, None, "open").is_some())
    })
    .flatten();
    let Some(open) = open else {
        return;
    };
    let queued = state(|state| {
        // A details that was observed in another DomScope (e.g. a clone made
        // under the template contents' inert document, then adopted into
        // the main document) is unseen in the current state. The initial
        // observed state is the opposite of the new attribute state: if
        // `open` just became true, the details was closed before; vice
        // versa. This matches Chrome's "queue a toggle when the attribute
        // crosses from the opposite state the first time" behavior
        // (turbo-dom#131, and the activation-behavior WPT's cloned-template
        // details).
        let old = state.details.insert(handle, open).unwrap_or(!open);
        if old == open {
            return None;
        }
        let old = match state.details_tasks.get(&handle) {
            Some((pending, _)) => *pending,
            None => old,
        };
        state.next_task += 1;
        state.details_tasks.insert(handle, (old, state.next_task));
        Some((old, state.next_task))
    })
    .flatten();
    let Some((old, task)) = queued else {
        return;
    };
    let node = wrap(scope, handle);
    let old = v8::Boolean::new(scope, old);
    let task = v8::Number::new(scope, task as f64);
    hook(
        scope,
        "details-toggle",
        &[node.into(), old.into(), task.into()],
    );
}

/// Claim a queued details toggle task: whether it is still current.
fn take_details_task(handle: Handle, task: u64) -> bool {
    state(|state| {
        if state
            .details_tasks
            .get(&handle)
            .is_some_and(|(_, id)| *id == task)
        {
            state.details_tasks.remove(&handle);
            true
        } else {
            false
        }
    })
    .unwrap_or(false)
}

// ---- Close watchers ----

fn establish(watcher: Watcher) {
    if !fully_active() {
        return;
    }
    state(|state| {
        let manager = &mut state.watchers;
        if manager.groups.len() < manager.allowed {
            manager.groups.push(vec![watcher]);
        } else if let Some(group) = manager.groups.last_mut() {
            group.push(watcher);
        }
        manager.next_allows_new_group = true;
        manager.next_id += 1;
        manager.ids.insert(watcher, manager.next_id);
    });
}

fn destroy(watcher: Watcher) {
    state(|state| {
        let manager = &mut state.watchers;
        for group in &mut manager.groups {
            group.retain(|entry| *entry != watcher);
        }
        manager.groups.retain(|group| !group.is_empty());
        manager.ids.remove(&watcher);
    });
}

fn watching(watcher: Watcher) -> bool {
    state(|state| {
        state
            .watchers
            .groups
            .iter()
            .flatten()
            .any(|entry| *entry == watcher)
    })
    .unwrap_or(false)
}

/// A dialog's close watcher is enabled unless its computed closedby state is None.
fn enabled(watcher: Watcher) -> bool {
    let Watcher::Dialog(node) = watcher else {
        return true;
    };
    if !with_tree(|tree| tree.get_attribute_ns(node, None, "open").is_some()).unwrap_or(false) {
        return false;
    }
    let value = with_tree(|tree| {
        tree.get_attribute_ns(node, None, "closedby")
            .map(|value| value.to_string())
    })
    .flatten()
    .map(|value| value.to_ascii_lowercase());
    match value.as_deref() {
        Some("any" | "closerequest") => true,
        Some("none") => false,
        _ => html_dialog::is_modal(node),
    }
}

/// Dialogs establish their close watcher while opening and enter the open dialogs list.
pub(super) fn dialog_opened(node: Handle) {
    establish(Watcher::Dialog(node));
    state(|state| {
        state.open_dialogs.retain(|entry| *entry != node);
        state.open_dialogs.push(node);
    });
}

pub(super) fn dialog_closed(node: Handle) {
    destroy(Watcher::Dialog(node));
    state(|state| state.open_dialogs.retain(|entry| *entry != node));
}

/// The control with an open picker (the caller checks it is still connected).
pub(super) fn open_picker() -> Option<Handle> {
    state(|state| state.open_picker).flatten()
}

pub(super) fn popover_shown(node: Handle) {
    establish(Watcher::Popover(node));
}

pub(super) fn popover_hidden(node: Handle) {
    destroy(Watcher::Popover(node));
}

/// The dialog removing steps destroy the close watcher and leave the open dialogs list.
fn disconnect_dialogs(root: Handle, include_root: bool) {
    let removed = DOM.with(|dom| {
        let dom = dom.borrow();
        // Removal runs on a node of the current DOM (html_popover::disconnect's callers).
        let dom = dom
            .as_ref()
            .expect("the dialog removing steps run inside a DOM scope");
        let tree = &dom.tree;
        dom.activation
            .open_dialogs
            .iter()
            .copied()
            .filter(|&node| {
                let (mut previous, mut current) = (None, Some(node));
                while let Some(node) = current {
                    if node == root {
                        return include_root
                            || previous.is_some_and(|child| tree.parent(child) == Some(root));
                    }
                    previous = Some(node);
                    current = tree.parent(node).or_else(|| tree.shadow_host(node));
                }
                false
            })
            .collect::<Vec<_>>()
    });
    for node in removed {
        dialog_closed(node);
    }
}

pub(super) fn disconnect(scope: &mut v8::PinScope, root: Handle, include_root: bool) {
    disconnect_dialogs(root, include_root);
    disconnect_fullscreen(scope, root, include_root);
}

/// https://html.spec.whatwg.org/#close-watcher-request-close
fn request_close(scope: &mut v8::PinScope, watcher: Watcher, require_history: bool) -> bool {
    if !watching(watcher) || !enabled(watcher) || !fully_active() {
        return true;
    }
    if state(|state| state.watchers.canceling.contains(&watcher)).unwrap_or(true) {
        return true;
    }
    let can_prevent = !require_history
        || (state(|state| state.watchers.groups.len() < state.watchers.allowed).unwrap_or(false)
            && query(scope, ActivationQuery::HistoryAction));
    let id = state(|state| state.watchers.ids.get(&watcher).copied()).flatten();
    state(|state| state.watchers.canceling.insert(watcher));
    let proceed = match watcher {
        Watcher::Dialog(node) => {
            let node = wrap(scope, node);
            let can_prevent = v8::Boolean::new(scope, can_prevent);
            hook(scope, "dialog-cancel", &[node.into(), can_prevent.into()])
                .is_none_or(|value| value.is_true())
        }
        Watcher::Popover(_) => true,
    };
    state(|state| state.watchers.canceling.remove(&watcher));
    if !proceed {
        query(scope, ActivationQuery::ConsumeHistoryAction);
        return false;
    }
    // The cancel action may have destroyed the watcher, or closed and reopened its dialog.
    let current = state(|state| state.watchers.ids.get(&watcher).copied()).flatten();
    if current != id || !fully_active() {
        return true;
    }
    destroy(watcher);
    match watcher {
        Watcher::Dialog(node) => {
            let node = wrap(scope, node);
            hook(scope, "dialog-close", &[node.into()]);
        }
        Watcher::Popover(node) => html_popover::hide_popover(scope, node),
    }
    true
}

/// https://html.spec.whatwg.org/#process-close-watchers for a close request (Esc) in
/// `document`'s window. Returns whether a close watcher was processed.
pub fn process_close_watchers(scope: &mut v8::PinScope, document: v8::Local<v8::Object>) -> bool {
    let _dom = DomScope::for_object(scope, document);
    let group = state(|state| state.watchers.groups.last().cloned())
        .flatten()
        .unwrap_or_default();
    let mut processed = false;
    for watcher in group.into_iter().rev() {
        if enabled(watcher) && watching(watcher) {
            processed = true;
        }
        if !request_close(scope, watcher, true) {
            break;
        }
    }
    state(|state| {
        if state.watchers.allowed > 1 {
            state.watchers.allowed -= 1;
        }
    });
    processed
}

/// https://html.spec.whatwg.org/#notify-the-close-watcher-manager-about-user-activation
pub fn notify_user_activation(scope: &mut v8::PinScope, document: v8::Local<v8::Object>) {
    let _dom = DomScope::for_object(scope, document);
    state(|state| {
        let manager = &mut state.watchers;
        if manager.next_allows_new_group {
            manager.allowed += 1;
        }
        manager.next_allows_new_group = false;
    });
}

/// The topmost modal dialog when `node` is outside it: hit testing skips the inert page
/// and lands on that dialog's `::backdrop`, so pointer input targets the dialog.
pub fn modal_backdrop<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    node: v8::Local<v8::Object>,
) -> Option<v8::Local<'s, v8::Object>> {
    let _dom = DomScope::for_object(scope, node);
    let handle = handle_of(scope, node)?;
    let dialog = html_dialog::blocking_dialog(handle)?;
    Some(wrap(scope, dialog))
}

/// Shadow-including inclusive ancestors (slot assignment is not consulted).
fn flat_ancestors(tree: &Tree, node: Handle) -> Vec<Handle> {
    let mut out = Vec::new();
    let mut current = Some(node);
    while let Some(node) = current {
        out.push(node);
        current = tree.parent(node).or_else(|| tree.shadow_host(node));
    }
    out
}

/// https://html.spec.whatwg.org/#topmost-clicked-popover
fn topmost_clicked_popover(scope: &mut v8::PinScope, node: Handle) -> Option<Handle> {
    let ancestors = with_tree(|tree| flat_ancestors(tree, node)).unwrap_or_default();
    let clicked = ancestors
        .iter()
        .copied()
        .find(|&node| html_popover::auto_showing(node));
    let mut invoked = None;
    for &ancestor in &ancestors {
        let value = wrap(scope, ancestor);
        let target = hook(scope, "invoker-target", &[value.into()])
            .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
            .and_then(|target| handle_of(scope, target));
        if let Some(target) = target.filter(|&target| html_popover::auto_showing(target)) {
            invoked = Some(target);
            break;
        }
    }
    match (clicked, invoked) {
        (Some(clicked), Some(invoked)) => Some(html_popover::topmost_of(clicked, invoked)),
        (clicked, invoked) => clicked.or(invoked),
    }
}

/// https://html.spec.whatwg.org/#nearest-clicked-dialog; `backdrop` is the embedder's
/// hit test landing outside the topmost modal dialog's border box.
fn nearest_clicked_dialog(node: Handle, backdrop: bool) -> Option<Handle> {
    with_tree(|tree| {
        if backdrop && html(tree, node, "dialog") {
            return None;
        }
        flat_ancestors(tree, node).into_iter().find(|&ancestor| {
            html(tree, ancestor, "dialog")
                && tree.get_attribute_ns(ancestor, None, "open").is_some()
        })
    })
    .flatten()
}

/// Light dismiss for a trusted `pointerdown`/`pointerup` the embedder dispatched:
/// https://html.spec.whatwg.org/#popover-light-dismiss and #light-dismiss-open-dialogs.
pub fn light_dismiss(scope: &mut v8::PinScope, event: v8::Local<v8::Object>, backdrop: bool) {
    let Some(record) = event_record(scope, event) else {
        return;
    };
    if !get_bool_prop(scope, record, "trusted") {
        return;
    }
    let kind = get_str_prop(scope, record, "type").unwrap_or_default();
    let down = match kind.as_str() {
        "pointerdown" => true,
        "pointerup" => false,
        _ => return,
    };
    // The hit-tested node (turbo-dom#119): `target` is retargeted out of shadow trees by the
    // dispatch, or cleared after it.
    let Some(target) = get_prop(scope, record, "hitTarget")
        .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
        .or_else(|| {
            get_prop(scope, record, "target")
                .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
        })
    else {
        return;
    };
    let _dom = DomScope::for_object(scope, target);
    let Some(node) = handle_of(scope, target) else {
        return;
    };
    if html_popover::any_auto_showing() {
        let ancestor = topmost_clicked_popover(scope, node);
        if down {
            state(|state| state.popover_pointerdown = ancestor);
        } else {
            let same = state(|state| state.popover_pointerdown.take() == ancestor).unwrap_or(false);
            if same {
                html_popover::hide_until(scope, ancestor);
            }
        }
    }
    let Some(topmost) = state(|state| state.open_dialogs.last().copied()).flatten() else {
        return;
    };
    let ancestor = nearest_clicked_dialog(node, backdrop);
    if down {
        state(|state| state.dialog_pointerdown = ancestor);
        return;
    }
    let same = state(|state| state.dialog_pointerdown.take() == ancestor).unwrap_or(false);
    if !same || ancestor == Some(topmost) {
        return;
    }
    let any = with_tree(|tree| {
        tree.get_attribute_ns(topmost, None, "closedby")
            .is_some_and(|value| value.eq_ignore_ascii_case("any"))
    })
    .unwrap_or(false);
    if any {
        request_close(scope, Watcher::Dialog(topmost), false);
    }
}

// ---- Rendering ----

/// Whether `node` has a box: connected and no flat-tree inclusive ancestor is
/// `display: none` (the native cascade plus the UA `[hidden]` rule).
fn rendered(scope: &mut v8::PinScope, node: Handle) -> bool {
    use turbo_dom_parser::rtdom::cascade::{computed_style_with_policy, get_property_value};
    let policy = css_policy::cascade_policy(scope);
    with_tree(|tree| {
        is_connected(tree, node)
            && flat_ancestors(tree, node)
                .into_iter()
                .filter(|&ancestor| tree.node_type_id(ancestor) == 1)
                .all(|ancestor| {
                    !(tree.namespace_id(ancestor) == 0 && tree.has_attribute(ancestor, "hidden"))
                        && !get_property_value(
                            &computed_style_with_policy(tree, ancestor, &policy),
                            "display",
                        )
                        .eq_ignore_ascii_case("none")
                })
    })
    .unwrap_or(false)
}

fn dispatch(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    // user_activation_gates.js (the only caller; the native is deleted from the global before
    // guest code runs) passes a node: an element brand-checked by its member, the document,
    // or `Native('document', node)`'s result.
    let target =
        v8::Local::<v8::Object>::try_from(args.get(1)).expect("the activation hook passes a node");
    let _dom = DomScope::for_object(scope, target);
    let node = handle_of(scope, target).expect("the activation hook passes a node");
    match args.get(0).to_rust_string_lossy(scope).as_str() {
        "query" => {
            // The JS TRANSIENT / CONSUME / CROSS_ORIGIN / FULLSCREEN constants.
            const QUERIES: [ActivationQuery; 4] = [
                ActivationQuery::Transient,
                ActivationQuery::ConsumeTransient,
                ActivationQuery::CrossOriginFrame,
                ActivationQuery::FullscreenAllowed,
            ];
            let index = args.get(2).uint32_value(scope).unwrap_or(u32::MAX) as usize;
            if let Some(&kind) = QUERIES.get(index) {
                let answer = query(scope, kind);
                rv.set_bool(answer);
            }
        }
        "disabled" => rv.set_bool(html_invokers::disabled_control(node)),
        "picker-opened" => {
            state(|state| state.open_picker = Some(node));
            bump_style_state();
        }
        "rendered" => {
            let rendered = rendered(scope, node);
            rv.set_bool(rendered);
        }
        "active" => rv.set_bool(fully_active()),
        "document" => {
            if let Some(document) = document_object(scope) {
                rv.set(document.into());
            }
        }
        "dispatch" => {
            let event = v8::Local::<v8::Object>::try_from(args.get(2))
                .expect("the activation hook dispatches an Event it constructed");
            dispatch_host_event(scope, event, target);
        }
        "schedule" => {
            if let Ok(callback) = v8::Local::<v8::Function>::try_from(args.get(2)) {
                html_popover::schedule(scope, callback);
            }
        }
        "fullscreen-top" => match fullscreen_top() {
            Some(top) => {
                let top = wrap(scope, top);
                rv.set(top.into());
            }
            None => rv.set(v8::null(scope).into()),
        },
        "fullscreen-push" => {
            let pushed = push_fullscreen(node, args.get(2).is_true());
            rv.set_bool(pushed);
        }
        "fullscreen-pop" => match pop_fullscreen() {
            Some((element, prefixed)) => {
                let element = wrap(scope, element);
                let prefixed = v8::Boolean::new(scope, prefixed);
                let pair = v8::Array::new_with_elements(scope, &[element.into(), prefixed.into()]);
                rv.set(pair.into());
            }
            None => rv.set(v8::null(scope).into()),
        },
        // The last operation the hook sends: "details-task".
        operation => {
            debug_assert_eq!(operation, "details-task");
            // The hook passes the numeric task id it was given.
            let task = args.get(2).number_value(scope).unwrap_or_default() as u64;
            rv.set_bool(take_details_task(node, task));
        }
    }
}

/// The document's fullscreen stack, bottom first (the tree mirrors it for `:fullscreen`).
pub(super) fn fullscreen_elements() -> Vec<Handle> {
    state(|state| state.fullscreen.iter().map(|entry| entry.node).collect()).unwrap_or_default()
}

pub(super) fn install(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    bind_method(scope, global, "__activationNative", dispatch);
    run_js(scope, include_str!("user_activation_gates.js"));
    let key = v8::String::new(scope, "__captureActivationHook").unwrap();
    if let Some(function) = global
        .get(scope, key.into())
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    {
        context_rehydrate::capture::<Hook>(scope, function);
    }
    global.delete(scope, key.into());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Storage collection drops every reference to a reclaimed node and keeps live ones.
    #[test]
    fn sweep_storage_forgets_reclaimed_nodes_only() {
        use turbo_dom_parser::rtdom::tree::CollectionBudget;
        let mut tree = Tree::parse("<body></body>");
        let body = tree.query_selector("body").unwrap();
        let (live, dead) = (tree.create_element("dialog"), tree.create_element("div"));
        tree.append_child(body, live);
        let budget = CollectionBudget {
            max_nodes: 1 << 20,
            max_edges: 1 << 20,
            max_payload_bytes: 1 << 30,
        };
        tree.collect_unreachable(&[], budget).unwrap();
        assert!(tree.is_live(live) && !tree.is_live(dead));
        let mut state = State {
            fullscreen: vec![
                FullscreenEntry {
                    node: dead,
                    prefixed: true,
                },
                FullscreenEntry {
                    node: live,
                    prefixed: false,
                },
            ],
            open_dialogs: vec![dead, live],
            dialog_pointerdown: Some(dead),
            popover_pointerdown: Some(live),
            ..State::default()
        };
        state.details.insert(dead, true);
        state.details.insert(live, false);
        state.details_tasks.insert(dead, (true, 1));
        state.details_tasks.insert(live, (false, 2));
        state.watchers.groups = vec![
            vec![Watcher::Popover(dead)],
            vec![Watcher::Dialog(live), Watcher::Popover(dead)],
        ];
        state.watchers.canceling.insert(Watcher::Popover(dead));
        state.watchers.canceling.insert(Watcher::Dialog(live));
        state.watchers.ids.insert(Watcher::Popover(dead), 1);
        state.watchers.ids.insert(Watcher::Dialog(live), 2);
        state.sweep_storage(&tree);
        let fullscreen = state
            .fullscreen
            .iter()
            .map(|entry| (entry.node, entry.prefixed))
            .collect::<Vec<_>>();
        assert_eq!(fullscreen, [(live, false)]);
        assert_eq!(state.open_dialogs, [live]);
        assert_eq!(
            state.details.into_iter().collect::<Vec<_>>(),
            [(live, false)]
        );
        assert_eq!(
            state.details_tasks.into_iter().collect::<Vec<_>>(),
            [(live, (false, 2))]
        );
        assert!(state.watchers.groups == [vec![Watcher::Dialog(live)]]);
        assert!(state.watchers.canceling.len() == 1);
        assert!(state.watchers.canceling.contains(&Watcher::Dialog(live)));
        assert!(state.watchers.ids.len() == 1);
        assert_eq!(state.watchers.ids.get(&Watcher::Dialog(live)), Some(&2));
        assert_eq!(state.dialog_pointerdown, None);
        assert_eq!(state.popover_pointerdown, Some(live));
    }

    /// Run the committed async probe, draining a FIFO task queue standing in for timers.
    fn run_probe(probe: &str) -> serde_json::Value {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<!doctype html><html><head></head><body></body></html>",
        );
        crate::browser_env::run_js_checked(
            scope,
            "globalThis.__tasks=[];globalThis.setTimeout=callback=>{__tasks.push(callback);return __tasks.length};",
        );
        capture_popover_scheduler(scope);
        let source = format!(
            "Promise.resolve({}).then(JSON.stringify)",
            probe.trim().trim_end_matches(';')
        );
        let source = v8::String::new(scope, &source).unwrap();
        v8::tc_scope!(let scope, scope);
        let promise = v8::Script::compile(scope, source, None)
            .and_then(|script| script.run(scope))
            .and_then(|value| v8::Local::<v8::Promise>::try_from(value).ok())
            .unwrap_or_else(|| {
                panic!(
                    "probe threw: {:?}",
                    scope
                        .exception()
                        .map(|error| error.to_rust_string_lossy(scope))
                )
            });
        let step = v8::String::new(scope, "__tasks.length&&__tasks.shift()()").unwrap();
        let step = v8::Script::compile(scope, step, None).unwrap();
        for _ in 0..100_000 {
            scope.perform_microtask_checkpoint();
            if promise.state() != v8::PromiseState::Pending {
                break;
            }
            step.run(scope);
        }
        let value = promise.result(scope).to_rust_string_lossy(scope);
        assert_eq!(promise.state(), v8::PromiseState::Fulfilled, "{value}");
        reset();
        serde_json::from_str(&value).unwrap()
    }

    /// Measured Chrome behavior this binding does not reproduce, as `path = binding value`:
    /// a/area activation (following the hyperlink) needs navigation, which this engine
    /// does not perform from activation, so fragment links leave location.hash unchanged
    /// (and never focus the indicated part).
    const KNOWN_GAPS: &[&str] = &[
        r#"/synthetic/mouse:wa/sync/hash = """#,
        r#"/synthetic/mouse:wa/sync/active = "BODY""#,
        r#"/synthetic/mouse:wa/hashLater = """#,
        r#"/synthetic/mouse:anchor/sync/hash = """#,
        r#"/synthetic/mouse:anchor/hashLater = """#,
        r#"/synthetic/mouse:aspan/sync/hash = """#,
        r#"/synthetic/mouse:aspan/hashLater = """#,
        r#"/synthetic/mouseNoBubble:wa/sync/hash = """#,
        r#"/synthetic/mouseNoBubble:wa/sync/active = "BODY""#,
        r#"/synthetic/mouseNoBubble:wa/hashLater = """#,
        r#"/synthetic/mouseNoBubble:anchor/sync/hash = """#,
        r#"/synthetic/mouseNoBubble:anchor/hashLater = """#,
        r#"/synthetic/pointer:wa/sync/hash = """#,
        r#"/synthetic/pointer:wa/sync/active = "BODY""#,
        r#"/synthetic/pointer:wa/hashLater = """#,
        r#"/synthetic/pointer:anchor/sync/hash = """#,
        r#"/synthetic/pointer:anchor/hashLater = """#,
        r#"/synthetic/pointer:aspan/sync/hash = """#,
        r#"/synthetic/pointer:aspan/hashLater = """#,
        r#"/synthetic/method:wa/sync/hash = """#,
        r#"/synthetic/method:wa/sync/active = "BODY""#,
        r#"/synthetic/method:wa/hashLater = """#,
        r#"/synthetic/method:anchor/sync/hash = """#,
        r#"/synthetic/method:anchor/hashLater = """#,
        r#"/synthetic/method:aspan/sync/hash = """#,
        r#"/synthetic/method:aspan/hashLater = """#,
    ];

    fn differences(
        path: &str,
        actual: &serde_json::Value,
        expected: &serde_json::Value,
        out: &mut Vec<String>,
    ) {
        match (actual, expected) {
            (serde_json::Value::Object(a), serde_json::Value::Object(e)) => {
                for (key, value) in e {
                    differences(
                        &format!("{path}/{key}"),
                        a.get(key).unwrap_or(&serde_json::Value::Null),
                        value,
                        out,
                    );
                }
                for key in a.keys().filter(|key| !e.contains_key(*key)) {
                    out.push(format!("{path}/{key} (extra)"));
                }
            }
            _ if actual == expected => {}
            _ => out.push(format!("{path} = {actual}")),
        }
    }

    #[test]
    fn activation_gates_match_chrome_without_user_activation() {
        let control: serde_json::Value =
            serde_json::from_str(include_str!("user_activation_gates_chrome156.json")).unwrap();
        assert_eq!(control["browser"], "Chrome/156.0.8078.47");
        let actual = run_probe(include_str!("user_activation_gates_probe.js"));
        let mut found = Vec::new();
        differences("", &actual, &control["result"], &mut found);
        let unexpected = found
            .iter()
            .filter(|line| !KNOWN_GAPS.contains(&line.as_str()))
            .cloned()
            .collect::<Vec<_>>();
        let missing = KNOWN_GAPS
            .iter()
            .filter(|gap| !found.iter().any(|line| line == *gap))
            .collect::<Vec<_>>();
        assert!(
            unexpected.is_empty() && missing.is_empty(),
            "unexpected:\n{}\nresolved gaps:\n{missing:?}",
            unexpected.join("\n")
        );
    }
}
