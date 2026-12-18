//! Native mutation-time fanout and one agent-wide V8 notification microtask.
use super::*;
use std::rc::Rc;
use turbo_dom_parser::rtdom::mutations::{MutationEvent, MutationRecord};

#[derive(Default)]
struct Registry {
    observers: RefCell<Vec<v8::Weak<v8::Object>>>,
    child_lists: RefCell<Vec<Rc<RefCell<child_lists::Accumulator>>>>,
    notification: RefCell<Option<v8::Weak<v8::Function>>>,
    order_key: RefCell<Option<v8::Global<v8::Private>>>,
    next_order: std::cell::Cell<u64>,
}

#[path = "mutation_child_lists.rs"]
mod child_lists;
pub(super) use child_lists::{begin as begin_child_list, ChildListScope};

thread_local! {
    static ENABLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    // Unknown or possibly pending Tree events; false only after a complete claim.
    static MAY_HAVE_EVENTS: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
    #[cfg(test)]
    static FAIL_ORDER_SET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    #[cfg(test)]
    static TERMINATE_ORDER_READ: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static SUPPRESSED: RefCell<HashMap<u64, usize>> = RefCell::new(HashMap::new());
}

pub(super) struct IsolationState {
    enabled: bool,
    may_have_events: bool,
    suppressed: HashMap<u64, usize>,
}
impl Default for IsolationState {
    fn default() -> Self {
        Self {
            enabled: false,
            may_have_events: true,
            suppressed: HashMap::new(),
        }
    }
}
/// Call before every direct mutable Tree operation that can queue records.
/// Mark first so an unwind cannot hide a partially queued batch.
pub(super) fn may_queue_events() {
    let _ = MAY_HAVE_EVENTS.try_with(|value| value.set(true));
}
pub(super) fn isolation_available() -> bool {
    SUPPRESSED.try_with(|_| ()).is_ok() && MAY_HAVE_EVENTS.try_with(|_| ()).is_ok()
}
pub(super) fn take_isolation_state() -> IsolationState {
    IsolationState {
        enabled: ENABLED.with(|value| value.replace(false)),
        may_have_events: MAY_HAVE_EVENTS.with(|value| value.replace(true)),
        suppressed: SUPPRESSED.with(|rows| std::mem::take(&mut *rows.borrow_mut())),
    }
}
pub(super) fn put_isolation_state(state: IsolationState) {
    ENABLED.with(|value| value.set(state.enabled));
    MAY_HAVE_EVENTS.with(|value| value.set(state.may_have_events));
    SUPPRESSED.with(|rows| *rows.borrow_mut() = state.suppressed);
}
pub(super) fn recording() -> bool {
    custom_elements::recording()
        || ENABLED.with(std::cell::Cell::get)
        || script_state::recording()
        || html_media::recording()
        || DOM.with(|state| {
            state
                .borrow()
                .as_ref()
                .is_some_and(|state| !state.shadow_modes.is_empty())
        })
}

pub(super) fn suppressed() -> bool {
    let id = DOM_ID.with(std::cell::Cell::get);
    SUPPRESSED.with(|depths| depths.borrow().get(&id).copied().unwrap_or(0) != 0)
}

struct Suppression(u64);
impl Drop for Suppression {
    fn drop(&mut self) {
        SUPPRESSED.with(|depths| {
            let mut depths = depths.borrow_mut();
            if let Some(depth) = depths.get_mut(&self.0) {
                *depth -= 1;
            }
            depths.retain(|_, depth| *depth != 0);
        });
    }
}

/// DOM compound algorithms queue their explicit semantic record after executing
/// the suppressed primitives. Earlier source removals retain their own records.
pub(super) fn quiet<R>(
    scope: &mut v8::PinScope,
    operation: impl FnOnce(&mut v8::PinScope) -> R,
) -> R {
    if !recording() {
        return operation(scope);
    }
    flush(scope);
    quiet_without_flush(scope, operation)
}

// A trusted consumer run by flush may adopt the destination. Resolve its owner
// after that callback, before selecting the suppression state or native handles.
pub(super) fn quiet_for_node<R>(
    scope: &mut v8::PinScope,
    parent: v8::Local<v8::Object>,
    operation: impl FnOnce(&mut v8::PinScope) -> R,
) -> R {
    flush(scope);
    let _owner = DomScope::for_object(scope, parent);
    quiet_without_flush(scope, operation)
}

fn quiet_without_flush<R>(
    scope: &mut v8::PinScope,
    operation: impl FnOnce(&mut v8::PinScope) -> R,
) -> R {
    if !recording() {
        return operation(scope);
    }
    let id = DOM_ID.with(std::cell::Cell::get);
    SUPPRESSED.with(|depths| *depths.borrow_mut().entry(id).or_default() += 1);
    let _guard = Suppression(id);
    operation(scope)
}

pub(super) fn child_list(
    scope: &mut v8::PinScope,
    parent: Handle,
    added: Vec<Handle>,
    removed: Vec<Handle>,
    previous_sibling: Option<Handle>,
    next_sibling: Option<Handle>,
) {
    let _ = child_list_mode(
        scope,
        parent,
        added,
        removed,
        (previous_sibling, next_sibling),
        true,
        true,
    );
}

pub(super) fn inserted_after_staged(
    scope: &mut v8::PinScope,
    parent: Handle,
    added: Vec<Handle>,
    previous: Option<Handle>,
    next: Option<Handle>,
) {
    let _ = child_list_mode(
        scope,
        parent,
        added,
        Vec::new(),
        (previous, next),
        false,
        true,
    );
}

pub(super) fn consume_staged<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    parent: Handle,
    added: &[v8::Global<v8::Object>],
    removed: &[v8::Global<v8::Object>],
    previous: Option<&v8::Global<v8::Object>>,
    next: Option<&v8::Global<v8::Object>>,
) {
    let Some(consumer) = consumer(scope) else {
        return;
    };
    if added.is_empty() && removed.is_empty() {
        return;
    }
    let mut ancestors = Vec::new();
    let mut current = Some(parent);
    with_tree(|tree| {
        while let Some(node) = current {
            ancestors.push(node);
            current = tree.parent(node);
        }
    });
    let owner = DOM_ID.with(|id| id.get());
    let handles = added
        .iter()
        .filter_map(|node| {
            let node = v8::Local::new(scope, node);
            (dom_id_of(scope, node) == owner)
                .then(|| handle_of(scope, node))
                .flatten()
        })
        .collect();
    let event = MutationEvent {
        record: MutationRecord::ChildList {
            target: parent,
            added: handles,
            removed: Vec::new(),
        },
        inclusive_ancestors: ancestors,
        previous_sibling: None,
        next_sibling: None,
        attribute_namespace: None,
    };
    let event = payload(scope, &event);
    for (name, objects) in [("added", added), ("removed", removed)] {
        let values = objects
            .iter()
            .map(|node| v8::Local::new(scope, node).into())
            .collect::<Vec<_>>();
        let values = v8::Array::new_with_elements(scope, &values);
        set_prop(scope, event, name, values.into());
        set_prop(
            scope,
            event,
            if name == "added" {
                "addedNodes"
            } else {
                "removedNodes"
            },
            values.into(),
        );
    }
    for (name, node) in [("previousSibling", previous), ("nextSibling", next)] {
        let value = node
            .map(|node| v8::Local::new(scope, node).into())
            .unwrap_or_else(|| v8::null(scope).into());
        set_prop(scope, event, name, value);
    }
    consume(scope, consumer, event);
}

pub(super) fn staged_child_list<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    parent: Handle,
    removed: Handle,
    previous: Option<Handle>,
    next: Option<Handle>,
) -> Option<v8::Local<'s, v8::Object>> {
    child_list_mode(
        scope,
        parent,
        Vec::new(),
        vec![removed],
        (previous, next),
        false,
        true,
    )
}

/// Physical effects after RemoveChildren already announced its original snapshot.
pub(super) fn removed_after_will_remove<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    parent: Handle,
    removed: Handle,
    previous: Option<Handle>,
    next: Option<Handle>,
) -> Option<v8::Local<'s, v8::Object>> {
    child_list_mode(
        scope,
        parent,
        Vec::new(),
        vec![removed],
        (previous, next),
        false,
        false,
    )
}

/// Blink's WillRemoveChildren observes the original children before focus events,
/// independently of the physical removals that remain possible afterward.
pub(super) fn will_remove_child(
    scope: &mut v8::PinScope,
    parent: Handle,
    removed: Handle,
    previous: Option<Handle>,
    next: Option<Handle>,
) {
    let event = child_list_event(parent, Vec::new(), vec![removed], (previous, next));
    let event = payload(scope, &event);
    child_lists::route(scope, event);
}

fn child_list_event(
    parent: Handle,
    added: Vec<Handle>,
    removed: Vec<Handle>,
    siblings: (Option<Handle>, Option<Handle>),
) -> MutationEvent {
    let ancestors = with_tree(|tree| {
        let mut ancestors = Vec::new();
        let mut node = Some(parent);
        while let Some(handle) = node {
            ancestors.push(handle);
            node = tree.parent(handle);
        }
        ancestors
    })
    .unwrap_or_default();
    MutationEvent {
        record: MutationRecord::ChildList {
            target: parent,
            added,
            removed,
        },
        inclusive_ancestors: ancestors,
        previous_sibling: siblings.0,
        next_sibling: siblings.1,
        attribute_namespace: None,
    }
}

fn child_list_mode<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    parent: Handle,
    added: Vec<Handle>,
    removed: Vec<Handle>,
    siblings: (Option<Handle>, Option<Handle>),
    notify_consumer: bool,
    notify_observers: bool,
) -> Option<v8::Local<'s, v8::Object>> {
    if !recording() || added.is_empty() && removed.is_empty() {
        return None;
    }
    let event = child_list_event(parent, added, removed, siblings);
    let observers = scope
        .get_slot::<Rc<Registry>>()
        .cloned()
        .map(|registry| {
            registry
                .observers
                .borrow()
                .iter()
                .filter_map(|weak| weak.to_local(scope))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let native_event = event;
    shadow_slots::mutation(scope, &native_event);
    html_media::mutation(&native_event);
    let consumer = consumer(scope);
    let reactions = custom_elements::reactions_active(scope);
    let skip = consumer.is_none()
        && !reactions
        && no_child_list_accumulator(scope)
        && only_smil_observers(scope, &observers)
        && smil_event_is_inert(&native_event);
    let projected = if !skip && (!observers.is_empty() || reactions || consumer.is_some()) {
        #[cfg(test)]
        PAYLOADS_BUILT.with(|built| built.set(built.get() + 1));
        let event = payload(scope, &native_event);
        custom_elements::mutation(scope, event);
        let routed = !notify_observers || child_lists::route(scope, event);
        for observer in observers.into_iter().filter(|_| !routed) {
            if let Some(queue) = function(scope, observer, "queue") {
                let receiver = v8::undefined(scope);
                queue.call(scope, receiver.into(), &[event.into()]);
            }
        }
        if notify_consumer {
            if let Some(consumer) = consumer {
                consume(scope, consumer, event);
            }
        }
        Some(event)
    } else {
        None
    };
    script_state::inactive_mutation(&native_event);
    projected
}

fn key<'s>(scope: &mut v8::PinScope<'s, '_>, name: &str) -> v8::Local<'s, v8::Private> {
    let name = v8::String::new(scope, &format!("turbo.mutations.{name}")).unwrap();
    v8::Private::for_api(scope, Some(name))
}

fn function<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    observer: v8::Local<v8::Object>,
    name: &str,
) -> Option<v8::Local<'s, v8::Function>> {
    let key = key(scope, name);
    observer
        .get_private(scope, key)
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
}

fn registry(scope: &mut v8::PinScope) -> Rc<Registry> {
    scope
        .get_slot::<Rc<Registry>>()
        .cloned()
        .unwrap_or_else(|| {
            let registry = Rc::new(Registry::default());
            scope.set_slot(registry.clone());
            registry
        })
}

#[cfg(test)]
pub(super) fn live_observer_count(scope: &mut v8::PinScope) -> usize {
    scope
        .get_slot::<Rc<Registry>>()
        .cloned()
        .map_or(0, |registry| {
            registry
                .observers
                .borrow()
                .iter()
                .filter(|weak| weak.to_local(scope).is_some())
                .count()
        })
}

/// Restore private observer registrations after a snapshotted document's tree is replaced.
/// The document wrapper and its V8-private anchors survive; isolate slots and the new
/// tree's recording flag do not. This does not call JavaScript or deliver records.
pub(super) fn restore_after_tree_attach(scope: &mut v8::PinScope, document: v8::Local<v8::Object>) {
    let private = key(scope, "registrations");
    let Some(rows) = document
        .get_private(scope, private)
        .and_then(|value| v8::Local::<v8::Array>::try_from(value).ok())
    else {
        return;
    };
    if rows.length() == 0 {
        return;
    }
    let registry = registry(scope);
    let mut added = false;
    for index in 0..rows.length() {
        let Some(observer) = rows
            .get_index(scope, index)
            .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
        else {
            continue;
        };
        if function(scope, observer, "queue").is_none() {
            continue;
        }
        let exists = registry
            .observers
            .borrow()
            .iter()
            .filter_map(|weak| weak.to_local(scope))
            .any(|existing| existing.strict_equals(observer.into()));
        if !exists {
            registry
                .observers
                .borrow_mut()
                .push(v8::Weak::new(scope, observer));
        }
        added = true;
    }
    if added {
        ENABLED.with(|enabled| enabled.set(true));
        with_tree_mut(Tree::start_recording);
    }
}

/// Trusted embedder registration. The owning Document retains its callback;
/// there is no guest setter or isolate-wide strong realm root.
pub fn install_mutation_consumer(
    scope: &mut v8::PinScope,
    document: v8::Local<v8::Object>,
    callback: v8::Local<v8::Function>,
) -> bool {
    let _owner = DomScope::for_object(scope, document);
    let Some(handle) = handle_of(scope, document) else {
        return false;
    };
    if with_tree(|tree| tree.node_type_id(handle)) != Some(9) {
        return false;
    }
    if !DOM.with(|dom| {
        dom.borrow()
            .as_ref()
            .is_some_and(|state| state.browsing_context)
    }) {
        return false;
    }
    let context = document
        .get_creation_context(scope)
        .expect("document wrappers have a creation context");
    if callback.get_creation_context(scope) != Some(context) {
        return false;
    }
    let private = key(scope, "consumer");
    let registered = document
        .set_private(scope, private, callback.into())
        .unwrap_or(false);
    if registered {
        ENABLED.with(|enabled| enabled.set(true));
        registry(scope);
        with_tree_mut(Tree::start_recording);
    }
    registered
}

pub fn remove_mutation_consumer(scope: &mut v8::PinScope, document: v8::Local<v8::Object>) {
    let private = key(scope, "consumer");
    document.delete_private(scope, private);
}

/// The current document's trusted consumer (`install_mutation_consumer`), if one is
/// installed and its document wrapper is alive.
fn consumer<'s>(scope: &mut v8::PinScope<'s, '_>) -> Option<v8::Local<'s, v8::Function>> {
    let root = with_tree(Tree::root)?;
    let graph = DOM.with(|dom| dom.borrow().as_ref()?.ownership.clone())?;
    let document = {
        let graph = graph.borrow();
        if !graph.context_alive() || graph.cached() == 0 {
            return None;
        }
        graph.lookup(scope, root.raw())
    }?;
    function(scope, document, "consumer")
}

fn consume(
    scope: &mut v8::PinScope,
    consumer: v8::Local<v8::Function>,
    event: v8::Local<v8::Object>,
) {
    let Some(context) = consumer.get_creation_context(scope) else {
        return;
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    let receiver = v8::undefined(scope);
    consumer.call(scope, receiver.into(), &[event.into()]);
}

#[cfg(test)]
pub(super) fn fail_next_order_set() {
    FAIL_ORDER_SET.with(|flag| flag.set(true));
}
#[cfg(test)]
pub(super) fn terminate_next_order_read() {
    TERMINATE_ORDER_READ.with(|flag| flag.set(true));
}

#[cfg(test)]
pub(super) fn simulate_order_key_loss(scope: &mut v8::PinScope) {
    registry(scope).order_key.borrow_mut().take();
}

// The key belongs only to this live isolate registry. Restored observers have no
// value under a fresh key, so ambiguous snapshot batches retain their old order.
// Registration receives the ordinary `this` from the engine constructor, and the
// pending array holds only those engine-registered objects. V8 private access does
// not consult their prototypes or guest accessors.
fn assign_order(scope: &mut v8::PinScope, observer: v8::Local<v8::Object>) {
    if scope.is_execution_terminating() {
        return;
    }
    let registry = registry(scope);
    let order = registry.next_order.get();
    let Some(next) = order.checked_add(1) else {
        return;
    };
    registry.next_order.set(next);
    let existing = registry
        .order_key
        .borrow()
        .as_ref()
        .map(|key| v8::Local::new(scope, key));
    let private = if let Some(key) = existing {
        key
    } else {
        let key = v8::Private::new(scope, None);
        *registry.order_key.borrow_mut() = Some(v8::Global::new(scope, key));
        key
    };
    let value = v8::BigInt::new_from_u64(scope, order);
    #[cfg(test)]
    if FAIL_ORDER_SET.with(|flag| flag.replace(false)) {
        return;
    }
    let _ = observer.set_private(scope, private, value.into());
}

fn deliver(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, _rv: v8::ReturnValue) {
    registry(scope).notification.borrow_mut().take();
    let Some(pending) = template_data::of_call(scope, &args)
        .and_then(|data| v8::Local::<v8::Array>::try_from(data).ok())
    else {
        return;
    };
    let private = key(scope, "signal-slots");
    let slots = pending
        .get_private(scope, private)
        .and_then(|value| v8::Local::<v8::Array>::try_from(value).ok());
    let count = pending.length();
    let slot_count = slots.map_or(0, |slots| slots.length());
    if scope.is_execution_terminating() {
        return;
    }
    let registry = registry(scope);
    let key = registry
        .order_key
        .borrow()
        .as_ref()
        .map(|key| v8::Local::new(scope, key));
    let mut ordered = Vec::with_capacity(count as usize);
    let mut proven = key.is_some();
    for index in 0..count {
        if scope.is_execution_terminating() {
            return;
        }
        let Some(observer) = pending
            .get_index(scope, index)
            .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
        else {
            if scope.is_execution_terminating() {
                return;
            }
            continue;
        };
        #[cfg(test)]
        if TERMINATE_ORDER_READ.with(|flag| flag.replace(false)) {
            scope.terminate_execution();
        }
        if scope.is_execution_terminating() {
            return;
        }
        let order = key
            .and_then(|key| observer.get_private(scope, key))
            .and_then(|value| v8::Local::<v8::BigInt>::try_from(value).ok())
            .and_then(|value| {
                let (order, lossless) = value.u64_value();
                lossless.then_some(order)
            });
        if scope.is_execution_terminating() {
            return;
        }
        if order.is_none() {
            proven = false;
        }
        ordered.push((order.unwrap_or(0), observer));
    }
    if proven {
        ordered.sort_by_key(|(order, _)| *order);
    }
    for (_, observer) in ordered {
        if scope.is_execution_terminating() {
            return;
        }
        let Some(notify) = function(scope, observer, "notify") else {
            continue;
        };
        v8::tc_scope!(let catch, scope);
        catch.set_verbose(true);
        let receiver = v8::undefined(catch);
        notify.call(catch, receiver.into(), &[]);
        if catch.is_execution_terminating() {
            return;
        }
    }
    if let Some(slots) = slots {
        for index in 0..slot_count {
            let Some(slot) = slots
                .get_index(scope, index)
                .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
            else {
                continue;
            };
            v8::tc_scope!(let catch, scope);
            catch.set_verbose(true);
            shadow_slots::fire(catch, slot);
            if catch.is_execution_terminating() {
                return;
            }
        }
    }
}
fn notification<'s>(scope: &mut v8::PinScope<'s, '_>) -> Option<v8::Local<'s, v8::Array>> {
    let registry = registry(scope);
    let private = key(scope, "pending");
    if let Some(current) = registry
        .notification
        .borrow()
        .as_ref()
        .and_then(|weak| weak.to_local(scope))
    {
        if let Some(pending) = current
            .get_private(scope, private)
            .and_then(|value| v8::Local::<v8::Array>::try_from(value).ok())
        {
            return Some(pending);
        }
    }
    let pending = v8::Array::new(scope, 0);
    // Not a context object as template data: a snapshot's startup part would copy it
    // (turbo-dom#249).
    let data = template_data::key(scope, pending.into())?;
    let notification = v8::Function::builder(ext!(FunctionCallback, deliver))
        .data(data)
        .build(scope)?;
    notification.set_private(scope, private, pending.into());
    *registry.notification.borrow_mut() = Some(v8::Weak::new(scope, notification));
    scope.enqueue_microtask(notification);
    Some(pending)
}
fn append_unique(
    scope: &mut v8::PinScope,
    pending: v8::Local<v8::Array>,
    object: v8::Local<v8::Object>,
) {
    for index in 0..pending.length() {
        if pending
            .get_index(scope, index)
            .is_some_and(|value| value.strict_equals(object.into()))
        {
            return;
        }
    }
    // invariant: engine-built name, far below V8's string length limit
    let index = v8::String::new(scope, &pending.length().to_string()).unwrap();
    pending.create_data_property(scope, index.into(), object.into());
}
fn schedule(scope: &mut v8::PinScope, observer: v8::Local<v8::Object>) {
    if let Some(pending) = notification(scope) {
        append_unique(scope, pending, observer);
    }
}
pub(super) fn signal_slot(scope: &mut v8::PinScope, slot: v8::Local<v8::Object>) {
    let Some(pending) = notification(scope) else {
        return;
    };
    let private = key(scope, "signal-slots");
    let slots = pending
        .get_private(scope, private)
        .and_then(|value| v8::Local::<v8::Array>::try_from(value).ok())
        .unwrap_or_else(|| {
            let slots = v8::Array::new(scope, 0);
            pending.set_private(scope, private, slots.into());
            slots
        });
    append_unique(scope, slots, slot);
}

fn anchor(
    scope: &mut v8::PinScope,
    observer: v8::Local<v8::Object>,
    target: v8::Local<v8::Object>,
    add: bool,
) {
    let private = key(scope, "registrations");
    let previous = target
        .get_private(scope, private)
        .and_then(|value| v8::Local::<v8::Array>::try_from(value).ok());
    let mut rows = Vec::new();
    let mut found = false;
    if let Some(previous) = previous {
        for index in 0..previous.length() {
            if let Some(value) = previous.get_index(scope, index) {
                if value.strict_equals(observer.into()) {
                    found = true;
                    if !add {
                        continue;
                    }
                }
                rows.push(value);
            }
        }
    }
    if add && !found {
        rows.push(observer.into());
    }
    let next = v8::Array::new_with_elements(scope, &rows);
    target.set_private(scope, private, next.into());
}

fn native<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    let operation = args.get(0).to_rust_string_lossy(scope);
    if operation == "flush" {
        flush(scope);
        return;
    }
    // mutation_observers.js passes an observer, record target or node here.
    let object = v8::Local::<v8::Object>::try_from(args.get(1)).expect("an object");
    match operation.as_str() {
        "register" => {
            assign_order(scope, object);
            if scope.is_execution_terminating() {
                return;
            }
            for (name, index) in [
                ("queue", 2),
                ("notify", 3),
                ("captureChildList", 4),
                ("transients", 5),
            ] {
                let private = key(scope, name);
                object.set_private(scope, private, args.get(index));
            }
            registry(scope)
                .observers
                .borrow_mut()
                .push(v8::Weak::new(scope, object));
        }
        "smil" => {
            let private = key(scope, "smil-observer");
            let yes = v8::Boolean::new(scope, true);
            object.set_private(scope, private, yes.into());
        }
        "record" => {
            collection_records::set(scope, object, args.get(2));
        }
        "recordTree" => {
            ENABLED.with(|enabled| enabled.set(true));
            let _owner = DomScope::for_object(scope, object);
            with_tree_mut(Tree::start_recording);
        }
        "anchor" => {
            if let Ok(target) = v8::Local::<v8::Object>::try_from(args.get(2)) {
                anchor(scope, object, target, args.get(3).is_true());
            }
        }
        // "schedule", the last operation mutation_observers.js names.
        _ => schedule(scope, object),
    }
}

fn nodes<'s>(scope: &mut v8::PinScope<'s, '_>, handles: &[Handle]) -> v8::Local<'s, v8::Array> {
    let values = handles
        .iter()
        .map(|handle| wrap(scope, *handle).into())
        .collect::<Vec<_>>();
    v8::Array::new_with_elements(scope, &values)
}

fn payload<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    event: &MutationEvent,
) -> v8::Local<'s, v8::Object> {
    let object = v8::Object::new(scope);
    let null = v8::null(scope);
    object.set_prototype(scope, null.into());
    let kind = match event.record {
        MutationRecord::ChildList { .. } => "childList",
        MutationRecord::Attributes { .. } => "attributes",
        MutationRecord::CharacterData { .. } => "characterData",
    };
    // invariant: engine-built name, far below V8's string length limit
    let kind = v8::String::new(scope, kind).unwrap();
    set_prop(scope, object, "type", kind.into());
    let target = wrap(scope, event.record.target());
    set_prop(scope, object, "target", target.into());
    for (name, handles) in [
        ("ancestors", event.inclusive_ancestors.as_slice()),
        ("added", event.record.added()),
        ("removed", event.record.removed()),
    ] {
        let values = nodes(scope, handles);
        set_prop(scope, object, name, values.into());
        if name == "added" {
            set_prop(scope, object, "addedNodes", values.into());
        }
        if name == "removed" {
            set_prop(scope, object, "removedNodes", values.into());
        }
    }
    let candidates = script_state::candidates(event);
    let candidates = nodes(scope, &candidates);
    set_prop(scope, object, "scriptCandidates", candidates.into());
    for (name, handle) in [
        ("previousSibling", event.previous_sibling),
        ("nextSibling", event.next_sibling),
    ] {
        let value = handle.map_or_else(|| null.into(), |handle| wrap(scope, handle).into());
        set_prop(scope, object, name, value);
    }
    for (name, value) in [
        ("attributeName", event.record.attribute_name()),
        ("attributeNamespace", event.attribute_namespace.as_deref()),
        ("oldValue", event.record.old_value()),
    ] {
        let value = value.map_or_else(
            || null.into(),
            // turbo-dom#183: fails only past V8's string length limit
            |value| super::utf8_string(scope, value).into(),
        );
        set_prop(scope, object, name, value);
    }
    object
}

/// Is another (not current) document recording mutations? After a DOM call returns, the
/// current document is the caller's; an independently installed document's events must still
/// be delivered before the call returns (turbo-dom#54).
fn other_document_recording() -> bool {
    OTHER_DOMS.with(|doms| {
        doms.borrow().values().any(|saved| {
            saved.dom.as_ref().is_some_and(|dom| {
                dom.custom_elements_active
                    || !dom.scripts.is_empty()
                    || !dom.shadow_modes.is_empty()
            })
        })
    })
}

#[cfg(test)]
thread_local! {
    static PAYLOADS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Record objects `flush` has built on this thread (the perf gate in `perf_gates_tests`).
#[cfg(test)]
pub(super) fn payloads_built() -> usize {
    PAYLOADS_BUILT.with(std::cell::Cell::get)
}

type MutationBatch = (u64, Vec<turbo_dom_parser::rtdom::tree::Utf16MutationEvent>);
#[derive(Default)]
struct ClaimedMutations {
    batches: Vec<MutationBatch>,
    #[cfg(all(test, feature = "host-internals"))]
    visits: Vec<(u64, bool)>,
}
impl ClaimedMutations {
    fn push(&mut self, id: u64, events: Vec<turbo_dom_parser::rtdom::tree::Utf16MutationEvent>) {
        #[cfg(all(test, feature = "host-internals"))]
        self.visits.push((id, events.is_empty()));
        if !events.is_empty() {
            self.batches.push((id, events));
        }
    }
}

// This phase only drains owned Tree data: no V8, consumer or document swap.
// Claim every batch before any consumer can reenter, preserving this pass's
// HashMap iteration order and visiting the current document last. Map order
// across separate calls is deliberately not a delivery-order guarantee.
fn claim_mutation_batches() -> ClaimedMutations {
    let mut claimed = ClaimedMutations::default();
    OTHER_DOMS.with(|doms| {
        for (&id, saved) in doms.borrow_mut().iter_mut() {
            let events = saved
                .dom
                .as_mut()
                .map(|state| state.tree.take_mutation_events_utf16())
                .unwrap_or_default();
            claimed.push(id, events);
        }
    });
    let current = DOM_ID.with(std::cell::Cell::get);
    let events = DOM
        .with(|dom| {
            dom.borrow_mut()
                .as_mut()
                .map(|state| state.tree.take_mutation_events_utf16())
        })
        .unwrap_or_default();
    claimed.push(current, events);
    claimed
}

#[cfg(all(test, feature = "host-internals"))]
fn note_claimed_mutations(scope: &v8::Isolate, claimed: &ClaimedMutations) {
    super::sampler_diagnostics::slots(scope, claimed.visits.len());
    let current = DOM_ID.with(std::cell::Cell::get);
    for &(id, empty) in &claimed.visits {
        super::sampler_diagnostics::document(scope, empty, id != current);
    }
}

/// Deliver every document's pending mutation events. The native consumers (slot assignment,
/// script preparation) see each event; the record object the JS consumers (observers, custom
/// element reactions, the trusted document consumer) read is built only when one of them is
/// present, so a recording page without observers pays no V8 allocation per mutation
/// (turbo-dom 0.7.0 perf item 6).
pub(super) fn flush(scope: &mut v8::PinScope) {
    #[cfg(all(test, feature = "host-internals"))]
    super::sampler_diagnostics::flush(scope);
    form_checked_state::owner_changes();
    if !recording() && !other_document_recording() || scope.is_execution_terminating() {
        return;
    }
    if !MAY_HAVE_EVENTS.with(std::cell::Cell::get) {
        return;
    }
    #[cfg(all(test, feature = "host-internals"))]
    let claim_phase = super::sampler_diagnostics::claim_phase(scope);
    let claimed = claim_mutation_batches();
    // Claim runs no guest code. Later reentrant mutations set this bit again.
    MAY_HAVE_EVENTS.with(|value| value.set(false));
    #[cfg(all(test, feature = "host-internals"))]
    {
        drop(claim_phase);
        note_claimed_mutations(scope, &claimed);
    }
    let batches = claimed.batches;
    if batches.is_empty() {
        return;
    }
    let observers = scope
        .get_slot::<Rc<Registry>>()
        .cloned()
        .map(|registry| {
            let mut observers = registry.observers.borrow_mut();
            observers.retain(|observer| !observer.is_empty());
            observers
                .iter()
                .filter_map(|weak| weak.to_local(scope))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    for (id, events) in batches {
        let _owner = DomScope::enter(id);
        for native_event in events {
            shadow_slots::mutation(scope, &native_event.event);
            html_media::mutation(&native_event.event);
            let consumer = consumer(scope);
            let reactions = custom_elements::reactions_active(scope);
            let skip = consumer.is_none()
                && !reactions
                && no_child_list_accumulator(scope)
                && only_smil_observers(scope, &observers)
                && smil_event_is_inert(&native_event.event);
            if !skip && (!observers.is_empty() || reactions || consumer.is_some()) {
                deliver_event(scope, &native_event, &observers, consumer);
            }
            script_state::inactive_mutation(&native_event.event);
        }
    }
}

// Only the internal SMIL observer can take this fast path. Unknown/stale state,
// removals, shadow trees and non-leaf insertions retain ordinary delivery.
fn no_child_list_accumulator(scope: &v8::PinScope) -> bool {
    scope
        .get_slot::<Rc<Registry>>()
        .is_none_or(|registry| registry.child_lists.borrow().is_empty())
}

fn only_smil_observers(scope: &mut v8::PinScope, observers: &[v8::Local<v8::Object>]) -> bool {
    if observers.is_empty() {
        return false;
    }
    let private = key(scope, "smil-observer");
    observers.iter().all(|observer| {
        observer
            .get_private(scope, private)
            .is_some_and(|value| value.is_true())
    })
}

fn smil_event_is_inert(event: &MutationEvent) -> bool {
    with_tree(|tree| match &event.record {
        MutationRecord::Attributes { target, .. } => {
            tree.is_live(*target)
                && !(tree.namespace_id(*target) == 1 && tree.local_name(*target) == Some("animate"))
        }
        MutationRecord::CharacterData { .. } => true,
        MutationRecord::ChildList {
            target,
            added,
            removed,
        } => {
            if !removed.is_empty() || added.len() != 1 || !tree.is_live(*target) {
                return false;
            }
            let child = added[0];
            if !tree.is_live(child)
                || tree.node_type_id(child) != 1
                || tree.parent(child) != Some(*target)
                || tree.namespace_id(child) == 1
                || tree.first_child(child).is_some()
                || tree.shadow_root(child).is_some()
                || event.inclusive_ancestors.len() > 512
            {
                return false;
            }
            let mut cursor = Some(*target);
            for &ancestor in &event.inclusive_ancestors {
                if cursor != Some(ancestor)
                    || !tree.is_live(ancestor)
                    || tree.is_shadow_root(ancestor)
                    || (tree.node_type_id(ancestor) == 1 && tree.namespace_id(ancestor) == 1)
                {
                    return false;
                }
                cursor = tree.parent(ancestor);
            }
            cursor.is_none()
                && event
                    .inclusive_ancestors
                    .last()
                    .is_some_and(|last| tree.node_type_id(*last) == 9)
        }
    })
    .unwrap_or(false)
}

/// Build one event's record object and hand it to the JS consumers.
fn deliver_event(
    scope: &mut v8::PinScope,
    native_event: &turbo_dom_parser::rtdom::tree::Utf16MutationEvent,
    observers: &[v8::Local<v8::Object>],
    consumer: Option<v8::Local<v8::Function>>,
) {
    #[cfg(test)]
    PAYLOADS_BUILT.with(|built| built.set(built.get() + 1));
    let event = payload(scope, &native_event.event);
    for (name, units) in [
        ("oldValue", &native_event.old_value),
        ("attributeName", &native_event.attribute_name),
        ("attributeNamespace", &native_event.attribute_namespace),
    ] {
        let value = match units {
            Some(units) => unit_string(scope, units).into(),
            None => v8::null(scope).into(),
        };
        set_prop(scope, event, name, value);
    }
    custom_elements::mutation(scope, event);
    let routed = child_lists::route(scope, event);
    for observer in observers.iter().filter(|_| !routed) {
        if let Some(queue) = function(scope, *observer, "queue") {
            let receiver = v8::undefined(scope);
            queue.call(scope, receiver.into(), &[event.into()]);
        }
    }
    if let Some(consumer) = consumer {
        consume(scope, consumer, event);
    }
}

pub(super) fn install(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    bind_method(scope, global, "__mutationObserverNative", native);
    run_js(scope, include_str!("mutation_observers.js"));
}

pub(super) fn clear(isolate: &mut v8::Isolate) {
    isolate.remove_slot::<Rc<Registry>>();
    let _ = ENABLED.try_with(|enabled| enabled.set(false));
    let _ = SUPPRESSED.try_with(|depths| depths.borrow_mut().clear());
}
