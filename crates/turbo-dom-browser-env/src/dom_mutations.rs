//! Native insertion validation and Chrome155 variadic conversion effects.
use super::*;

/// HTML [[CryptographicNonce]] — a non-move insertion of an HTMLElement into
/// a document (or shadow-including document) clears its `nonce` content
/// attribute (the stored slot stays in `DOM.nonces`). moveBefore keeps the
/// attribute because its separate `perform_move` path never calls
/// `insert_prepared`. Walk the inserted subtree so a fragment insertion
/// clears every connected element, not only the roots.
fn clear_nonce_subtree(tree: &mut Tree, root: Handle) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if tree.node_type_id(node) == 1 && tree.namespace_id(node) == 0 {
            let needs_clear = tree
                .get_attribute(node, "nonce")
                .is_some_and(|value| !value.is_empty());
            if needs_clear {
                tree.set_attribute(node, "nonce", "");
            }
        }
        stack.extend(tree.children(node).into_iter().rev());
    }
}

#[derive(Clone, Copy)]
struct InsertionMethod<'a> {
    name: &'a str,
    interface: &'static str,
}

/// Validate the complete result before detaching any existing node. In particular,
/// rtdom's ordinary-node insertion primitives do not themselves reject cycles.
struct Plan {
    remove_disconnected: bool,
    staged_removal: Option<StagedRemoval>,
    nodes: Vec<Handle>,
    remove: Vec<Handle>,
    reference: Option<Handle>,
}
impl Plan {
    fn lifecycle_nodes(&self) -> impl Iterator<Item = &Handle> {
        self.nodes
            .iter()
            .chain(self.remove.iter().filter(|_| !self.remove_disconnected))
    }
}

fn plan(
    tree: &Tree,
    parent: Handle,
    incoming: &[Handle],
    reference: Option<Handle>,
    remove: &[Handle],
    replace_all: bool,
) -> Result<Plan, &'static str> {
    if !matches!(tree.node_type_id(parent), 1 | 9 | 11) {
        return Err("HierarchyRequestError");
    }
    if reference.is_some_and(|node| tree.parent(node) != Some(parent))
        || remove.iter().any(|&node| tree.parent(node) != Some(parent))
    {
        return Err("NotFoundError");
    }
    let nodes = expand_incoming(tree, parent, incoming)?;
    let original = tree.children(parent);
    let retained = |node: &Handle| !nodes.contains(node) && !remove.contains(node);
    let viable = reference.and_then(|reference| {
        original
            .iter()
            .position(|&node| node == reference)
            .and_then(|index| {
                original[index..]
                    .iter()
                    .find(|node| retained(node))
                    .copied()
            })
    });
    if tree.node_type_id(parent) == 9 {
        let kinds = |nodes: &[Handle]| {
            nodes
                .iter()
                .map(|&node| (Some(node), tree.node_type_id(node)))
                .collect::<Vec<_>>()
        };
        document_validity(
            kinds(&original),
            &kinds(&nodes),
            reference,
            remove,
            replace_all,
            tree.uses_standard(DomDecision::DocumentReplaceAllValidity),
        )?;
    } else if nodes.iter().any(|&node| tree.node_type_id(node) == 10) {
        return Err("HierarchyRequestError");
    }
    Ok(Plan {
        remove_disconnected: false,
        staged_removal: None,
        nodes,
        remove: remove.to_vec(),
        reference: viable,
    })
}

/// Flatten each `incoming` node to its list of real children (DocumentFragment is expanded),
/// rejecting shadow roots, unsupported node types and cycles through `parent`. A node that
/// appears more than once is kept once in its last position.
fn expand_incoming(
    tree: &Tree,
    parent: Handle,
    incoming: &[Handle],
) -> Result<Vec<Handle>, &'static str> {
    let mut nodes = Vec::new();
    for &node in incoming {
        if tree.is_shadow_root(node)
            || !matches!(tree.node_type_id(node), 1 | 3 | 4 | 7 | 8 | 10 | 11)
        {
            return Err("HierarchyRequestError");
        }
        let mut ancestor = Some(parent);
        let mut visited = std::collections::HashSet::new();
        while let Some(current) = ancestor {
            if current == node || !visited.insert(current) {
                return Err("HierarchyRequestError");
            }
            ancestor = tree.parent(current).or_else(|| tree.shadow_host(current));
        }
        let expanded = if tree.node_type_id(node) == 11 {
            tree.children(node)
        } else {
            vec![node]
        };
        for child in expanded {
            // A repeated argument moves its earlier occurrence to the last position.
            nodes.retain(|&existing| existing != child);
            nodes.push(child);
        }
    }
    Ok(nodes)
}

/// DOM "ensure pre-insert validity" (and replace validity) for a Document parent, as Blink's
/// `Document::CanAcceptChild`: the parent's **current** children count, so a single node that
/// is already a child counts twice. Chrome 158 replaceChildren keeps the children it
/// will remove; the spec profile validates only the incoming replacement sequence.
/// DOM-DEVIATION:document-replace-all-validity: Chrome 158 retains old children during validation; spec excludes them.
/// Only the child being replaced (replaceWith / replaceChild: `remove` without `replace_all`)
/// is left out. `incoming` lands before `reference` (or last); the resulting sequence must hold
/// at most one doctype, before at most one element, and otherwise only comments and PIs.
fn document_validity(
    original: Vec<(Option<Handle>, u8)>,
    incoming: &[(Option<Handle>, u8)],
    reference: Option<Handle>,
    remove: &[Handle],
    replace_all: bool,
    standard_replace_all: bool,
) -> Result<(), &'static str> {
    let mut children = Vec::new();
    let mut placed = false;
    for (node, kind) in original {
        if !placed && node.is_some() && node == reference {
            children.extend(incoming.iter().map(|(_, kind)| *kind));
            placed = true;
        }
        let retain = if replace_all {
            !standard_replace_all
        } else {
            node.is_none_or(|node| !remove.contains(&node))
        };
        if retain {
            children.push(kind);
        }
    }
    if !placed {
        children.extend(incoming.iter().map(|(_, kind)| *kind));
    }
    let mut element = false;
    let mut doctype = false;
    for kind in children {
        match kind {
            1 if !element => element = true,
            10 if !doctype && !element => doctype = true,
            7 | 8 => (),
            _ => return Err("HierarchyRequestError"),
        }
    }
    Ok(())
}

pub(super) fn insert(
    scope: &mut v8::PinScope,
    parent: Handle,
    incoming: &[Handle],
    reference: Option<Handle>,
    remove: &[Handle],
) -> bool {
    insert_mode(
        scope, parent, incoming, reference, remove, false, false, None,
    )
}

// outerHTML has already run and revalidated its removal lifecycle.
pub(super) fn replace_disconnected(
    scope: &mut v8::PinScope,
    parent: Handle,
    incoming: &[Handle],
    removed: Handle,
) -> bool {
    let result = with_tree(|tree| plan(tree, parent, incoming, Some(removed), &[removed], false))
        .expect("installed document");
    let mut prepared = match result {
        Ok(plan) => plan,
        Err(name) => {
            throw_dom_error(
                scope,
                name,
                "The requested mutation would create an invalid DOM tree",
            );
            return false;
        }
    };
    prepared.remove_disconnected = true;
    insert_prepared(scope, parent, prepared, false, false, None)
}

pub(super) fn replace_children_snapshot(
    scope: &mut v8::PinScope,
    parent: Handle,
    incoming: &[Handle],
) -> bool {
    let removed = with_tree(|tree| tree.children(parent)).unwrap_or_default();
    insert_mode(scope, parent, incoming, None, &removed, true, true, None)
}

fn owned_handle(
    scope: &mut v8::PinScope,
    node: v8::Local<v8::Object>,
    owner: u64,
) -> Option<Handle> {
    (dom_id_of(scope, node) == owner)
        .then(|| handle_of(scope, node))
        .flatten()
}

fn insertion_cycle_error(scope: &mut v8::PinScope, method: Option<InsertionMethod<'_>>) {
    let message = method.map(|method| {
        format!(
            "Failed to execute '{}' on '{}': The new child element contains the parent.",
            method.name, method.interface
        )
    });
    throw_dom_error(
        scope,
        "HierarchyRequestError",
        message
            .as_deref()
            .unwrap_or("A template host cannot enter its content"),
    );
}

fn insertion_not_found(
    scope: &mut v8::PinScope,
    method: Option<InsertionMethod<'_>>,
    reason: &str,
) {
    let message = method.map(|method| {
        format!(
            "Failed to execute '{}' on '{}': {reason}",
            method.name, method.interface
        )
    });
    throw_dom_error(scope, "NotFoundError", message.as_deref().unwrap_or(reason));
}
fn source_parent<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    node: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Object>> {
    let _owner = DomScope::for_object(scope, node);
    handle_of(scope, node)
        .and_then(|handle| with_tree(|tree| tree.parent(handle)).flatten())
        .map(|parent| wrap(scope, parent))
}
// A nested listener's TryCatch can retain termination after V8 clears the
// isolate's active flag. Keep the caught state at this lifecycle boundary too.
fn disconnect_for_mutation<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    node: v8::Local<'s, v8::Object>,
) -> bool {
    disconnect_for_removal(scope, node, true)
}
pub(super) fn disconnect_for_removal<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    node: v8::Local<'s, v8::Object>,
    include_root: bool,
) -> bool {
    let caught = std::pin::pin!(v8::TryCatch::new(scope));
    let scope = &mut caught.init();
    disconnect_node(scope, node, include_root);
    if scope.has_caught() || scope.has_terminated() || scope.is_execution_terminating() {
        scope.rethrow();
        return false;
    }
    true
}
fn detach_planned_input<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    node: v8::Local<'s, v8::Object>,
    original_parent: Option<v8::Local<'s, v8::Object>>,
    keep_parent: Option<v8::Local<'s, v8::Object>>,
    method: Option<InsertionMethod<'_>>,
) -> Option<()> {
    if !disconnect_for_mutation(scope, node) {
        return None;
    }
    let _owner = DomScope::for_object(scope, node);
    let owner = dom_id_of(scope, node);
    let handle = handle_of(scope, node)?;
    let parent = original_parent.and_then(|parent| owned_handle(scope, parent, owner));
    if with_tree(|tree| tree.parent(handle)).flatten() != parent
        || (original_parent.is_some() && parent.is_none())
    {
        insertion_not_found(scope, method, "The node to be removed is no longer a child of this node. Perhaps it was moved in a 'blur' event handler?");
        return None;
    }
    if original_parent.is_some() && original_parent != keep_parent {
        range_live::removing(scope, handle);
        with_tree_mut(|tree| tree.remove_child(parent.expect("validated source parent"), handle));
        mutation_observers::flush(scope);
    }
    Some(())
}
fn checked_reference(
    scope: &mut v8::PinScope,
    parent: Handle,
    reference: Option<v8::Local<v8::Object>>,
    owner: u64,
    method: Option<InsertionMethod<'_>>,
) -> Option<Option<Handle>> {
    let Some(reference) = reference else {
        return Some(None);
    };
    let handle = owned_handle(scope, reference, owner)
        .filter(|&handle| with_tree(|tree| tree.parent(handle) == Some(parent)).unwrap_or(false));
    if let Some(handle) = handle {
        return Some(Some(handle));
    }
    insertion_not_found(
        scope,
        method,
        "The node before which the new node is to be inserted is not a child of this node.",
    );
    None
}
fn relocated_replacements<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    parent: v8::Local<'s, v8::Object>,
    removed: Vec<v8::Local<'s, v8::Object>>,
    method: Option<InsertionMethod<'_>>,
) -> Option<Vec<v8::Local<'s, v8::Object>>> {
    let mut retained = Vec::new();
    for node in removed {
        if source_parent(scope, node) == Some(parent) {
            retained.push(node);
        } else {
            // The old child was validated before source removal. Blink removes a
            // child moved by blur from its new parent, retaining that child's owner.
            let current = source_parent(scope, node);
            detach_planned_input(scope, node, current, None, method)?;
        }
    }
    Some(retained)
}
struct StagedRemoval {
    batch: mutation_observers::ChildListScope,
    nodes: Vec<v8::Global<v8::Object>>,
    previous: Option<v8::Global<v8::Object>>,
    next: Option<v8::Global<v8::Object>>,
}
impl StagedRemoval {
    fn finish(
        self,
        scope: &mut v8::PinScope,
        parent_object: v8::Local<v8::Object>,
        added: &[v8::Global<v8::Object>],
    ) {
        self.batch.finish(scope);
        if scope.is_execution_terminating() {
            return;
        }
        let _owner = DomScope::for_object(scope, parent_object);
        if let Some(parent) = handle_of(scope, parent_object) {
            mutation_observers::consume_staged(
                scope,
                parent,
                added,
                &self.nodes,
                self.previous.as_ref(),
                self.next.as_ref(),
            );
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum RemovalLifecycle {
    ReplaceOne,
    RemoveAll,
}

fn begin_removal(scope: &mut v8::PinScope, parent: v8::Local<v8::Object>) -> StagedRemoval {
    StagedRemoval {
        batch: mutation_observers::begin_child_list(scope, parent),
        nodes: Vec::new(),
        previous: None,
        next: None,
    }
}

fn announce_remove_all(
    scope: &mut v8::PinScope,
    parent_object: v8::Local<v8::Object>,
    removed: &[v8::Local<v8::Object>],
) {
    for &node in removed {
        if scope.is_execution_terminating() {
            return;
        }
        let _owner = DomScope::for_object(scope, parent_object);
        let owner = dom_id_of(scope, parent_object);
        let Some(parent) = handle_of(scope, parent_object) else {
            return;
        };
        let Some(handle) = owned_handle(scope, node, owner).filter(|&handle| {
            with_tree(|tree| tree.parent(handle) == Some(parent)).unwrap_or(false)
        }) else {
            continue;
        };
        let (previous, next) =
            with_tree(|tree| (tree.previous_sibling(handle), tree.next_sibling(handle)))
                .expect("installed destination");
        mutation_observers::will_remove_child(scope, parent, handle, previous, next);
    }
}

fn remove_replaced_inputs<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    removed: &[v8::Local<'s, v8::Object>],
    parent_object: v8::Local<'s, v8::Object>,
) -> StagedRemoval {
    let mut staged = begin_removal(scope, parent_object);
    remove_physical_inputs(
        scope,
        removed,
        parent_object,
        &mut staged,
        RemovalLifecycle::ReplaceOne,
    );
    staged
}

fn remove_physical_inputs<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    removed: &[v8::Local<'s, v8::Object>],
    parent_object: v8::Local<'s, v8::Object>,
    staged: &mut StagedRemoval,
    lifecycle: RemovalLifecycle,
) {
    for &node in removed {
        if scope.is_execution_terminating() {
            break;
        }
        mutation_observers::quiet_for_node(scope, parent_object, |scope| {
            if scope.is_execution_terminating() {
                return;
            }
            let owner = dom_id_of(scope, parent_object);
            let Some(parent) = handle_of(scope, parent_object) else {
                return;
            };
            let Some(handle) = owned_handle(scope, node, owner).filter(|&handle| {
                with_tree(|tree| tree.parent(handle) == Some(parent)).unwrap_or(false)
            }) else {
                return;
            };
            let (previous, next) =
                with_tree(|tree| (tree.previous_sibling(handle), tree.next_sibling(handle)))
                    .expect("installed destination");
            // No wrapper projection precedes the physical write. Its ordinary
            // mutation payload supplies retained sibling identities afterward.
            range_live::removing(scope, handle);
            with_tree_mut(|tree| tree.remove_child(parent, handle));
            let first = staged.nodes.is_empty();
            staged.nodes.push(v8::Global::new(scope, node));
            let event = match lifecycle {
                RemovalLifecycle::ReplaceOne => {
                    mutation_observers::staged_child_list(scope, parent, handle, previous, next)
                }
                RemovalLifecycle::RemoveAll => mutation_observers::removed_after_will_remove(
                    scope, parent, handle, previous, next,
                ),
            };
            if let Some(event) = event {
                if first {
                    staged.previous = retained_payload_node(scope, event, "previousSibling");
                }
                staged.next = retained_payload_node(scope, event, "nextSibling");
            }
        });
    }
}

fn retained_payload_node<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    event: v8::Local<'s, v8::Object>,
    name: &str,
) -> Option<v8::Global<v8::Object>> {
    let key = v8::String::new(scope, name).unwrap();
    event
        .get(scope, key.into())
        .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
        .map(|node| v8::Global::new(scope, node))
}

fn replan_after_focus<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    parent_object: v8::Local<'s, v8::Object>,
    original: Plan,
    replace_all: bool,
    snapshot_children: bool,
    method: Option<InsertionMethod<'_>>,
) -> Option<Plan> {
    let caught = std::pin::pin!(v8::TryCatch::new(scope));
    let scope = &mut caught.init();
    let mut staged = None;
    let result = replan_after_focus_inner(
        scope,
        parent_object,
        original,
        replace_all,
        snapshot_children,
        method,
        &mut staged,
    );
    if scope.has_terminated() || scope.is_execution_terminating() {
        scope.rethrow();
        return None;
    }
    let exception = scope.exception();
    if exception.is_some() {
        scope.reset();
    }
    let result = match result {
        Some(mut plan) => {
            plan.staged_removal = staged;
            Some(plan)
        }
        None => {
            if let Some(staged) = staged {
                staged.finish(scope, parent_object, &[]);
            }
            None
        }
    };
    if let Some(exception) = exception {
        scope.throw_exception(exception);
        scope.rethrow();
    }
    result
}

fn replan_after_focus_inner<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    parent_object: v8::Local<'s, v8::Object>,
    original: Plan,
    replace_all: bool,
    snapshot_children: bool,
    method: Option<InsertionMethod<'_>>,
    staged: &mut Option<StagedRemoval>,
) -> Option<Plan> {
    let replacing = !original.remove.is_empty();
    let inputs = original
        .nodes
        .iter()
        .map(|&node| wrap(scope, node))
        .collect::<Vec<_>>();
    let removed = original
        .remove
        .iter()
        .map(|&node| wrap(scope, node))
        .collect::<Vec<_>>();
    let reference_object = original.reference.map(|node| wrap(scope, node));
    let mut parents = inputs
        .iter()
        .map(|&node| source_parent(scope, node))
        .collect::<Vec<_>>();
    if replace_all {
        *staged = Some(begin_removal(scope, parent_object));
        announce_remove_all(scope, parent_object, &removed);
    }
    if replace_all {
        // RemoveChildren removes focus from the destination subtree once,
        // excluding the destination itself. A blur refocus must not be blurred
        // again while the current children are physically cleared.
        if !disconnect_for_removal(scope, parent_object, false) {
            return None;
        }
    } else if !original.remove_disconnected {
        for &node in &removed {
            if !disconnect_for_mutation(scope, node) {
                return None;
            }
        }
    }
    if replace_all {
        // RemoveChildren clears the current destination, not old children moved
        // elsewhere by a blur handler. The semantic snapshot was announced above.
        let mut original_children = removed.iter().copied();
        loop {
            if scope.is_execution_terminating() {
                return None;
            }
            let node = if snapshot_children {
                let Some(node) = original_children.next() else {
                    break;
                };
                node
            } else {
                let _owner = DomScope::for_object(scope, parent_object);
                let parent = handle_of(scope, parent_object)?;
                let Some(child) = with_tree(|tree| tree.first_child(parent))? else {
                    break;
                };
                wrap(scope, child)
            };
            // Projection and quiet's trusted flush may move/adopt either object.
            // The physical helper resolves and validates both wrappers again.
            remove_physical_inputs(
                scope,
                &[node],
                parent_object,
                staged.as_mut().unwrap(),
                RemovalLifecycle::RemoveAll,
            );
        }
        if scope.is_execution_terminating() {
            return None;
        }
        for parent in &mut parents {
            if *parent == Some(parent_object) {
                *parent = None;
            }
        }
    }
    for (&node, parent) in inputs.iter().zip(parents) {
        detach_planned_input(
            scope,
            node,
            parent,
            replace_all.then_some(parent_object),
            method,
        )?;
    }
    let _owner = DomScope::for_object(scope, parent_object);
    let parent = handle_of(scope, parent_object)?;
    let owner = dom_id_of(scope, parent_object);
    checked_reference(scope, parent, reference_object, owner, method)?;
    if !replace_all {
        if original.remove_disconnected
            && removed
                .iter()
                .any(|&node| source_parent(scope, node) != Some(parent_object))
        {
            insertion_not_found(
                scope,
                method,
                "The outerHTML target is no longer a child of its parent.",
            );
            return None;
        }
        let removed = relocated_replacements(scope, parent_object, removed, method)?;
        if replacing {
            *staged = Some(remove_replaced_inputs(scope, &removed, parent_object));
        }
    }
    let document = wrap(scope, with_tree(|tree| tree.root())?);
    for &node in &inputs {
        if dom_id_of(scope, node) != owner {
            document_basics::adopt(scope, document, node).ok()?;
        }
    }
    let _latest_owner = DomScope::for_object(scope, parent_object);
    let parent = handle_of(scope, parent_object)?;
    let owner = dom_id_of(scope, parent_object);
    let incoming = inputs
        .into_iter()
        .map(|node| owned_handle(scope, node, owner))
        .collect::<Option<Vec<_>>>()?;
    let reference = checked_reference(scope, parent, reference_object, owner, method)?;
    // Removal has completed under its operation-specific lifecycle. Recheck the
    // current destination before inserting the retained incoming wrappers.
    match with_tree(|tree| plan(tree, parent, &incoming, reference, &[], replace_all))? {
        Ok(plan) => Some(plan),
        Err("HierarchyRequestError") => {
            insertion_cycle_error(scope, method);
            None
        }
        Err(name) => {
            throw_dom_error(
                scope,
                name,
                "The requested mutation would create an invalid DOM tree",
            );
            None
        }
    }
}

fn insert_mode(
    scope: &mut v8::PinScope,
    parent: Handle,
    incoming: &[Handle],
    reference: Option<Handle>,
    remove: &[Handle],
    replace_all: bool,
    snapshot_children: bool,
    method: Option<InsertionMethod<'_>>,
) -> bool {
    // Mutations run inside an entered, installed DOM.
    let result = with_tree(|tree| plan(tree, parent, incoming, reference, remove, replace_all))
        .expect("installed document");
    let prepared_plan = match result {
        Ok(plan) => plan,
        Err(name) => {
            throw_dom_error(
                scope,
                name,
                "The requested mutation would create an invalid DOM tree",
            );
            return false;
        }
    };
    insert_prepared(
        scope,
        parent,
        prepared_plan,
        replace_all,
        snapshot_children,
        method,
    )
}

fn insert_prepared(
    scope: &mut v8::PinScope,
    parent: Handle,
    prepared_plan: Plan,
    replace_all: bool,
    snapshot_children: bool,
    method: Option<InsertionMethod<'_>>,
) -> bool {
    let needs_focus = prepared_plan
        .lifecycle_nodes()
        .any(|&node| focus_removal_target(node, true).is_some());
    #[cfg(feature = "host-internals")]
    let needs_lifecycle = needs_focus
        || (frame_removal::registered(scope)
            && prepared_plan
                .lifecycle_nodes()
                .any(|&node| frame_removal::needs_replan(scope, node)));
    #[cfg(not(feature = "host-internals"))]
    let needs_lifecycle = needs_focus;
    let parent_object = wrap(scope, parent);
    let plan = if needs_lifecycle {
        let Some(plan) = replan_after_focus(
            scope,
            parent_object,
            prepared_plan,
            replace_all,
            snapshot_children,
            method,
        ) else {
            return false;
        };
        plan
    } else {
        prepared_plan
    };
    let _owner = DomScope::for_object(scope, parent_object);
    let parent = handle_of(scope, parent_object).expect("retained parent");
    if !needs_lifecycle {
        for &node in plan.lifecycle_nodes() {
            if with_tree(|tree| tree.parent(node).is_some()).unwrap_or(false) {
                html_popover::disconnect(scope, node, true);
            }
        }
    }
    // Detach the complete sequence before insertion, as the DOM insertion algorithm does.
    for &node in &plan.nodes {
        if let Some(old_parent) = with_tree(|tree| tree.parent(node)).flatten() {
            if replace_all && old_parent == parent {
                continue;
            }
            range_live::removing(scope, node);
            with_tree_mut(|tree| tree.remove_child(old_parent, node));
        }
    }
    let removed = with_tree(|tree| {
        plan.remove
            .iter()
            .copied()
            .filter(|node| tree.parent(*node) == Some(parent))
            .collect::<Vec<_>>()
    })
    .unwrap_or_default();
    let previous = with_tree(|tree| {
        if let Some(first) = removed.first() {
            tree.previous_sibling(*first)
        } else if let Some(reference) = plan.reference {
            tree.previous_sibling(reference)
        } else {
            tree.children(parent).last().copied()
        }
    })
    .flatten();
    mutation_observers::quiet(scope, |scope| {
        for &node in &removed {
            range_live::removing(scope, node);
            with_tree_mut(|tree| tree.remove_child(parent, node));
        }
        let index = with_tree(|tree| {
            let children = tree.children(parent);
            plan.reference
                .and_then(|reference| children.iter().position(|&node| node == reference))
                .unwrap_or(children.len())
        })
        .unwrap_or(0);
        range_live::inserting(scope, parent, index, plan.nodes.len());
        with_tree_mut(|tree| {
            for &node in &plan.nodes {
                tree.insert_before(parent, node, plan.reference);
            }
            // HTML [[CryptographicNonce]]: a non-move insertion of an HTMLElement
            // clears the `nonce` content attribute (perform_move takes a separate
            // path and does not call insert_prepared, so moveBefore keeps it).
            for &node in &plan.nodes {
                clear_nonce_subtree(tree, node);
            }
        });
    });
    let images = image_png::collect(scope, &plan.nodes);
    form_checked_state::inserted_many(&plan.nodes);
    form_checked_state::owner_changes();
    if let Some(mut staged) = plan.staged_removal {
        let added = plan
            .nodes
            .iter()
            .map(|&node| {
                let node = wrap(scope, node);
                v8::Global::new(scope, node)
            })
            .collect::<Vec<_>>();
        staged.next = plan.reference.map(|node| {
            let node = wrap(scope, node);
            v8::Global::new(scope, node)
        });
        mutation_observers::inserted_after_staged(
            scope,
            parent,
            plan.nodes,
            previous,
            plan.reference,
        );
        staged.finish(scope, parent_object, &added);
    } else {
        mutation_observers::child_list(
            scope,
            parent,
            plan.nodes,
            removed,
            previous,
            plan.reference,
        );
    }
    image_png::start(scope, &images);
    true
}

pub(super) fn sibling_mutation<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    receiver: Handle,
    nodes: &[Incoming<'s>],
    after: bool,
    replace: bool,
) {
    let owner = DOM_ID.with(|id| id.get());
    let roots: std::collections::HashSet<_> = nodes
        .iter()
        .filter_map(|node| {
            let Incoming::Node(object) = node else {
                return None;
            };
            (dom_id_of(scope, *object) == owner)
                .then(|| handle_of(scope, *object))
                .flatten()
        })
        .collect();
    let Some((parent, viable)) = with_tree(|tree| {
        let parent = tree.parent(receiver)?;
        let mut viable = if after {
            tree.next_sibling(receiver)
        } else {
            tree.previous_sibling(receiver)
        };
        while viable.is_some_and(|node| roots.contains(&node)) {
            viable = viable.and_then(|node| {
                if after {
                    tree.next_sibling(node)
                } else {
                    tree.previous_sibling(node)
                }
            });
        }
        Some((parent, viable))
    })
    .flatten() else {
        return;
    };
    let Some(nodes) = convert_variadic(scope, nodes, None) else {
        return;
    };
    let reference = if after {
        viable
    } else {
        with_tree(|tree| match viable {
            Some(node) => tree.next_sibling(node),
            None => tree.first_child(parent),
        })
        .flatten()
    };
    let removed =
        if replace && with_tree(|tree| tree.parent(receiver) == Some(parent)).unwrap_or(false) {
            vec![receiver]
        } else {
            Vec::new()
        };
    insert_inputs(scope, parent, &nodes, reference, &removed);
}

/// Converted WebIDL arguments retain their native source identity until adoption.
#[derive(Clone)]
pub(super) enum Incoming<'s> {
    Node(v8::Local<'s, v8::Object>),
    Text(Vec<u16>),
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct NodeIdentity(u64, Handle);
#[derive(Clone)]
struct NodeView<'s> {
    object: v8::Local<'s, v8::Object>,
    identity: NodeIdentity,
    kind: u8,
    shadow: bool,
    children: Vec<NodeView<'s>>,
}
#[derive(Clone)]
enum Prepared<'s> {
    Node(NodeView<'s>),
    Text(Vec<u16>),
}
impl Prepared<'_> {
    fn kind(&self) -> u8 {
        match self {
            Self::Node(node) => node.kind,
            Self::Text(..) => 3,
        }
    }
    fn identity(&self) -> Option<NodeIdentity> {
        match self {
            Self::Node(node) => Some(node.identity),
            Self::Text(..) => None,
        }
    }
}
fn view<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    object: v8::Local<'s, v8::Object>,
) -> Option<NodeView<'s>> {
    let owner = dom_id_of(scope, object);
    let _source = DomScope::for_object(scope, object);
    let handle = handle_of(scope, object)?;
    let (kind, shadow, children) = with_tree(|tree| {
        let kind = tree.node_type_id(handle);
        (
            kind,
            tree.is_shadow_root(handle),
            if kind == 11 {
                tree.children(handle)
            } else {
                Vec::new()
            },
        )
    })?;
    let mut nodes = Vec::new();
    for child in children {
        let child = wrap(scope, child);
        nodes.push(view(scope, child)?);
    }
    Some(NodeView {
        object,
        identity: NodeIdentity(owner, handle),
        kind,
        shadow,
        children: nodes,
    })
}
fn prepare<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    incoming: &[Incoming<'s>],
) -> Option<Vec<Prepared<'s>>> {
    let mut nodes = Vec::new();
    for input in incoming {
        nodes.push(match input {
            Incoming::Node(node) => Prepared::Node(view(scope, *node)?),
            Incoming::Text(text) => Prepared::Text(text.clone()),
        });
    }
    Some(nodes)
}
fn detach_input<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    object: v8::Local<'s, v8::Object>,
    method: Option<InsertionMethod<'_>>,
) -> Option<()> {
    let parent = source_parent(scope, object);
    detach_planned_input(scope, object, parent, None, method)
}

fn drain_fragment(scope: &mut v8::PinScope, node: &NodeView) {
    let _source = DomScope::for_object(scope, node.object);
    let parent = node.identity.1;
    let children = with_tree(|tree| tree.children(parent)).unwrap_or_default();
    mutation_observers::quiet(scope, |scope| {
        for &child in &children {
            html_popover::disconnect(scope, child, true);
            range_live::removing(scope, child);
            with_tree_mut(|tree| tree.remove_child(parent, child));
        }
    });
    mutation_observers::child_list(scope, parent, Vec::new(), children, None, None);
}

/// Chrome155 drains fragments during conversion, then detaches multi-node
/// sequences before destination checks. Failed insertion keeps source owners.
fn convert_variadic<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    incoming: &[Incoming<'s>],
    method: Option<InsertionMethod<'_>>,
) -> Option<Vec<Incoming<'s>>> {
    let mut nodes = Vec::new();
    for input in incoming {
        match input {
            Incoming::Text(text) => nodes.push(Incoming::Text(text.clone())),
            Incoming::Node(object) => {
                let node = view(scope, *object)?;
                if node.kind == 11 {
                    drain_fragment(scope, &node);
                    for child in node.children {
                        nodes.push(Incoming::Node(child.object));
                    }
                } else {
                    nodes.push(input.clone());
                }
            }
        }
    }
    if nodes.len() > 1 {
        let mut detached = std::collections::HashSet::new();
        for input in &nodes {
            if let Incoming::Node(object) = input {
                let identity = NodeIdentity(dom_id_of(scope, *object), handle_of(scope, *object)?);
                if detached.insert(identity) {
                    detach_input(scope, *object, method)?;
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        nodes.reverse();
        nodes.retain(|input| match input {
            Incoming::Node(object) => handle_of(scope, *object)
                .is_some_and(|handle| seen.insert(NodeIdentity(dom_id_of(scope, *object), handle))),
            Incoming::Text(..) => true,
        });
        nodes.reverse();
    }
    Some(nodes)
}

pub(super) fn convert_parent_inputs<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    parent: Handle,
    incoming: &[Incoming<'s>],
    name: &str,
) -> Option<Vec<Incoming<'s>>> {
    let interface = match with_tree(|tree| tree.node_type_id(parent)) {
        Some(9) => "Document",
        Some(11) => "DocumentFragment",
        _ => "Element",
    };
    convert_variadic(scope, incoming, Some(InsertionMethod { name, interface }))
}

fn collect_incoming_input<'s>(
    tree: &Tree,
    owner: u64,
    parent: Handle,
    input: &Prepared<'s>,
    result: &mut Vec<Prepared<'s>>,
    consumed: &mut std::collections::HashSet<NodeIdentity>,
    fragments: &mut std::collections::HashSet<NodeIdentity>,
) -> Result<(), &'static str> {
    match input {
        Prepared::Text(..) => {
            result.push(input.clone());
            return Ok(());
        }
        Prepared::Node(node) => {
            if !matches!(node.kind, 1 | 3 | 4 | 7 | 8 | 10 | 11) {
                return Err("HierarchyRequestError");
            }
            if node.identity.0 == owner {
                let mut ancestor = Some(parent);
                let mut visited = std::collections::HashSet::new();
                while let Some(current) = ancestor {
                    if current == node.identity.1 || !visited.insert(current) {
                        return Err("HierarchyRequestError");
                    }
                    ancestor = tree.parent(current).or_else(|| tree.shadow_host(current));
                }
            }
            let expanded = if node.kind == 11 {
                if !fragments.insert(node.identity) {
                    return Ok(());
                }
                node.children
                    .iter()
                    .filter(|child| !consumed.contains(&child.identity))
                    .cloned()
                    .collect::<Vec<_>>()
            } else {
                vec![node.clone()]
            };
            for child in expanded {
                if child.shadow || !matches!(child.kind, 1 | 3 | 4 | 7 | 8 | 10) {
                    return Err("HierarchyRequestError");
                }
                result.retain(|prior| prior.identity() != Some(child.identity));
                consumed.insert(child.identity);
                result.push(Prepared::Node(child));
            }
        }
    }
    Ok(())
}

fn incoming_plan<'s>(
    tree: &Tree,
    owner: u64,
    parent: Handle,
    incoming: &[Prepared<'s>],
    reference: Option<Handle>,
    remove: &[Handle],
    replace_all: bool,
) -> Result<Vec<Prepared<'s>>, &'static str> {
    if !matches!(tree.node_type_id(parent), 1 | 9 | 11) {
        return Err("HierarchyRequestError");
    }
    if reference.is_some_and(|node| tree.parent(node) != Some(parent))
        || remove.iter().any(|&node| tree.parent(node) != Some(parent))
    {
        return Err("NotFoundError");
    }
    let mut result: Vec<Prepared<'s>> = Vec::new();
    let mut consumed = std::collections::HashSet::new();
    let mut fragments = std::collections::HashSet::new();
    for input in incoming {
        collect_incoming_input(
            tree,
            owner,
            parent,
            input,
            &mut result,
            &mut consumed,
            &mut fragments,
        )?;
    }
    if tree.node_type_id(parent) == 9 {
        let original = tree
            .children(parent)
            .into_iter()
            .map(|node| (Some(node), tree.node_type_id(node)))
            .collect();
        let incoming = result
            .iter()
            .map(|node| (None, node.kind()))
            .collect::<Vec<_>>();
        document_validity(
            original,
            &incoming,
            reference,
            remove,
            replace_all,
            tree.uses_standard(DomDecision::DocumentReplaceAllValidity),
        )?;
    } else if result.iter().any(|node| node.kind() == 10) {
        return Err("HierarchyRequestError");
    }
    Ok(result)
}

pub(super) fn incoming_node<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
    index: i32,
) -> Option<v8::Local<'s, v8::Object>> {
    let value = args.get(index);
    let object = if value.is_object() {
        value.to_object(scope)
    } else {
        None
    };
    if let Some(object) = object {
        if handle_of(scope, object).is_some() {
            return Some(object);
        }
    }
    let message = v8::String::new(scope, "The argument must be a native Node").unwrap();
    let error = v8::Exception::type_error(scope, message);
    scope.throw_exception(error);
    None
}
pub(super) fn reference_argument<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
    index: i32,
) -> Option<Handle> {
    let object = incoming_node(scope, args, index)?;
    if dom_id_of(scope, object) != DOM_ID.with(|id| id.get()) {
        throw_dom_error(
            scope,
            "NotFoundError",
            "The reference node does not belong to this parent",
        );
        return None;
    }
    handle_of(scope, object)
}
/// Preserve pre-insertion hierarchy checks before a foreign reference fails.
pub(super) fn insertion_reference_argument<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
    index: i32,
    parent: Handle,
    incoming: v8::Local<'s, v8::Object>,
) -> Option<Handle> {
    let reference = incoming_node(scope, args, index)?;
    if dom_id_of(scope, reference) != DOM_ID.with(|id| id.get()) {
        let parent_invalid =
            with_tree(|tree| !matches!(tree.node_type_id(parent), 1 | 9 | 11)).unwrap_or(true);
        let cycle =
            !parent_invalid && template_contents::host_ancestor(scope, args.this(), incoming);
        if parent_invalid || cycle {
            throw_dom_error(
                scope,
                "HierarchyRequestError",
                "The requested mutation would create an invalid DOM tree",
            );
        } else {
            throw_dom_error(
                scope,
                "NotFoundError",
                "The reference node does not belong to this parent",
            );
        }
        return None;
    }
    handle_of(scope, reference)
}

pub(super) fn insert_inputs<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    parent: Handle,
    incoming: &[Incoming<'s>],
    reference: Option<Handle>,
    remove: &[Handle],
) -> bool {
    insert_inputs_mode(scope, parent, incoming, reference, remove, false, None)
}

pub(super) fn insert_inputs_named<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    parent: Handle,
    incoming: &[Incoming<'s>],
    reference: Option<Handle>,
    remove: &[Handle],
    method: &str,
) -> bool {
    let interface = match with_tree(|tree| tree.node_type_id(parent)) {
        Some(9) => "Document",
        Some(11) => "DocumentFragment",
        _ => "Element",
    };
    insert_inputs_mode(
        scope,
        parent,
        incoming,
        reference,
        remove,
        false,
        Some(InsertionMethod {
            name: method,
            interface,
        }),
    )
}

pub(super) fn insert_inputs_node_named<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    parent: Handle,
    incoming: &[Incoming<'s>],
    reference: Option<Handle>,
    remove: &[Handle],
    method: &str,
) -> bool {
    insert_inputs_mode(
        scope,
        parent,
        incoming,
        reference,
        remove,
        false,
        Some(InsertionMethod {
            name: method,
            interface: "Node",
        }),
    )
}

pub(super) fn replace_inputs<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    parent: Handle,
    incoming: &[Incoming<'s>],
    remove: &[Handle],
) -> bool {
    let interface = match with_tree(|tree| tree.node_type_id(parent)) {
        Some(9) => "Document",
        Some(11) => "DocumentFragment",
        _ => "Element",
    };
    insert_inputs_mode(
        scope,
        parent,
        incoming,
        None,
        remove,
        true,
        Some(InsertionMethod {
            name: "replaceChildren",
            interface,
        }),
    )
}

fn insert_inputs_mode<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    parent: Handle,
    incoming: &[Incoming<'s>],
    reference: Option<Handle>,
    remove: &[Handle],
    replace_all: bool,
    method: Option<InsertionMethod<'_>>,
) -> bool {
    let parent_object = wrap(scope, parent);
    for input in incoming {
        if let Incoming::Node(node) = input {
            if template_contents::host_ancestor(scope, parent_object, *node) {
                insertion_cycle_error(scope, method);
                return false;
            }
        }
    }
    let owner = DOM_ID.with(|id| id.get());
    // incoming_node() admitted every Incoming::Node as a wrapped node, so view() succeeds.
    let prepared = prepare(scope, incoming).expect("wrapped incoming nodes");
    let planned = with_tree(|tree| {
        incoming_plan(
            tree,
            owner,
            parent,
            &prepared,
            reference,
            remove,
            replace_all,
        )
    })
    .expect("installed document");
    let planned = match planned {
        Ok(nodes) => nodes,
        Err(name) => {
            throw_dom_error(
                scope,
                name,
                "The requested mutation would create an invalid DOM tree",
            );
            return false;
        }
    };
    let cross_owner = planned.iter().any(
        |input| matches!(input, Prepared::Node(node) if dom_id_of(scope, node.object) != owner),
    );
    let retained_reference = cross_owner.then(|| reference.map(|node| wrap(scope, node)));
    let retained_remove = cross_owner.then(|| {
        remove
            .iter()
            .map(|&node| wrap(scope, node))
            .collect::<Vec<_>>()
    });
    for input in &planned {
        if let Prepared::Node(node) = input {
            if dom_id_of(scope, node.object) != owner {
                let _source = DomScope::for_object(scope, node.object);
                let handle = handle_of(scope, node.object).expect("validated native node");
                if let Err(error) = document_stream::check_adoption(handle) {
                    throw_dom_error(scope, "NotSupportedError", error);
                    return false;
                }
            }
        }
    }
    for input in &prepared {
        if let Prepared::Node(node) = input {
            if node.kind == 11 {
                drain_fragment(scope, node);
            }
        }
    }
    let original_parents = planned
        .iter()
        .map(|input| match input {
            Prepared::Node(node) => source_parent(scope, node.object),
            Prepared::Text(_) => None,
        })
        .collect::<Vec<_>>();
    for (input, original_parent) in planned.iter().zip(original_parents) {
        if let Prepared::Node(node) = input {
            if dom_id_of(scope, node.object) != dom_id_of(scope, parent_object) {
                if detach_planned_input(scope, node.object, original_parent, None, method).is_none()
                {
                    return false;
                }
            }
        }
    }
    let _destination = DomScope::for_object(scope, parent_object);
    let parent = handle_of(scope, parent_object).expect("retained destination");
    let owner = dom_id_of(scope, parent_object);
    let reference_object =
        retained_reference.unwrap_or_else(|| reference.map(|node| wrap(scope, node)));
    let Some(_) = checked_reference(scope, parent, reference_object, owner, method) else {
        return false;
    };
    let removed_objects =
        retained_remove.unwrap_or_else(|| remove.iter().map(|&node| wrap(scope, node)).collect());
    let Some(removed_objects) =
        relocated_replacements(scope, parent_object, removed_objects, method)
    else {
        return false;
    };
    for input in &planned {
        if let Prepared::Node(node) = input {
            let _current_destination = DomScope::for_object(scope, parent_object);
            if dom_id_of(scope, node.object) != dom_id_of(scope, parent_object) {
                let document = wrap(
                    scope,
                    with_tree(|tree| tree.root()).expect("installed destination"),
                );
                if let Err(error) = document_basics::adopt(scope, document, node.object) {
                    #[cfg(feature = "host-internals")]
                    if error == frame_removal::HOST_REMOVAL_ABORTED {
                        return false;
                    }
                    let name = if error == document_stream::ADOPTION_UNSUPPORTED {
                        "NotSupportedError"
                    } else {
                        "HierarchyRequestError"
                    };
                    throw_dom_error(scope, name, error);
                    return false;
                }
            }
        }
    }
    let _latest_destination = DomScope::for_object(scope, parent_object);
    let parent = handle_of(scope, parent_object).expect("retained destination");
    let owner = dom_id_of(scope, parent_object);
    let Some(reference) = checked_reference(scope, parent, reference_object, owner, method) else {
        return false;
    };
    let Some(remove) = removed_objects
        .into_iter()
        .map(|node| owned_handle(scope, node, owner))
        .collect::<Option<Vec<_>>>()
    else {
        insertion_not_found(
            scope,
            method,
            "The destination changed document during replacement",
        );
        return false;
    };
    if planned.iter().any(
        |input| matches!(input, Prepared::Node(node) if dom_id_of(scope, node.object) != owner),
    ) {
        insertion_not_found(
            scope,
            method,
            "The destination document changed during node adoption",
        );
        return false;
    }
    let handles = materialize_planned(scope, owner, planned);
    insert_mode(
        scope,
        parent,
        &handles,
        reference,
        &remove,
        replace_all,
        false,
        method,
    )
}

/// Turn each planned input into its concrete `Handle`: adopted nodes come across by handle,
/// text inputs become new text nodes in the installed document.
fn materialize_planned<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    #[cfg_attr(not(debug_assertions), allow(unused_variables))] owner: u64,
    planned: Vec<Prepared<'s>>,
) -> Vec<Handle> {
    let mut handles = Vec::new();
    for node in planned {
        match node {
            Prepared::Node(node) => {
                // Every planned node was adopted into this document above.
                debug_assert_eq!(dom_id_of(scope, node.object), owner);
                handles.push(handle_of(scope, node.object).expect("adopted node"));
            }
            Prepared::Text(text) => {
                // invariant: an installed DOM tree is in scope
                handles.push(with_tree_mut(|tree| tree.create_text_node_utf16(&text)).unwrap());
            }
        }
    }
    handles
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(source: &str) {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<!doctype html><html><head></head><body></body></html>",
        );
        let scope = std::pin::pin!(v8::TryCatch::new(scope));
        let scope = &mut scope.init();
        let source = v8::String::new(scope, source).unwrap();
        let result = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
        if result.is_none() {
            panic!(
                "native mutation fixture: {:?}",
                scope
                    .exception()
                    .map(|error| error.to_rust_string_lossy(scope))
            );
        }
        assert!(result.unwrap().is_true());
        reset();
    }
    fn independent_control(probe: &str, fixture: &str) {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        let actual = {
            v8::scope!(let scope, isolate);
            let parent = v8::Context::new(scope, Default::default());
            let scope = &mut v8::ContextScope::new(scope, parent);
            crate::browser_env::install_with_html_checked(
                scope,
                "<!doctype html><html><head></head><body></body></html>",
            );
            let child = v8::Context::new(scope, Default::default());
            child.set_security_token(parent.get_security_token(scope));
            {
                let child_scope = &mut v8::ContextScope::new(scope, child);
                crate::browser_env::install_independent_html_checked(
                    child_scope,
                    "<!doctype html><html><head></head><body></body></html>",
                );
            }
            let global = parent.global(scope);
            let key = v8::String::new(scope, "child").unwrap();
            let child_global = child.global(scope);
            global.create_data_property(scope, key.into(), child_global.into());
            // The canonical binding provides genuine independent contexts; Surf
            // supplies browsing contexts. Adapt only the authored frame setup.
            let start = probe
                .find("  const source = frame.contentDocument;")
                .unwrap();
            let body = &probe[start..];
            let source = format!("JSON.stringify((()=>{{const frame={{contentDocument:child.document,contentWindow:child,remove(){{}}}};{body}");
            let source = source.trim().trim_end_matches(';').to_owned() + ")";
            let scope = std::pin::pin!(v8::TryCatch::new(scope));
            let scope = &mut scope.init();
            let source = v8::String::new(scope, &source).unwrap();
            v8::Script::compile(scope, source, None)
                .and_then(|script| script.run(scope))
                .map(|result| result.to_rust_string_lossy(scope))
                .ok_or_else(|| {
                    scope
                        .exception()
                        .map(|error| {
                            let key = v8::String::new(scope, "stack").unwrap();
                            error
                                .to_object(scope)
                                .and_then(|error| error.get(scope, key.into()))
                                .map(|stack| stack.to_rust_string_lossy(scope))
                                .unwrap_or_else(|| error.to_rust_string_lossy(scope))
                        })
                        .unwrap_or_default()
                })
        };
        reset();
        clear_interface_records(isolate);
        let actual: serde_json::Value = serde_json::from_str(&actual.unwrap()).unwrap();
        let expected: serde_json::Value = serde_json::from_str(fixture).unwrap();
        assert_eq!(actual, expected["result"]);
    }

    #[test]
    fn implicit_adoption_matches_shared_chrome155_insertion_and_failure_control() {
        independent_control(
            include_str!("dom_adoption_probe.js"),
            include_str!("dom_adoption_chrome155.json"),
        );
    }
    #[test]
    fn variadic_conversion_matches_shared_chrome155_failure_and_overlap_control() {
        independent_control(
            include_str!("dom_variadic_errors_probe.js"),
            include_str!("dom_variadic_errors_chrome155.json"),
        );
    }

    #[test]
    fn variadic_webidl_conversion_finishes_before_native_detachment() {
        fixture(
            r#"(()=>{
            const parent=document.createElement('section'), child=document.createElement('b');
            parent.append(child);document.body.append(parent);
            const range=document.createRange();range.selectNode(child);
            const marker=new Error('conversion failed');let calls=0,error;
            try{parent.append(child,{toString(){calls++;throw marker;}})}catch(caught){error=caught;}
            if(error!==marker||calls!==1||child.parentNode!==parent||parent.childNodes.length!==1||
                range.startContainer!==parent||range.startOffset!==0||range.endOffset!==1)
                throw new Error('WebIDL failure mutated native inputs');
            const detached=document.createElement('i'), fragment=document.createDocumentFragment();fragment.append(child);
            detached.before(fragment,'text');
            if(child.parentNode!==fragment||fragment.childNodes.length!==1)
                throw new Error('parentless ChildNode operation performed native conversion');
            return true;
        })()"#,
        );
    }

    #[test]
    fn attribute_child_nodes_have_native_identity_and_reject_forged_receivers() {
        fixture(
            r#"(()=>{
          const attribute=document.createAttribute('authored');attribute.value='text';
          const list=attribute.childNodes;
          if(!(list instanceof NodeList)||list.length!==0||list!==attribute.childNodes||list.item(0)!==null)
            throw new Error('Attr did not expose its real empty SameObject NodeList');
          const element=document.createElement('div');element.setAttributeNode(attribute);
          attribute.value='replacement';
          if(list!==attribute.childNodes||list.length!==0||attribute.ownerElement!==element)
            throw new Error('attribute children changed with its value');
          const getter=Object.getOwnPropertyDescriptor(Node.prototype,'childNodes').get;
          for(const object of [{},Object.create(Attr.prototype),Object.create(CDATASection.prototype)]){
            let error;try{Reflect.apply(getter,object,[])}catch(caught){error=caught.name;}
            if(error!=='TypeError')throw new Error('forged native Node receiver accepted');
          }
          let unsupported;try{document.createCDATASection('authored')}catch(error){unsupported=error.name;}
          if(unsupported!=='NotSupportedError')throw new Error('HTML document CDATA restriction changed');
          return true;
        })()"#,
        );
    }

    #[test]
    fn ordinary_self_append_throws_before_parent_links_change() {
        fixture(
            r#"(()=>{const element=document.createElement('div');let error;try{element.appendChild(element)}catch(caught){error=caught.name;}if(error!=='HierarchyRequestError')throw new Error('self append was accepted');if(element.parentNode!==null||element.childNodes.length!==0)throw new Error('self append changed the tree');return true;})()"#,
        );
    }
    #[test]
    fn every_existing_node_insertion_rejects_ancestor_cycles_atomically() {
        fixture(
            r#"(()=>{
          const methods=[(p,c)=>c.appendChild(p),(p,c)=>c.insertBefore(p,null),
            (p,c)=>c.append('prefix',p),(p,c)=>c.prepend(p,'suffix'),
            (p,c)=>c.replaceChildren('prefix',p),(p,c)=>c.before('prefix',p),
            (p,c)=>c.after(p),(p,c)=>c.replaceWith(p),
            (p,c)=>c.insertAdjacentElement('beforebegin',p),
            (p,c)=>c.insertAdjacentElement('afterend',p),
            (p,c)=>c.insertAdjacentElement('afterbegin',p),
            (p,c)=>c.insertAdjacentElement('beforeend',p),
            (p,c)=>p.replaceChild(p,c)];
          for(let index=0;index<methods.length;index++){
            const parent=document.createElement('section'),child=document.createElement('div');
            parent.appendChild(child);child.textContent='original';
            const before=parent.outerHTML;let error;
            try{methods[index](parent,child)}catch(caught){error=caught.name;}
            if(error!=='HierarchyRequestError')throw new Error('cycle seam '+index+' '+error);
            if(parent.outerHTML!==before||parent.parentNode!==null||child.parentNode!==parent)
              throw new Error('non-atomic cycle seam '+index);
          }
          const host=document.createElement('div'),shadow=host.attachShadow({mode:'open'}),inside=document.createElement('span');
          shadow.appendChild(inside);let error;try{inside.appendChild(host)}catch(caught){error=caught.name;}
          if(error!=='HierarchyRequestError'||host.parentNode!==null||inside.parentNode!==shadow)
            throw new Error('shadow-including ancestor cycle');
          return true;
        })()"#,
        );
    }

    #[test]
    fn foreign_reference_checks_parent_and_cycle_before_membership() {
        fixture(
            r#"(()=>{
          for(const method of ['insertBefore','replaceChild'])for(const kind of ['text','element'])for(const incomingKind of ['normal','cycle','document','invalid'])for(const referenceKind of ['foreign','invalid']){
            const parent=kind==='text'?document.createTextNode('p'):document.createElement('div'), other=document.implementation.createHTMLDocument(''), holding=document.createElement('section'), normal=document.createElement('i');holding.append(normal);
            const child=incomingKind==='normal'?normal:incomingKind==='cycle'?parent:incomingKind==='document'?document:{}, reference=referenceKind==='foreign'?other.createElement('b'):{};
            const expected=incomingKind==='invalid'||referenceKind==='invalid'?'TypeError':kind==='text'||incomingKind==='cycle'?'HierarchyRequestError':'NotFoundError';
            let actual='ok';try{parent[method](child,reference)}catch(e){actual=e.name}
            if(actual!==expected||normal.parentNode!==holding||referenceKind==='foreign'&&reference.parentNode!==null)throw Error([method,kind,incomingKind,referenceKind,actual,expected]);
          }
          for(const method of ['insertBefore','replaceChild']){
            const host=document.createElement('div'),shadow=host.attachShadow({mode:'open'}),inside=document.createElement('span'),other=document.implementation.createHTMLDocument(''),foreign=other.createElement('b');shadow.append(inside);
            let error='';try{inside[method](host,foreign)}catch(e){error=e.name}if(error!=='HierarchyRequestError'||inside.parentNode!==shadow||host.parentNode!==null)throw Error('shadow cycle '+method+' '+error);
          }
          return true;
        })()"#,
        );
    }

    #[test]
    fn document_hierarchy_and_fragment_failures_preserve_existing_nodes() {
        fixture(
            r#"(()=>{
          const root=document.documentElement,doctype=document.doctype;
          const reject=(run)=>{const before=Array.from(document.childNodes);let error;
            try{run()}catch(caught){error=caught.name;}
            if(error!=='HierarchyRequestError'||before.length!==document.childNodes.length||before.some((node,index)=>node!==document.childNodes[index]))throw new Error('invalid document mutation was not atomic '+error);};
          const extra=document.createElement('extra');reject(()=>document.appendChild(extra));
          if(extra.parentNode!==null)throw new Error('extra root moved');
          reject(()=>document.appendChild(document.createTextNode('text')));
          reject(()=>document.insertBefore(root,doctype));
          const fragment=document.createDocumentFragment(),first=document.createElement('first'),second=document.createElement('second');
          fragment.append(first,second);reject(()=>document.replaceChild(fragment,root));
          if(fragment.childNodes.length!==2||first.parentNode!==fragment||second.parentNode!==fragment)throw new Error('failed fragment drained');
          const next=document.createElement('html');
          if(document.replaceChild(next,root)!==root||document.documentElement!==next||root.parentNode!==null||document.doctype!==doctype)throw new Error('document root replacement');
          // Chrome 156: pre-insert validity counts the element itself (turbo-dom#132).
          reject(()=>document.insertBefore(next,next));if(document.documentElement!==next)throw new Error('self reference');
          next.appendChild(root);let error;try{next.appendChild(doctype)}catch(caught){error=caught.name;}
          if(error!=='HierarchyRequestError'||doctype.parentNode!==document)throw new Error('doctype element child');
          return true;
        })()"#,
        );
    }

    #[test]
    fn native_node_brands_references_and_removal_are_checked_before_mutation() {
        fixture(
            r#"(()=>{
          const parent=document.createElement('div'),child=document.createElement('span'),foreign=document.createElement('b');parent.appendChild(child);
          const reject=(name,run)=>{let error;try{run()}catch(caught){error=caught.name;}
            if(error!==name||parent.firstChild!==child||child.parentNode!==parent||foreign.parentNode!==null)throw new Error('invalid argument changed tree '+error);};
          for(const value of [null,undefined,42,'text',{},Object.create(Node.prototype)]){
            reject('TypeError',()=>parent.appendChild(value));reject('TypeError',()=>parent.insertBefore(value,null));reject('TypeError',()=>parent.replaceChild(value,child));}
          reject('NotFoundError',()=>parent.insertBefore(foreign,foreign));
          reject('NotFoundError',()=>parent.replaceChild(foreign,foreign));
          reject('NotFoundError',()=>parent.removeChild(foreign));
          reject('TypeError',()=>parent.insertBefore(foreign));
          reject('TypeError',()=>parent.append('prefix',Symbol('invalid')));
          reject('TypeError',()=>parent.insertAdjacentElement('beforeend',document.createTextNode('text')));
          reject('SyntaxError',()=>parent.insertAdjacentElement('invalid',foreign));
          reject('SyntaxError',()=>parent.insertAdjacentHTML('invalid','<i>invalid</i>'));
          return true;
        })()"#,
        );
    }

    #[test]
    fn valid_moves_fragments_strings_and_repeated_arguments_keep_specified_order() {
        fixture(
            r#"(()=>{
          const parent=document.createElement('div'),a=document.createElement('a'),b=document.createElement('b'),c=document.createElement('i');
          parent.append(a,b,c);parent.insertBefore(b,b);
          if(parent.children[0]!==a||parent.children[1]!==b||parent.children[2]!==c)throw new Error('insert before self reordered');
          parent.prepend('head',c);parent.append('tail');
          if(parent.firstChild.data!=='head'||parent.childNodes[1]!==c||parent.lastChild.data!=='tail')throw new Error('prepend/string order');
          parent.replaceChildren(a,b,a);
          if(parent.children.length!==2||parent.children[0]!==b||parent.children[1]!==a)throw new Error('duplicate order');
          a.before(a,'before');a.after(a,'after');
          if(parent.innerHTML!=='<b></b><a></a>afterbefore')throw new Error('viable sibling '+parent.innerHTML);
          a.replaceWith(a);if(a.parentNode!==parent)throw new Error('self replacement detached');
          const fragment=document.createDocumentFragment();fragment.append('one',c,'two');
          parent.replaceChild(fragment,a);
          if(fragment.childNodes.length!==0||parent.innerHTML!=='<b></b>one<i></i>twoafterbefore'||a.parentNode!==null)throw new Error('fragment replace');
          const detached=document.createElement('aside');if(detached.insertAdjacentElement('beforebegin',a)!==null||a.parentNode!==null)throw new Error('detached adjacent result');
          let error;try{document.documentElement.insertAdjacentHTML('beforebegin','<x></x>')}catch(caught){error=caught.name;}
          if(error!=='NoModificationAllowedError')throw new Error('document adjacentHTML policy');
          return true;
        })()"#,
        );
    }

    #[test]
    fn native_errors_retain_dom_exception_brands_despite_guest_constructor_overrides() {
        fixture(
            r#"(()=>{
          const Original=DOMException,originalString=String,get=WeakMap.prototype.get,set=WeakMap.prototype.set;
          const element=document.createElement('div');let error;
          try{
            globalThis.DOMException=function(){throw new Error('guest constructor invoked')};
            globalThis.String=function(){throw new Error('guest string invoked')};
            WeakMap.prototype.get=function(){throw new Error('guest weak get invoked')};
            WeakMap.prototype.set=function(){throw new Error('guest weak set invoked')};
            try{element.appendChild(element)}catch(caught){error=caught;}
            if(!(error instanceof Original)||error.name!=='HierarchyRequestError'||error.code!==3)throw new Error('unbranded native exception');
          }finally{globalThis.DOMException=Original;globalThis.String=originalString;WeakMap.prototype.get=get;WeakMap.prototype.set=set;}
          if(element.parentNode!==null||element.childNodes.length!==0||Node.prototype.replaceChild.length!==2)throw new Error('mutation or method shape');
          return true;
        })()"#,
        );
    }
    #[test]
    fn detached_sibling_mutators_convert_values_without_detaching_input_nodes() {
        fixture(
            r#"(()=>{
          const detached=document.createElement('i'),held=document.createElement('b'),parent=document.createElement('section');parent.append(held);
          let conversions=0;const value={toString(){conversions++;return 'text'}};
          detached.before(held,value);detached.after(held,value);detached.replaceWith(held,value);
          if(conversions!==3||held.parentNode!==parent||parent.firstChild!==held||detached.parentNode!==null)throw Error('detached sibling mutation');
          return true;
        })()"#,
        );
    }

    #[test]
    fn focused_replace_child_commits_one_combined_mutation_after_blur() {
        fixture(
            r#"(()=>{
          const parent=document.createElement('section'),old=document.createElement('input'),next=document.createElement('b');parent.append(old);document.body.append(parent);
          const range=document.createRange();range.setStartBefore(old);range.setEndAfter(old);
          const observer=new MutationObserver(()=>{});observer.observe(parent,{childList:true});let blurs=0;old.onblur=()=>blurs++;old.focus();
          if(parent.replaceChild(next,old)!==old)throw Error('replace result');
          const rows=observer.takeRecords();
          if(blurs!==1||parent.firstChild!==next||old.parentNode!==null||next.parentNode!==parent)throw Error('focused replacement tree');
          if(rows.length!==1||rows[0].target!==parent||rows[0].removedNodes.length!==1||rows[0].removedNodes[0]!==old||rows[0].addedNodes.length!==1||rows[0].addedNodes[0]!==next)throw Error('replacement record');
          if(range.startContainer!==parent||range.endContainer!==parent||range.startOffset!==0||range.endOffset!==0)throw Error('replacement range');
          return true;
        })()"#,
        );
    }

    #[test]
    fn blur_relocation_of_replaced_child_does_not_remove_its_new_siblings() {
        fixture(
            r#"(()=>{
          const parent=document.createElement('section'),parking=document.createElement('aside'),old=document.createElement('input'),keeper=document.createElement('em'),next=document.createElement('b');
          parent.append(old);parking.append(keeper);document.body.append(parent,parking);let blurs=0;
          old.onblur=()=>{blurs++;parking.append(old)};old.focus();parent.replaceChild(next,old);
          if(blurs!==1||parent.firstChild!==next||parent.childNodes.length!==1||old.parentNode!==null||parking.firstChild!==keeper||parking.childNodes.length!==1)throw Error('relocated replacement');
          return true;
        })()"#,
        );
    }

    #[test]
    fn cross_document_prepend_revalidates_reference_removed_by_source_blur() {
        fixture(
            r#"(()=>{
          const input=document.createElement('input');document.body.append(input);const other=document.implementation.createHTMLDocument(''),reference=other.createElement('i');other.body.append(reference);
          let blurs=0;input.onblur=()=>{blurs++;reference.remove()};input.focus();let error;
          try{other.body.prepend(input)}catch(caught){error=caught.name}
          if(error!=='NotFoundError'||blurs!==1||input.parentNode!==null||input.ownerDocument!==document||reference.parentNode!==null||other.body.childNodes.length!==0)throw Error('stale prepend reference '+error);
          return true;
        })()"#,
        );
    }

    #[test]
    fn watchdog_during_replacement_blur_keeps_unwritten_children_and_cleans_event() {
        fn stop(scope: &mut v8::PinScope, _: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
            scope.terminate_execution();
        }
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<!doctype html><body><section id=parent><input id=old><em id=keep></em></section>",
        );
        let global = context.global(scope);
        bind_method(scope, global, "stopHostExecution", stop);
        crate::browser_env::run_js_checked(scope,"globalThis.parentNode=document.getElementById('parent');globalThis.oldNode=document.getElementById('old');globalThis.keepNode=document.getElementById('keep');globalThis.newNode=document.createElement('b');oldNode.onblur=()=>stopHostExecution();oldNode.focus();");
        {
            v8::tc_scope!(let catch,scope);
            let code = v8::String::new(catch, "parentNode.replaceChild(newNode,oldNode)").unwrap();
            assert!(v8::Script::compile(catch, code, None)
                .unwrap()
                .run(catch)
                .is_none());
            assert!(catch.has_terminated());
            catch.cancel_terminate_execution();
            catch.reset();
        }
        crate::browser_env::run_js_checked(scope,"if(parentNode.childNodes.length!==2||parentNode.firstChild!==oldNode||parentNode.lastChild!==keepNode||newNode.parentNode!==null||window.event!==undefined)throw Error('interrupted replacement cleanup');oldNode.onblur=null;parentNode.replaceChild(newNode,oldNode);if(parentNode.firstChild!==newNode)throw Error('replacement did not recover');");
        reset();
    }
}
