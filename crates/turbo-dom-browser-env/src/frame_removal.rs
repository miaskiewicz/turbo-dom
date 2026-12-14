//! Host hook for synchronous frame lifecycle work before native node removal.
use super::*;

/// A host may inspect a connected subtree and deliver its frame unload events.
/// `include_root` says whether the root itself is among nodes being removed.
/// The host must guard reentrant removal per frame and follow its own navigation
/// policy. This hook covers native mutators that use the disconnect boundary;
/// it does not by itself implement frame navigation or all removal paths.
pub type FrameRemovalHandler =
    for<'s, 'i> fn(&mut v8::PinScope<'s, 'i>, v8::Local<'s, v8::Object>, bool);

struct Handler(FrameRemovalHandler);

/// Register a host callback in this document's context; `None` clears it.
/// The function pointer retains neither guest objects nor contexts.
pub fn set_frame_removal_handler(
    context: v8::Local<v8::Context>,
    handler: Option<FrameRemovalHandler>,
) {
    if let Some(handler) = handler {
        context.set_slot(std::rc::Rc::new(Handler(handler)));
    } else {
        context.remove_slot::<Handler>();
    }
}

pub(super) fn before_removal<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    node: v8::Local<'s, v8::Object>,
    include_root: bool,
) {
    let _owner = DomScope::for_object(scope, node);
    let Some(handle) = handle_of(scope, node) else {
        return;
    };
    let id = DOM_ID.with(std::cell::Cell::get);
    let Some(context) = DOM_CONTEXTS.with(|contexts| {
        contexts
            .borrow()
            .get(&id)
            .and_then(|context| context.to_local(scope))
    }) else {
        return;
    };
    let Some(handler) = context.get_slot::<Handler>().map(|handler| handler.0) else {
        return;
    };
    let active = DOM.with(|dom| {
        let dom = dom.borrow();
        let Some(state) = dom.as_ref() else {
            return Ok(false);
        };
        if !state.browsing_context {
            return Ok(false);
        }
        let mut budget = 100_000;
        connected_with_budget(&state.tree, handle, &mut budget)
    });
    match active {
        Ok(true) => {}
        Ok(false) => return,
        Err(_) => {
            let message = v8::String::new(scope, "frame removal ancestry limit exceeded").unwrap();
            let error = v8::Exception::range_error(scope, message);
            scope.throw_exception(error);
            return;
        }
    }
    let scope = &mut v8::ContextScope::new(scope, context);
    handler(scope, node, include_root);
}

/// A bounded shadow-including subtree scan could not be completed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameRemovalScanError {
    InvalidRoot,
    Disconnected,
    LimitExceeded,
    Terminated,
}

// Count ancestry against the same budget as the subtree walk. A corrupt or
// excessively deep tree fails closed instead of silently omitting unload.
fn connected_with_budget(
    tree: &Tree,
    node: Handle,
    budget: &mut usize,
) -> Result<bool, FrameRemovalScanError> {
    let mut current = Some(node);
    while let Some(node) = current {
        if *budget == 0 {
            return Err(FrameRemovalScanError::LimitExceeded);
        }
        *budget -= 1;
        if !tree.is_live(node) {
            return Err(FrameRemovalScanError::InvalidRoot);
        }
        if node == tree.root() {
            return Ok(true);
        }
        current = tree.parent(node).or_else(|| tree.shadow_host(node));
    }
    Ok(false)
}

/// Return HTML iframe hosts in shadow-including preorder, including closed roots.
/// The budget covers both ancestry and subtree visits. The result is complete
/// or an error; no guest property is read. The caller must
/// abort its operation on error rather than silently skipping lifecycle steps.
pub fn frame_hosts_in_removal_order<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    root: v8::Local<'s, v8::Object>,
    include_root: bool,
    budget: &mut usize,
) -> Result<Vec<v8::Local<'s, v8::Object>>, FrameRemovalScanError> {
    use FrameRemovalScanError::*;
    if scope.is_execution_terminating() {
        return Err(Terminated);
    }
    if *budget == 0 || *budget > 100_000 {
        return Err(LimitExceeded);
    }
    let _owner = DomScope::for_object(scope, root);
    let root_handle = handle_of(scope, root).ok_or(InvalidRoot)?;
    let handles = with_tree(|tree| {
        if !tree.is_live(root_handle) {
            return Err(InvalidRoot);
        }
        if !connected_with_budget(tree, root_handle, budget)? {
            return Err(Disconnected);
        }
        let mut pending = vec![root_handle];
        let mut hosts = Vec::new();
        while let Some(node) = pending.pop() {
            if *budget == 0 {
                return Err(LimitExceeded);
            }
            *budget -= 1;
            if !tree.is_live(node) {
                return Err(InvalidRoot);
            }
            if (include_root || node != root_handle)
                && tree.node_type_id(node) == 1
                && tree.namespace_uri(node) == Some("http://www.w3.org/1999/xhtml")
                && tree.local_name(node) == Some("iframe")
            {
                hosts.push(node);
            }
            let mut child = tree.last_child(node);
            while let Some(next) = child {
                if pending.len() >= *budget {
                    return Err(LimitExceeded);
                }
                pending.push(next);
                child = tree.previous_sibling(next);
            }
            // Shadow descendants precede light descendants in shadow-including preorder.
            if let Some(shadow) = tree.shadow_root(node) {
                if pending.len() >= *budget {
                    return Err(LimitExceeded);
                }
                pending.push(shadow);
            }
        }
        Ok(hosts)
    })
    .ok_or(InvalidRoot)??;
    if scope.is_execution_terminating() {
        return Err(Terminated);
    }
    let mut result = Vec::with_capacity(handles.len());
    for handle in handles {
        if scope.is_execution_terminating() {
            return Err(Terminated);
        }
        result.push(wrap(scope, handle));
    }
    Ok(result)
}

// A connected iframe in a planned move needs the same revalidation path as
// focus removal: the host's unload handler may synchronously mutate the tree.
pub(super) fn registered(scope: &mut v8::PinScope) -> bool {
    let id = DOM_ID.with(std::cell::Cell::get);
    DOM_CONTEXTS
        .with(|contexts| {
            contexts
                .borrow()
                .get(&id)
                .and_then(|context| context.to_local(scope))
        })
        .is_some_and(|context| context.get_slot::<Handler>().is_some())
}

pub(super) fn needs_replan(scope: &mut v8::PinScope, node: Handle) -> bool {
    if !with_tree(|tree| {
        tree.is_live(node)
            && (tree.parent(node).is_some()
                || tree.shadow_host(node).is_some()
                || node == tree.root())
    })
    .unwrap_or(false)
    {
        return false;
    }
    let object = wrap(scope, node);
    let mut budget = 100_000;
    match frame_hosts_in_removal_order(scope, object, true, &mut budget) {
        Ok(hosts) => !hosts.is_empty(),
        Err(FrameRemovalScanError::Disconnected) => false,
        Err(_) => true,
    }
}

/// Check that a previously collected iframe is still in the connected removal
/// subtree. Uses the caller's shared work budget and reads no guest properties.
pub fn frame_host_still_in_removal<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    root: v8::Local<'s, v8::Object>,
    host: v8::Local<'s, v8::Object>,
    include_root: bool,
    budget: &mut usize,
) -> Result<bool, FrameRemovalScanError> {
    use FrameRemovalScanError::*;
    if scope.is_execution_terminating() {
        return Err(Terminated);
    }
    if *budget == 0 || *budget > 100_000 {
        return Err(LimitExceeded);
    }
    let owner = dom_id_of(scope, root);
    if dom_id_of(scope, host) != owner {
        return Ok(false);
    }
    let _owner = DomScope::for_object(scope, root);
    let root = handle_of(scope, root).ok_or(InvalidRoot)?;
    let host = handle_of(scope, host).ok_or(InvalidRoot)?;
    with_tree(|tree| {
        if !tree.is_live(root) || !tree.is_live(host) {
            return Err(InvalidRoot);
        }
        if tree.node_type_id(host) != 1
            || tree.namespace_uri(host) != Some("http://www.w3.org/1999/xhtml")
            || tree.local_name(host) != Some("iframe")
        {
            return Err(InvalidRoot);
        }
        if !include_root && root == host {
            return Ok(false);
        }
        let mut current = Some(host);
        let mut found = false;
        while let Some(node) = current {
            if *budget == 0 {
                return Err(LimitExceeded);
            }
            *budget -= 1;
            if !tree.is_live(node) {
                return Err(InvalidRoot);
            }
            if node == root {
                found = true;
            }
            if node == tree.root() {
                return Ok(found);
            }
            current = tree.parent(node).or_else(|| tree.shadow_host(node));
        }
        Ok(false)
    })
    .ok_or(InvalidRoot)?
}
