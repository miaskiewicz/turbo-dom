//! Destination-scoped child-list accumulation across removal lifecycle callbacks.
use super::*;

type Node = v8::Global<v8::Object>;

pub(super) struct Accumulator {
    target: Node,
    depth: usize,
    recipients: Vec<v8::Global<v8::Function>>,
    pending: Option<Pending>,
}
struct Pending {
    event: Node,
    added: Vec<Node>,
    removed: Vec<Node>,
    previous: Option<Node>,
    next: Option<Node>,
    last_added: Option<Node>,
}

pub(crate) struct ChildListScope {
    registry: Rc<Registry>,
    accumulator: Rc<RefCell<Accumulator>>,
    finished: bool,
}
impl ChildListScope {
    pub(crate) fn finish(mut self, scope: &mut v8::PinScope) {
        let pending = {
            let mut accumulator = self.accumulator.borrow_mut();
            accumulator.depth -= 1;
            (accumulator.depth == 0)
                .then(|| accumulator.pending.take())
                .flatten()
        };
        self.finished = true;
        self.remove_if_finished();
        if !scope.is_execution_terminating() {
            if let Some(pending) = pending {
                emit(scope, &self.accumulator, pending);
            }
        }
    }
    fn remove_if_finished(&self) {
        if self.accumulator.borrow().depth == 0 {
            self.registry
                .child_lists
                .borrow_mut()
                .retain(|entry| !Rc::ptr_eq(entry, &self.accumulator));
        }
    }
}
impl Drop for ChildListScope {
    fn drop(&mut self) {
        if !self.finished {
            self.accumulator.borrow_mut().depth -= 1;
            self.remove_if_finished();
        }
    }
}

pub(crate) fn begin(scope: &mut v8::PinScope, target: v8::Local<v8::Object>) -> ChildListScope {
    let registry = registry(scope);
    let existing = registry
        .child_lists
        .borrow()
        .iter()
        .find(|entry| v8::Local::new(scope, &entry.borrow().target) == target)
        .cloned();
    let accumulator = existing.unwrap_or_else(|| {
        let handle = handle_of(scope, target).expect("native destination");
        let ancestors = with_tree(|tree| {
            let mut rows = Vec::new();
            let mut node = Some(handle);
            while let Some(current) = node {
                rows.push(current);
                node = tree.parent(current);
            }
            rows
        })
        .unwrap_or_default();
        let event = MutationEvent {
            record: MutationRecord::ChildList {
                target: handle,
                added: Vec::new(),
                removed: Vec::new(),
            },
            inclusive_ancestors: ancestors,
            previous_sibling: None,
            next_sibling: None,
            attribute_namespace: None,
        };
        let event = payload(scope, &event);
        let observers = registry
            .observers
            .borrow()
            .iter()
            .filter_map(|weak| weak.to_local(scope))
            .collect::<Vec<_>>();
        let mut recipients = Vec::new();
        for observer in observers {
            if let Some(capture) = function(scope, observer, "captureChildList") {
                let receiver = v8::undefined(scope);
                if let Some(callback) = capture
                    .call(scope, receiver.into(), &[event.into()])
                    .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
                {
                    recipients.push(v8::Global::new(scope, callback));
                }
            }
        }
        let accumulator = Rc::new(RefCell::new(Accumulator {
            target: v8::Global::new(scope, target),
            depth: 0,
            recipients,
            pending: None,
        }));
        // Stable Chrome suppresses observers first registered during this
        // in-flight replacement even when the initial recipient cohort is empty.
        registry.child_lists.borrow_mut().push(accumulator.clone());
        accumulator
    });
    accumulator.borrow_mut().depth += 1;
    ChildListScope {
        registry,
        accumulator,
        finished: false,
    }
}

fn object<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    event: v8::Local<'s, v8::Object>,
    name: &str,
) -> Option<v8::Local<'s, v8::Object>> {
    let key = v8::String::new(scope, name).unwrap();
    event
        .get(scope, key.into())
        .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
}
fn objects<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    event: v8::Local<'s, v8::Object>,
    name: &str,
) -> Vec<Node> {
    let array = object(scope, event, name)
        .and_then(|value| v8::Local::<v8::Array>::try_from(value).ok())
        .expect("native child list");
    (0..array.length())
        .map(|index| {
            let node = array
                .get_index(scope, index)
                .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
                .expect("native child");
            v8::Global::new(scope, node)
        })
        .collect()
}
fn same(scope: &mut v8::PinScope, left: Option<&Node>, right: Option<&Node>) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(left), Some(right)) => v8::Local::new(scope, left) == v8::Local::new(scope, right),
        _ => false,
    }
}

pub(super) fn route<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    event: v8::Local<'s, v8::Object>,
) -> bool {
    let Some(registry) = scope.get_slot::<Rc<Registry>>().cloned() else {
        return false;
    };
    if registry.child_lists.borrow().is_empty() {
        return false;
    }
    let kind = v8::String::new(scope, "type").unwrap();
    if event
        .get(scope, kind.into())
        .is_none_or(|value| value.to_rust_string_lossy(scope) != "childList")
    {
        return false;
    }
    let Some(target) = object(scope, event, "target") else {
        return false;
    };
    let Some(added) = object(scope, event, "added") else {
        return false;
    };
    if !added.is_array() {
        return false;
    }
    let accumulator = registry
        .child_lists
        .borrow()
        .iter()
        .find(|entry| v8::Local::new(scope, &entry.borrow().target) == target)
        .cloned();
    let Some(accumulator) = accumulator else {
        return false;
    };
    let removed = objects(scope, event, "removed");
    if !removed.is_empty() {
        let observers = registry
            .observers
            .borrow()
            .iter()
            .filter_map(|weak| weak.to_local(scope))
            .collect::<Vec<_>>();
        for observer in observers {
            if let Some(transients) = function(scope, observer, "transients") {
                let receiver = v8::undefined(scope);
                transients.call(scope, receiver.into(), &[event.into()]);
            }
        }
    }
    let added = objects(scope, event, "added");
    let previous = object(scope, event, "previousSibling").map(|node| v8::Global::new(scope, node));
    let next = object(scope, event, "nextSibling").map(|node| v8::Global::new(scope, node));
    for (index, node) in removed.iter().enumerate() {
        let next = removed.get(index + 1).or(next.as_ref());
        accumulate(
            scope,
            &accumulator,
            event,
            node,
            previous.as_ref(),
            next,
            false,
        );
    }
    for (index, node) in added.iter().enumerate() {
        let previous = index
            .checked_sub(1)
            .and_then(|index| added.get(index))
            .or(previous.as_ref());
        accumulate(
            scope,
            &accumulator,
            event,
            node,
            previous,
            next.as_ref(),
            true,
        );
    }
    true
}

fn accumulate(
    scope: &mut v8::PinScope,
    accumulator: &Rc<RefCell<Accumulator>>,
    event: v8::Local<v8::Object>,
    node: &Node,
    previous: Option<&Node>,
    next: Option<&Node>,
    adding: bool,
) {
    let flush = accumulator
        .borrow()
        .pending
        .as_ref()
        .is_some_and(|pending| {
            if adding {
                !same(scope, pending.last_added.as_ref(), previous)
                    || !same(scope, pending.next.as_ref(), next)
            } else {
                !pending.added.is_empty() || !same(scope, pending.next.as_ref(), Some(node))
            }
        });
    if flush {
        let pending = accumulator.borrow_mut().pending.take().unwrap();
        emit(scope, accumulator, pending);
    }
    let mut accumulator = accumulator.borrow_mut();
    let pending = accumulator.pending.get_or_insert_with(|| Pending {
        event: copied_event(scope, event),
        added: Vec::new(),
        removed: Vec::new(),
        previous: previous.cloned(),
        next: next.cloned(),
        last_added: previous.cloned(),
    });
    if adding {
        pending.last_added = Some(node.clone());
        pending.added.push(node.clone());
    } else {
        pending.next = next.cloned();
        pending.removed.push(node.clone());
    }
}
// Custom-element reaction queues retain the original per-stage payload. The
// observer accumulator must never mutate that payload into its combined record.
fn copied_event(scope: &mut v8::PinScope, event: v8::Local<v8::Object>) -> Node {
    let copy = v8::Object::new(scope);
    let null = v8::null(scope);
    copy.set_prototype(scope, null.into());
    for name in [
        "type",
        "target",
        "ancestors",
        "attributeName",
        "attributeNamespace",
        "oldValue",
    ] {
        let key = v8::String::new(scope, name).unwrap();
        let value = event.get(scope, key.into()).expect("native payload field");
        set_prop(scope, copy, name, value);
    }
    v8::Global::new(scope, copy)
}

fn emit(scope: &mut v8::PinScope, accumulator: &Rc<RefCell<Accumulator>>, pending: Pending) {
    let event = v8::Local::new(scope, &pending.event);
    for (name, nodes) in [("added", &pending.added), ("removed", &pending.removed)] {
        let values = nodes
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
    for (name, node) in [
        ("previousSibling", pending.previous),
        ("nextSibling", pending.next),
    ] {
        let value = node
            .as_ref()
            .map(|node| v8::Local::new(scope, node).into())
            .unwrap_or_else(|| v8::null(scope).into());
        set_prop(scope, event, name, value);
    }
    let recipients = accumulator.borrow().recipients.clone();
    for recipient in recipients {
        let recipient = v8::Local::new(scope, &recipient);
        let receiver = v8::undefined(scope);
        recipient.call(scope, receiver.into(), &[event.into()]);
    }
}
