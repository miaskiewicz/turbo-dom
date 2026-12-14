//! Native support for the DOM traversal surface (NodeIterator / TreeWalker / NodeFilter;
//! `dom_traversal.js`). The traversal algorithms run in JS over the rtdom-backed Node
//! accessors. Native code classifies Web IDL callback values (including HTMLDDA) and runs
//! the NodeIterator pre-removing "adjust" step, which must
//! observe every tree removal. Each `createNodeIterator` registers its JS state object here;
//! [`removing`] — hooked from [`range_live::removing`], the single pre-remove chokepoint — runs
//! the WHATWG NodeIterator pre-removing steps over the still-attached tree and rewrites the
//! state's `reference` / `pointerBeforeReference`. The registry holds each state weakly, so a
//! collected iterator drops out on the next removal (mirroring `range_live`).
use super::*;
use std::rc::Rc;

#[derive(Default)]
struct Iterators(RefCell<Vec<v8::Weak<v8::Object>>>);

fn iterators(scope: &mut v8::PinScope) -> Rc<Iterators> {
    scope
        .get_slot::<Rc<Iterators>>()
        .cloned()
        .unwrap_or_else(|| {
            let iterators = Rc::new(Iterators::default());
            scope.set_slot(iterators.clone());
            iterators
        })
}

pub(crate) fn install(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    bind_method(scope, global, "__traversalNative", dispatch);
    run_js(scope, include_str!("dom_traversal.js"));
}

pub(super) fn clear(isolate: &mut v8::Isolate) {
    isolate.remove_slot::<Rc<Iterators>>();
}

/// `__traversalNative('register', state)` — track a NodeIterator's JS state object for the
/// pre-removing adjust step.
fn dispatch(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let operation = args.get(0).to_rust_string_lossy(scope);
    match operation.as_str() {
        "filterKind" => {
            let value = args.get(1);
            let kind = if value.is_null_or_undefined() {
                0
            } else if let Ok(object) = v8::Local::<v8::Object>::try_from(value) {
                if object.is_callable() {
                    1
                } else {
                    2
                }
            } else {
                -1
            };
            rv.set_int32(kind);
        }
        "register" => {
            if let Ok(state) = v8::Local::<v8::Object>::try_from(args.get(1)) {
                let weak = v8::Weak::new(scope, state);
                iterators(scope).0.borrow_mut().push(weak);
            }
        }
        _ => {}
    }
}

/// Run the NodeIterator pre-removing steps for every live iterator whose nodes belong to the
/// current document, given the node about to be removed (still attached to the tree).
pub(super) fn removing(scope: &mut v8::PinScope, removed: Handle) {
    let Some(iterators) = scope.get_slot::<Rc<Iterators>>().cloned() else {
        return;
    };
    let current = DOM_ID.with(|id| id.get());
    let live: Vec<v8::Local<v8::Object>> = {
        let mut entries = iterators.0.borrow_mut();
        entries.retain(|weak| !weak.is_empty());
        entries
            .iter()
            .filter_map(|weak| weak.to_local(scope))
            .collect()
    };
    for state in live {
        let Some(root) = get_prop(scope, state, "root")
            .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
        else {
            continue;
        };
        if dom_id_of(scope, root) != current {
            continue;
        }
        let Some(root) = handle_of(scope, root) else {
            continue;
        };
        adjust_state(scope, state, current, root, removed);
        if let Some(pending) = get_prop(scope, state, "pending")
            .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
        {
            adjust_state(scope, pending, current, root, removed);
        }
    }
}

fn adjust_state(
    scope: &mut v8::PinScope,
    state: v8::Local<v8::Object>,
    current: u64,
    root: Handle,
    removed: Handle,
) {
    let Some(reference) = get_prop(scope, state, "reference")
        .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
        .filter(|object| dom_id_of(scope, *object) == current)
        .and_then(|object| handle_of(scope, object))
    else {
        return;
    };
    let before =
        get_prop(scope, state, "pointerBeforeReference").is_some_and(|value| value.is_true());
    let Some((new_reference, new_before)) =
        with_tree(|tree| adjust(tree, root, reference, removed, before)).flatten()
    else {
        return;
    };
    let wrapped = wrap(scope, new_reference);
    set_prop(scope, state, "reference", wrapped.into());
    let flag = v8::Boolean::new(scope, new_before);
    set_prop(scope, state, "pointerBeforeReference", flag.into());
}

/// The WHATWG NodeIterator pre-removing steps. Returns the new `(reference, pointerBefore)` pair,
/// or `None` when the removal does not affect this iterator.
fn adjust(
    tree: &Tree,
    root: Handle,
    reference: Handle,
    removed: Handle,
    before: bool,
) -> Option<(Handle, bool)> {
    // An ancestor of the iterator root does not retarget that iterator.
    if is_inclusive_ancestor(tree, removed, root)
        || !is_inclusive_ancestor(tree, removed, reference)
    {
        return None;
    }
    // Step 2: pointer-before-reference true — the first following node outside the removed
    // subtree keeps the pointer before it.
    if before {
        if let Some(next) = following_outside_subtree(tree, removed, root) {
            return Some((next, true));
        }
    }
    // Step 3 (and the step-2 fall-through once there is no such following node): the reference
    // becomes the removed node's previous sibling's last inclusive descendant, or its parent.
    Some((previous_or_parent(tree, removed), false))
}

/// Whether `ancestor` is `node` or one of its ancestors in the DOM tree.
fn is_inclusive_ancestor(tree: &Tree, ancestor: Handle, node: Handle) -> bool {
    let mut current = Some(node);
    while let Some(handle) = current {
        if handle == ancestor {
            return true;
        }
        current = tree.parent(handle);
    }
    false
}

/// The first node following `removed` in tree order that is within `root` and is not a
/// descendant of `removed` (i.e. skipping its whole subtree), or `None`.
fn following_outside_subtree(tree: &Tree, removed: Handle, root: Handle) -> Option<Handle> {
    let mut current = removed;
    loop {
        if let Some(sibling) = tree.next_sibling(current) {
            return Some(sibling);
        }
        match tree.parent(current) {
            Some(parent) if parent == root => return None,
            Some(parent) => current = parent,
            None => return None,
        }
    }
}

/// The removed node's previous sibling's last inclusive descendant, or its parent when there is
/// no previous sibling (the removed node is attached, so a parent always exists).
fn previous_or_parent(tree: &Tree, removed: Handle) -> Handle {
    if let Some(previous) = tree.previous_sibling(removed) {
        let mut current = previous;
        while let Some(&last) = tree.children(current).last() {
            current = last;
        }
        current
    } else {
        tree.parent(removed).unwrap_or(removed)
    }
}

#[cfg(test)]
#[path = "dom_traversal_native_tests.rs"]
mod native_tests;
