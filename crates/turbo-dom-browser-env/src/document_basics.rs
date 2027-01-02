use super::*;

/// A nonce is independent of its reflected attribute. Read only native ownership/state.
pub fn nonce(scope: &mut v8::PinScope, node: v8::Local<v8::Object>) -> Option<String> {
    nonce_units(scope, node).map(|units| String::from_utf16_lossy(&units))
}
pub(super) fn nonce_units(
    scope: &mut v8::PinScope,
    node: v8::Local<v8::Object>,
) -> Option<Vec<u16>> {
    let _dom = DomScope::for_object(scope, node);
    let handle = handle_of(scope, node)?;
    if with_tree(|tree| tree.node_type_id(handle)) != Some(1) {
        return None;
    }
    DOM.with(|dom| dom.borrow().as_ref()?.nonces.get(&handle).cloned())
        .or_else(|| with_tree(|tree| tree.get_attribute_utf16(handle, "nonce")).flatten())
        .or_else(|| Some(Vec::new()))
}

pub fn clone_nonces(source: Handle, target: Handle, deep: bool) {
    fn pairs(
        tree: &Tree,
        source: Handle,
        target: Handle,
        deep: bool,
        out: &mut Vec<(Handle, Handle)>,
    ) {
        let mut pending = vec![(source, target)];
        while let Some(pair) = pending.pop() {
            out.push(pair);
            if deep {
                pending.extend(
                    tree.children(pair.0)
                        .into_iter()
                        .zip(tree.children(pair.1))
                        .rev(),
                );
            }
        }
    }
    let mapping = with_tree(|tree| {
        let mut mapping = Vec::new();
        pairs(tree, source, target, deep, &mut mapping);
        mapping
    })
    .unwrap_or_default();
    DOM.with(|dom| {
        let mut dom = dom.borrow_mut();
        // invariant: natives run under the DomScope of an installed DOM
        let state = dom.as_mut().unwrap();
        for (source, target) in mapping {
            if let Some(value) = state.nonces.get(&source).cloned() {
                state.nonces.insert(target, value);
            }
        }
    });
}

pub fn copy_nonces(
    scope: &mut v8::PinScope,
    source: v8::Local<v8::Object>,
    target: v8::Local<v8::Object>,
    deep: bool,
) {
    fn flatten(tree: &Tree, node: Handle, deep: bool, out: &mut Vec<Handle>) {
        let mut pending = vec![node];
        while let Some(node) = pending.pop() {
            out.push(node);
            if deep {
                pending.extend(tree.children(node).into_iter().rev());
            }
        }
    }
    let values = {
        let _source = DomScope::for_object(scope, source);
        let Some(handle) = handle_of(scope, source) else {
            return;
        };
        let mut nodes = Vec::new();
        with_tree(|tree| flatten(tree, handle, deep, &mut nodes));
        DOM.with(|dom| {
            let dom = dom.borrow();
            // invariant: natives run under the DomScope of an installed DOM
            let state = dom.as_ref().unwrap();
            nodes
                .into_iter()
                .map(|handle| state.nonces.get(&handle).cloned())
                .collect::<Vec<_>>()
        })
    };
    let _target = DomScope::for_object(scope, target);
    let Some(handle) = handle_of(scope, target) else {
        return;
    };
    let mut nodes = Vec::new();
    with_tree(|tree| flatten(tree, handle, deep, &mut nodes));
    DOM.with(|dom| {
        let mut dom = dom.borrow_mut();
        // invariant: natives run under the DomScope of an installed DOM
        let state = dom.as_mut().unwrap();
        for (node, value) in nodes.into_iter().zip(values) {
            if let Some(value) = value {
                state.nonces.insert(node, value);
            }
        }
    });
}

struct Snapshot {
    old: Handle,
    kind: u8,
    name: Vec<u16>,
    namespace: Option<Vec<u16>>,
    value: Vec<u16>,
    doctype: Option<(Vec<u16>, Vec<u16>)>,
    pi_attributes: Option<Vec<(Vec<u16>, Vec<u16>)>>,
    pi_conformance: DomConformance,
    attributes: Vec<(
        Handle,
        turbo_dom_parser::rtdom::tree::AttributeDataUtf16,
        turbo_dom_parser::rtdom::tree::AttributeDataUtf16,
        bool,
    )>,
    parent: Option<usize>,
    shadow: bool,
}
fn capture(tree: &mut Tree, node: Handle) -> Result<Vec<Snapshot>, &'static str> {
    let mut records = Vec::new();
    let mut pending = vec![(node, None, false)];
    while let Some((node, parent, shadow)) = pending.pop() {
        let kind = tree.node_type_id(node);
        if !matches!(kind, 1 | 2 | 3 | 4 | 7 | 8 | 10 | 11) {
            return Err("Adopting this native node kind is unsupported");
        }
        let attributes = tree
            .attributes_units(node)
            .into_iter()
            .map(|attribute| {
                let materialized = tree.attribute_node_is_materialized_units(
                    node,
                    attribute.namespace.as_deref(),
                    &attribute.local_name,
                );
                let handle = tree
                    .attribute_node_units(
                        node,
                        attribute.namespace.as_deref(),
                        &attribute.local_name,
                    )
                    // invariant: install-time intrinsic lookup, before page script runs
                    .unwrap();
                let node_data = tree.attribute_data_units(handle).unwrap();
                tree.set_attribute_node_materialized(handle, materialized);
                (handle, attribute, node_data, materialized)
            })
            .collect();
        let attr = tree.attribute_data_units(node);
        let doctype = (kind == 10).then(|| {
            (
                tree.doctype_public_id_utf16(node).unwrap_or_default(),
                tree.doctype_system_id_utf16(node).unwrap_or_default(),
            )
        });
        let name = tree
            .qualified_name_utf16(node)
            .or_else(|| tree.processing_instruction_target_utf16(node))
            .or_else(|| tree.doctype_name_utf16(node))
            .unwrap_or_default();
        let namespace = attr
            .as_ref()
            .and_then(|attr| attr.namespace.clone())
            .or_else(|| tree.namespace_uri_utf16(node));
        let value = tree.node_value_utf16(node).unwrap_or_default();

        let index = records.len();
        records.push(Snapshot {
            old: node,
            kind,
            name,
            namespace,
            value,
            doctype,
            pi_conformance: tree.dom_conformance(),
            pi_attributes: (kind == 7)
                .then(|| tree.processing_instruction_attributes(node))
                .flatten(),
            attributes,
            parent,
            shadow,
        });
        if let Some(shadow) = tree.shadow_root(node) {
            pending.push((shadow, Some(index), true))
        }
        for child in tree.children(node).into_iter().rev() {
            pending.push((child, Some(index), false))
        }
    }
    Ok(records)
}
fn materialize(
    tree: &mut Tree,
    source: Vec<Snapshot>,
    supplied: Option<Handle>,
    mapping: &mut Vec<(Handle, Handle)>,
) -> Handle {
    let mut nodes = Vec::with_capacity(source.len());
    for record in source {
        let target = if record.shadow {
            tree.attach_shadow(nodes[record.parent.expect("shadow host snapshot")])
        } else if record.parent.is_none() && supplied.is_some() {
            supplied.expect("supplied snapshot root")
        } else {
            match record.kind {
                2 => tree.create_attribute_units(
                    record.namespace.as_deref(),
                    &record.name,
                    &record.value,
                ),
                3 => tree.create_text_node_utf16(&record.value),
                4 => tree.create_cdata_section_utf16(&record.value),
                7 => tree.create_processing_instruction_units(&record.name, &record.value),
                8 => tree.create_comment_utf16(&record.value),
                10 => {
                    let (public_id, system_id) = record.doctype.as_ref().expect("doctype snapshot");
                    tree.create_document_type_units(&record.name, public_id, system_id)
                }
                11 => tree.create_document_fragment(),
                _ => tree.create_element_namespace_units(record.namespace.as_deref(), &record.name),
            }
        };
        if let Some(attrs) = record.pi_attributes {
            // A different owner policy must parse the original data afresh.
            if record.pi_conformance == tree.dom_conformance() {
                tree.set_processing_instruction_attribute_cache(target, attrs);
            }
        }
        mapping.push((record.old, target));
        for (old, attribute, node_data, materialized) in record.attributes {
            let slot = tree.create_attribute_units(
                attribute.namespace.as_deref(),
                &attribute.qualified_name,
                &attribute.value,
            );
            tree.set_attribute_node(target, slot)
                .expect("validated element attribute");
            let node = if node_data.qualified_name != attribute.qualified_name {
                let node = tree.create_attribute_units(
                    node_data.namespace.as_deref(),
                    &node_data.qualified_name,
                    &node_data.value,
                );
                tree.set_attribute_node(target, node)
                    .expect("validated replacement attribute");
                node
            } else {
                slot
            };
            tree.set_attribute_node_materialized(node, materialized);
            mapping.push((old, node));
        }
        if !record.shadow {
            if let Some(parent) = record.parent {
                tree.append_child(nodes[parent], target)
            }
        }
        nodes.push(target);
    }
    nodes[0]
}

const SHADOW_ROOT_ADOPTED: &str = "A shadow root cannot be adopted";

// Every already-visible node remains the SAME V8 object. Uncached handles are
// reconstructed in the destination tree; source cache entries cannot alias them.
pub fn adopt<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
    node: v8::Local<'s, v8::Object>,
) -> Result<v8::Local<'s, v8::Object>, &'static str> {
    let target_id = dom_id_of(scope, document);
    let source_id = dom_id_of(scope, node);
    let source_handle = handle_of(scope, node).ok_or("Illegal invocation")?;
    {
        let _target = DomScope::for_object(scope, document);
        let root = handle_of(scope, document).ok_or("Illegal invocation")?;
        if !matches!(with_tree(|tree| tree.node_type_id(root)), Some(1 | 9)) {
            return Err("Illegal invocation");
        }
    }
    let source = {
        let _source = DomScope::for_object(scope, node);
        if with_tree(|tree| tree.is_shadow_root(source_handle)).unwrap_or(false) {
            return Err(SHADOW_ROOT_ADOPTED);
        }
        if source_id != target_id {
            document_stream::check_adoption(source_handle)?;
        }
        html_popover::attribute_node_change(scope, source_handle, None);
        with_tree_mut(|tree| capture(tree, source_handle)).ok_or("Node tree unavailable")??
    };
    let (source_parent, removed_focus) = {
        let _source = DomScope::for_object(scope, node);
        let parent = with_tree(|tree| tree.parent(source_handle))
            .flatten()
            .map(|handle| wrap(scope, handle));
        (parent, focus_removal_begin(scope, source_handle, true))
    };
    #[cfg(feature = "host-internals")]
    let host_removal = match frame_removal::before_removal_checked(scope, node, true, removed_focus)
    {
        Ok(called) => called,
        Err(()) => return Err(frame_removal::HOST_REMOVAL_ABORTED),
    };
    #[cfg(not(feature = "host-internals"))]
    let host_removal = false;
    let (source_id, source_handle, source) = if removed_focus.is_some() || host_removal {
        let revalidated = (|| {
            let _source = DomScope::for_object(scope, node);
            let owner = dom_id_of(scope, node);
            let handle = handle_of(scope, node).ok_or("Illegal invocation")?;
            let parent = source_parent
                .filter(|&parent| dom_id_of(scope, parent) == owner)
                .and_then(|parent| handle_of(scope, parent));
            if with_tree(|tree| tree.parent(handle)).flatten() != parent
                || (source_parent.is_some() && parent.is_none())
            {
                return Err("NotFoundError");
            }
            if owner != target_id {
                document_stream::check_adoption(handle)?;
            }
            let source =
                with_tree_mut(|tree| capture(tree, handle)).ok_or("Node tree unavailable")??;
            Ok((owner, handle, source))
        })();
        match revalidated {
            Ok(value) => value,
            Err(error) => {
                let focus_removed = removed_focus.is_some();
                if let Some(focus) = removed_focus {
                    focus_removal_end(scope, focus);
                }
                if error == "NotFoundError" && !scope.is_execution_terminating() {
                    let message = if focus_removed {
                        "Failed to execute 'adoptNode' on 'Document': The node to be removed is no longer a child of this node. Perhaps it was moved in a 'blur' event handler?"
                    } else {
                        "Failed to execute 'adoptNode' on 'Document': The node to be removed is no longer a child of this node. Perhaps it was moved in a lifecycle event handler?"
                    };
                    throw_dom_error(scope, "NotFoundError", message);
                }
                return Err(error);
            }
        }
    } else {
        (source_id, source_handle, source)
    };
    if source_id == target_id {
        let _source = DomScope::for_object(scope, node);
        detach_adopted_source(scope, source_handle);
        if let Some(focus) = removed_focus {
            focus_removal_end(scope, focus);
        }
        return Ok(node);
    }
    custom_elements::adopting(scope, node);
    let mapping = {
        let _target = DomScope::for_object(scope, document);
        let mut mapping = Vec::new();
        // These attributes/children are construction, not guest mutations. A
        // source-removal flush must not publish target wrappers before transfer.
        mutation_observers::quiet(scope, |_| {
            with_tree_mut(|tree| materialize(tree, source, None, &mut mapping))
                .ok_or("Document tree unavailable")
        })?;
        mapping
    };
    let (
        cache,
        styles,
        listeners,
        nonces,
        modes,
        handlers,
        scripts,
        custom_states,
        checked_states,
        input_flags,
    ) = {
        let _source = DomScope::for_object(scope, node);
        detach_adopted_source(scope, source_handle);
        let mut cache = Vec::new();
        let mut nonces = Vec::new();
        let mut scripts = Vec::new();
        let mut modes = Vec::new();
        DOM.with(|dom| {
            let mut dom = dom.borrow_mut();
            // invariant: natives run under the DomScope of an installed DOM
            let state = dom.as_mut().unwrap();
            for (old, new) in &mapping {
                state.checked_radios.remove(old);
                if let Some(value) = state.cache.remove(old) {
                    cache.push((*new, value));
                }
                if let Some(value) = state.scripts.remove(old) {
                    scripts.push((*new, value));
                }
                if let Some(value) = state.nonces.remove(old) {
                    nonces.push((*new, value));
                }
                if let Some(value) = state.shadow_modes.remove(old) {
                    modes.push((*new, value));
                }
            }
        });
        forget_ownership_for_mapping(scope, &mapping);
        let styles = STYLE.with(|styles| {
            let mut styles = styles.borrow_mut();
            mapping
                .iter()
                .filter_map(|(old, new)| styles.remove(old).map(|value| (*new, value)))
                .collect::<Vec<_>>()
        });
        let listeners = LISTENERS.with(|listeners| {
            let mut listeners = listeners.borrow_mut();
            let keys = listeners
                .keys()
                .filter(|(handle, _)| mapping.iter().any(|(old, _)| old == handle))
                .cloned()
                .collect::<Vec<_>>();
            keys.into_iter()
                .map(|key| {
                    // invariant: value produced by engine code, never page input
                    let new = mapping.iter().find(|(old, _)| old == &key.0).unwrap().1;
                    // invariant: value produced by engine code, never page input
                    let value = listeners.remove(&key).unwrap();
                    ((new, key.1), value)
                })
                .collect::<Vec<_>>()
        });
        if ACTIVE
            .with(|active| *active.borrow())
            .is_some_and(|handle| mapping.iter().any(|(old, _)| old == &handle))
        {
            set_active(None);
        }
        let handlers = event_handlers::take_adopted_sources(&mapping);
        let input_flags = input_members::take_adopted(&mapping);
        let custom_states = with_tree_mut(|tree| {
            mapping
                .iter()
                .map(|(old, new)| {
                    let values = tree.custom_states_utf16(*old);
                    tree.clear_custom_states(*old);
                    // the custom element state (`:defined`) moves with the node (turbo-dom#24)
                    (*new, values, tree.custom_element_state(*old))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
        let checked_states = with_tree_mut(|tree| {
            mapping
                .iter()
                .filter_map(|(old, new)| {
                    let value =
                        tree.form_property(*old, turbo_dom_parser::rtdom::tree::FormProp::Checked)?;
                    tree.clear_form_property(
                        *old,
                        turbo_dom_parser::rtdom::tree::FormProp::Checked,
                    );
                    Some((*new, value))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
        (
            cache,
            styles,
            listeners,
            nonces,
            modes,
            handlers,
            scripts,
            custom_states,
            checked_states,
            input_flags,
        )
    };
    let _target = DomScope::for_object(scope, document);
    event_handlers::restore_adopted_sources(handlers);
    input_members::restore_adopted(input_flags);
    with_tree_mut(|tree| {
        for (node, value) in checked_states {
            tree.set_form_property(
                node,
                turbo_dom_parser::rtdom::tree::FormProp::Checked,
                value,
            );
        }
        for (node, values, element_state) in custom_states {
            for value in values {
                tree.set_custom_state_utf16(node, &value, true);
            }
            if element_state != turbo_dom_parser::rtdom::tree::CustomElementState::Uncustomized {
                tree.set_custom_element_state(node, element_state);
            }
        }
    });
    for (_, node) in &mapping {
        form_checked_state::refresh(*node);
    }
    for (handle, object) in cache {
        let Some(local) = object.to_local(scope) else {
            continue;
        };
        let handle_value = v8::Integer::new_from_unsigned(scope, handle.raw());
        let id = owner_tag(scope, target_id);
        local.set_internal_field(0, handle_value.into());
        local.set_internal_field(1, id.into());
        DOM.with(|dom| {
            dom.borrow_mut()
                .as_mut()
                // invariant: natives run under the DomScope of an installed DOM
                .unwrap()
                .cache
                .insert(handle, object);
        });
        dom_ownership::observe(scope, handle, local);
        if with_tree(|tree| tree.is_shadow_root(handle)).unwrap_or(false) {
            css_policy::clear_adopted_sheets(scope, local);
        }
    }
    STYLE.with(|state| state.borrow_mut().extend(styles));
    LISTENERS.with(|state| state.borrow_mut().extend(listeners));
    DOM.with(|dom| {
        let mut dom = dom.borrow_mut();
        // invariant: natives run under the DomScope of an installed DOM
        let state = dom.as_mut().unwrap();
        state.scripts.extend(scripts);
        state.nonces.extend(nonces);
        state.shadow_modes.extend(modes);
    });
    template_contents::relocate(scope, node);
    custom_elements::adopted(scope, node);
    image_png::discover(scope, node);
    if let Some(focus) = removed_focus {
        focus_removal_end(scope, focus);
    }
    Ok(node)
}

/// Release each `(old, _)` source handle from the realm's native ownership graph.
fn forget_ownership_for_mapping(scope: &mut v8::PinScope, mapping: &[(Handle, Handle)]) {
    let ownership = DOM.with(|state| {
        state
            .borrow()
            .as_ref()
            .and_then(|state| state.ownership.clone())
    });
    if let Some(ownership) = ownership {
        for (old, _) in mapping {
            ownership.borrow_mut().forget(scope, old.raw());
        }
    }
}

/// Detach the source node from its current owner in the source document scope: pop out of
/// popover state, notify element relations and live ranges, unhook from its parent (or from
/// its owning attribute), and flush observers. The caller must already hold a DomScope on
/// the source document.
fn detach_adopted_source(scope: &mut v8::PinScope, source_handle: Handle) {
    html_popover::attribute_node_change(scope, source_handle, None);
    html_popover::disconnect(scope, source_handle, true);
    element_relations::attribute_node_changed(scope, source_handle);
    range_live::removing(scope, source_handle);
    with_tree_mut(|tree| {
        if let Some(owner) = tree.attribute_owner(source_handle) {
            let _ = tree.remove_attribute_node(owner, source_handle);
        } else if let Some(parent) = tree.parent(source_handle) {
            tree.remove_child(parent, source_handle);
        }
    });
    mutation_observers::flush(scope);
}

// Preserve native node identity and embedder state: no JS remove/insert hooks run.
// Range adjustment follows pre-remove semantics without running JS node hooks.
fn move_node(
    tree: &Tree,
    parent: Handle,
    node: Handle,
    child: Option<Handle>,
) -> Result<Option<Handle>, &'static str> {
    fn root(tree: &Tree, mut node: Handle) -> Handle {
        while let Some(parent) = tree.parent(node).or_else(|| tree.shadow_host(node)) {
            node = parent;
        }
        node
    }
    if root(tree, parent) != root(tree, node) {
        return Err("HierarchyRequestError");
    }
    let mut ancestor = Some(parent);
    while let Some(current) = ancestor {
        if current == node {
            return Err("HierarchyRequestError");
        }
        ancestor = tree.parent(current).or_else(|| tree.shadow_host(current));
    }
    let child = if child == Some(node) {
        tree.next_sibling(node)
    } else {
        child
    };
    if child.is_some_and(|child| tree.parent(child) != Some(parent)) {
        return Err("NotFoundError");
    }
    let kind = tree.node_type_id(node);
    if !matches!(kind, 1 | 3 | 4 | 7 | 8) || tree.parent(node).is_none() {
        return Err("HierarchyRequestError");
    }
    if tree.node_type_id(parent) == 9 {
        validate_move_into_document(tree, parent, kind, child)?;
    }
    Ok(child)
}

/// Validate pre-move invariants when the destination parent is a Document node.
fn validate_move_into_document(
    tree: &Tree,
    parent: Handle,
    kind: u8,
    child: Option<Handle>,
) -> Result<(), &'static str> {
    if matches!(kind, 3 | 4) {
        return Err("HierarchyRequestError");
    }
    if kind == 1 {
        let children = tree.children(parent);
        let reference = child.and_then(|child| children.iter().position(|value| *value == child));
        // Pre-move validity counts the current children, the moved element included
        // (Chrome 156: moving the document element within its document throws).
        if children.iter().any(|child| tree.node_type_id(*child) == 1)
            || reference.is_some_and(|reference| {
                children[reference..]
                    .iter()
                    .any(|child| tree.node_type_id(*child) == 10)
            })
        {
            return Err("HierarchyRequestError");
        }
    }
    Ok(())
}

#[derive(Clone, Default)]
struct NamedRows {
    frames: Vec<Handle>,
    elements: Vec<Handle>,
}

const WINDOW_NAME_INDEX_NODES: usize = 16_384;
const WINDOW_NAME_INDEX_UNITS: usize = 262_144;

#[derive(Default)]
pub(super) struct WindowNames {
    version: Option<u64>,
    overflow: bool,
    rows: std::collections::HashMap<Vec<u16>, NamedRows>,
}

fn named_values(
    tree: &Tree,
    names: &frame_identity::State,
    node: Handle,
) -> (Option<Vec<u16>>, Option<Vec<u16>>, bool) {
    if tree.node_type_id(node) != 1 {
        return (None, None, false);
    }
    let id = tree
        .get_attribute_ns_utf16(node, None, "id")
        .filter(|value| !value.is_empty());
    let tag = tree.local_name(node).unwrap_or("");
    let html = tree.namespace_id(node) == 0;
    let frame = html && matches!(tag, "iframe" | "frame");
    let name = if html && (frame || matches!(tag, "embed" | "form" | "img" | "object")) {
        names
            .target_name(node)
            .filter(|_| frame)
            .map(<[u16]>::to_vec)
            .or_else(|| tree.get_attribute_ns_utf16(node, None, "name"))
            .filter(|value| !value.is_empty())
    } else {
        None
    };
    (id, name, frame)
}

impl WindowNames {
    pub(super) fn invalidate(&mut self) {
        self.version = None;
    }

    fn build(tree: &Tree, names: &frame_identity::State) -> Self {
        let mut result = Self {
            version: Some(tree.version),
            ..Self::default()
        };
        let mut stack = vec![tree.root()];
        let mut nodes = 0usize;
        let mut units = 0usize;
        while let Some(node) = stack.pop() {
            nodes += 1;
            // Avoid cloning an oversized UTF-16 attribute into the index.
            if names
                .target_name(node)
                .is_some_and(|name| name.len() > WINDOW_NAME_INDEX_UNITS)
                || ["id", "name"].into_iter().any(|name| {
                    tree.get_attribute_ns_borrowed(node, None, name)
                        .is_some_and(|value| value.len() > WINDOW_NAME_INDEX_UNITS)
                })
            {
                result.overflow = true;
                result.rows.clear();
                break;
            }
            let (id, name, frame) = named_values(tree, names, node);
            units = units
                .saturating_add(id.as_ref().map_or(0, Vec::len))
                .saturating_add(name.as_ref().map_or(0, Vec::len));
            if nodes > WINDOW_NAME_INDEX_NODES || units > WINDOW_NAME_INDEX_UNITS {
                result.overflow = true;
                result.rows.clear();
                break;
            }
            if let Some(id) = &id {
                result
                    .rows
                    .entry(id.clone())
                    .or_default()
                    .elements
                    .push(node);
            }
            if let Some(name) = name {
                let row = result.rows.entry(name.clone()).or_default();
                if frame {
                    row.frames.push(node);
                } else if id.as_ref() != Some(&name) {
                    row.elements.push(node);
                }
            }
            let children = tree.children(node);
            if stack.len().saturating_add(children.len()) > WINDOW_NAME_INDEX_NODES {
                result.overflow = true;
                result.rows.clear();
                break;
            }
            stack.extend(
                children
                    .into_iter()
                    .rev()
                    .filter(|child| tree.node_type_id(*child) != 11),
            );
        }
        result
    }
}

// A large document is scanned for the requested name without retaining an
// unbounded index. This preserves exact lookup and document order.
fn scan_window_name(tree: &Tree, key: &[u16], names: &frame_identity::State) -> NamedRows {
    let mut result = NamedRows::default();
    if key.is_empty() {
        return result;
    }
    let mut stack = vec![tree.root()];
    while let Some(node) = stack.pop() {
        if tree.node_type_id(node) != 1 {
            stack.extend(
                tree.children(node)
                    .into_iter()
                    .rev()
                    .filter(|child| tree.node_type_id(*child) != 11),
            );
            continue;
        }
        let matches = |name| {
            let Some(value) = tree.get_attribute_ns_borrowed(node, None, name) else {
                return false;
            };
            if value.contains('\u{fffd}') {
                tree.get_attribute_ns_utf16(node, None, name).as_deref() == Some(key)
            } else {
                value.encode_utf16().eq(key.iter().copied())
            }
        };
        let id_match = matches("id");
        let html = tree.namespace_id(node) == 0;
        let tag = tree.local_name(node).unwrap_or("");
        let frame = html && matches!(tag, "iframe" | "frame");
        let name_match = html
            && (frame || matches!(tag, "embed" | "form" | "img" | "object"))
            && if frame {
                names
                    .target_name(node)
                    .map_or_else(|| matches("name"), |name| name == key)
            } else {
                matches("name")
            };
        if id_match {
            result.elements.push(node);
        }
        if name_match {
            if frame {
                result.frames.push(node);
            } else if !id_match {
                result.elements.push(node);
            }
        }
        stack.extend(
            tree.children(node)
                .into_iter()
                .rev()
                .filter(|child| tree.node_type_id(*child) != 11),
        );
    }
    result
}

fn window_named_rows<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    key: &[u16],
) -> v8::Local<'s, v8::Array> {
    // DOM-DEVIATION:window-named-frame-order
    let standard = dom_conformance(scope).uses_standard(DomDecision::WindowNamedFrameOrder);
    let rows = DOM.with(|dom| {
        let mut dom = dom.borrow_mut();
        let Some(state) = dom.as_mut() else {
            return NamedRows::default();
        };
        if state.window_names.version != Some(state.tree.version) {
            state.window_names = WindowNames::build(&state.tree, &state.frame_identity);
        }
        let mut rows = if state.window_names.overflow {
            scan_window_name(&state.tree, key, &state.frame_identity)
        } else {
            state
                .window_names
                .rows
                .get(key)
                .cloned()
                .unwrap_or_default()
        };
        if !standard {
            rows.frames
                .sort_by_key(|handle| state.frame_identity.name_order(*handle));
        }
        rows
    });
    let frames: Vec<v8::Local<v8::Value>> = rows
        .frames
        .into_iter()
        .map(|node| wrap(scope, node).into())
        .collect();
    let elements: Vec<v8::Local<v8::Value>> = rows
        .elements
        .into_iter()
        .map(|node| wrap(scope, node).into())
        .collect();
    let frames = v8::Array::new_with_elements(scope, &frames);
    let elements = v8::Array::new_with_elements(scope, &elements);
    v8::Array::new_with_elements(scope, &[frames.into(), elements.into()])
}

fn fragment_by_id(tree: &Tree, root: Handle, id: &[u16]) -> Option<Handle> {
    if id.is_empty() {
        return None;
    }
    let scalar = String::from_utf16_lossy(id);
    let mut pending = tree.children(root);
    pending.reverse();
    while let Some(node) = pending.pop() {
        if tree.get_attribute_ns_borrowed(node, None, "id") == Some(scalar.as_str())
            && tree
                .get_attribute_utf16(node, "id")
                .is_some_and(|value| value == id)
        {
            return Some(node);
        }
        // DOM ancestry excludes a nested shadow root and inert template contents.
        pending.extend(tree.children(node).into_iter().rev());
    }
    None
}

/// Handle the `"move"` dispatch: validate the referenced nodes, call `move_node`, update
/// live ranges, insert the moved subtree and run custom-element callbacks. On validation
/// failure `rv` is set to the error name as the JS wrapper expects.
fn dispatch_move_op<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
    node: v8::Local<'s, v8::Object>,
    handle: Handle,
    rv: &mut v8::ReturnValue,
) {
    let Ok(moved) = v8::Local::<v8::Object>::try_from(args.get(2)) else {
        return type_error(scope);
    };
    let Some(moved_handle) = handle_of(scope, moved) else {
        return type_error(scope);
    };
    let mut error =
        (dom_id_of(scope, moved) != dom_id_of(scope, node)).then_some("HierarchyRequestError");
    let reference = if args.get(3).is_null_or_undefined() {
        None
    } else {
        let Ok(child) = v8::Local::<v8::Object>::try_from(args.get(3)) else {
            return type_error(scope);
        };
        let Some(child_handle) = handle_of(scope, child) else {
            return type_error(scope);
        };
        if dom_id_of(scope, child) != dom_id_of(scope, node) {
            error = error.or(Some("NotFoundError"));
        }
        Some(child_handle)
    };
    if error.is_none() {
        match with_tree(|tree| move_node(tree, handle, moved_handle, reference)) {
            Some(Ok(reference)) => {
                perform_move(scope, moved, moved_handle, handle, reference);
            }
            Some(Err(name)) => error = Some(name),
            None => return,
        }
    }
    if let Some(error) = error {
        // invariant: engine-built name, far below V8's string length limit
        rv.set(v8::String::new(scope, error).unwrap().into());
    }
}

/// Apply the validated move: update live ranges, insert the subtree, run custom-element hooks.
fn perform_move<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    moved: v8::Local<'s, v8::Object>,
    moved_handle: Handle,
    handle: Handle,
    reference: Option<Handle>,
) {
    // Only option and optgroup moves need the select-state snapshot. Other nodes
    // keep the existing path and do not pay for a subtree scan.
    let tracks_option = with_tree(|tree| {
        tree.node_type_id(moved_handle) == 1
            && tree.namespace_id(moved_handle) == 0
            && matches!(tree.local_name(moved_handle), Some("option" | "optgroup"))
    })
    .unwrap_or(false);
    let snapshot = if tracks_option {
        let destination = wrap(scope, handle);
        select_element::move_hook(scope, moved, "before", destination.into())
    } else {
        None
    };
    if tracks_option && snapshot.is_none() {
        if !scope.is_execution_terminating() {
            let message = v8::String::new(scope, "Select move state is unavailable").unwrap();
            let error = v8::Exception::error(scope, message);
            scope.throw_exception(error);
        }
        return;
    }
    range_live::removing_preserving_frames(scope, moved_handle);
    let index = with_tree(|tree| {
        let children: Vec<_> = tree
            .children(handle)
            .into_iter()
            .filter(|&child| child != moved_handle)
            .collect();
        reference
            .and_then(|reference| children.iter().position(|&node| node == reference))
            .unwrap_or(children.len())
    })
    .unwrap_or(0);
    range_live::inserting(scope, handle, index, 1);
    with_tree_mut(|tree| tree.insert_before(handle, moved_handle, reference));
    if let Some(snapshot) = snapshot {
        select_element::move_hook(scope, moved, "after", snapshot);
    }
    document_base::moved(moved_handle);
    custom_elements::moved(scope, moved);
}

pub fn dispatch<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    count_crossing();
    let operation = args.get(0).to_rust_string_lossy(scope);
    if operation == "epoch" {
        if let Some(view) = mutation_epoch_view(scope) {
            rv.set(view.into());
        }
        return;
    }
    let Ok(node) = v8::Local::<v8::Object>::try_from(args.get(1)) else {
        return type_error(scope);
    };
    let _dom = DomScope::for_object(scope, node);
    let Some(handle) = handle_of(scope, node) else {
        // A replaced document may still be captured by the old WindowProperties object.
        if operation != "windowNamed" {
            return type_error(scope);
        }
        return;
    };
    let kind = with_tree(|tree| tree.node_type_id(handle)).unwrap_or(0);
    match operation.as_str() {
        "windowNamed" if kind == 9 => {
            let Some(name) = dom_units(scope, args.get(2)) else {
                return;
            };
            let rows = window_named_rows(scope, &name);
            rv.set(rows.into());
        }
        "fragmentById" if kind == 11 => {
            let Some(id) = dom_units(scope, args.get(2)) else {
                return;
            };
            let found = with_tree(|tree| fragment_by_id(tree, handle, &id)).flatten();
            if let Some(found) = found {
                rv.set(wrap(scope, found).into());
            } else {
                rv.set(v8::null(scope).into());
            }
        }
        "normalize" => range_live::normalize(scope, handle),
        "replaceCharacterData" if matches!(kind, 3 | 4 | 7 | 8) => {
            // document_basics.js passes uint() offsets / counts and a string() data.
            let offset = args.get(2).uint32_value(scope).expect("uint offset");
            let count = args.get(3).uint32_value(scope).expect("uint count");
            let data = dom_units(scope, args.get(4)).expect("string data");
            replace_character_data(scope, handle, offset as usize, count as usize, &data);
        }
        "body" if kind == 9 => {
            // HTML's body element: the document element's first html body/frameset child.
            let found = with_tree(|tree| {
                let root = tree
                    .children(handle)
                    .into_iter()
                    .find(|node| tree.node_type_id(*node) == 1)?;
                tree.children(root).into_iter().find(|node| {
                    tree.node_type_id(*node) == 1
                        && tree.namespace_id(*node) == 0
                        && matches!(tree.local_name(*node), Some("body" | "frameset"))
                })
            })
            .flatten();
            rv.set(wrap_opt(scope, found));
        }
        "elementChildren" if matches!(kind, 1 | 9 | 11) => {
            let rows: Vec<Handle> = with_tree(|tree| {
                tree.children(handle)
                    .into_iter()
                    .filter(|node| tree.node_type_id(*node) == 1)
                    .collect()
            })
            .unwrap_or_default();
            // Built whole: no element store reaches a page-patched Array.prototype setter.
            let rows: Vec<v8::Local<v8::Value>> = rows
                .into_iter()
                .map(|row| wrap(scope, row).into())
                .collect();
            rv.set(v8::Array::new_with_elements(scope, &rows).into());
        }
        "xmlVersionDefault" if kind == 9 => {
            if dom_implementation::is_xml_document(scope, node) {
                rv.set(v8::String::new(scope, "1.0").unwrap().into());
            } else {
                rv.set_null();
            }
        }
        "state" if kind == 9 => {
            let existing = DOM.with(|dom| {
                dom.borrow()
                    .as_ref()
                    .and_then(|dom| dom.basics_state.clone())
            });
            let state = if let Some(existing) = existing {
                dom_ownership::local(scope, existing)
            } else {
                let state = v8::Object::new(scope);
                let Some(stored) = dom_ownership::helper_object(scope, state) else {
                    return;
                };
                // invariant: natives run under the DomScope of an installed DOM
                DOM.with(|dom| dom.borrow_mut().as_mut().unwrap().basics_state = Some(stored));
                state
            };
            rv.set(state.into());
        }
        "move" if matches!(kind, 1 | 9 | 11) => {
            dispatch_move_op(scope, &args, node, handle, &mut rv);
        }
        "isXML" if matches!(kind, 1 | 9) => {
            let document = if kind == 9 {
                node
            } else {
                let Some(root) = with_tree(Tree::root) else {
                    return;
                };
                wrap(scope, root)
            };
            let xml = dom_implementation::is_xml_document(scope, document);
            rv.set(v8::Boolean::new(scope, xml).into());
        }
        "qualifiedName" if kind == 1 => {
            let Some(name) = with_tree(|tree| tree.qualified_name_utf16(handle)).flatten() else {
                return;
            };
            rv.set(unit_string(scope, &name).into());
        }
        "createCDATA" if kind == 9 => {
            // createCDATASection converted and validated the data with string().
            let data = dom_units(scope, args.get(2)).expect("string data");
            let node = with_tree_new_node(|tree| tree.create_cdata_section_utf16(&data))
                // invariant: an installed DOM tree is in scope
                .unwrap();
            rv.set(wrap(scope, node).into());
        }
        "createPI" if kind == 9 => {
            // createProcessingInstruction converted and validated both with string().
            let target = dom_units(scope, args.get(2)).expect("string target");
            let data = dom_units(scope, args.get(3)).expect("string data");
            let node =
                with_tree_new_node(|tree| tree.create_processing_instruction_units(&target, &data))
                    // invariant: an installed DOM tree is in scope
                    .unwrap();
            rv.set(wrap(scope, node).into());
        }
        "piTarget" if kind == 7 => {
            let target = with_tree(|tree| {
                tree.processing_instruction_target_utf16(handle)
                    .unwrap_or_default()
            })
            // invariant: an installed DOM tree is in scope
            .unwrap();
            rv.set(unit_string(scope, &target).into());
        }
        "compatMode" if kind == 9 => {
            let mode = with_tree(|tree| tree.compat_mode()).unwrap_or("BackCompat");
            // invariant: engine-built name, far below V8's string length limit
            rv.set(v8::String::new(scope, mode).unwrap().into());
        }
        "doctype" if kind == 9 => {
            let found = with_tree(|tree| {
                tree.children(handle)
                    .into_iter()
                    .find(|node| tree.node_type_id(*node) == 10)
            })
            .flatten();
            rv.set(wrap_opt(scope, found));
        }
        "doctypeFields" if kind == 10 => {
            let fields = with_tree(|tree| {
                [
                    tree.doctype_name_utf16(handle).unwrap_or_default(),
                    tree.doctype_public_id_utf16(handle).unwrap_or_default(),
                    tree.doctype_system_id_utf16(handle).unwrap_or_default(),
                ]
            })
            // invariant: value produced by engine code, never page input
            .unwrap();
            let values = fields
                .each_ref()
                .map(|value| unit_string(scope, value).into());
            rv.set(v8::Array::new_with_elements(scope, &values).into());
        }
        "nonce" if kind == 1 => {
            let value = nonce_units(scope, node).unwrap_or_default();
            rv.set(unit_string(scope, &value).into());
        }
        "setNonce" if kind == 1 => {
            let value = dom_units(scope, args.get(2)).expect("string() nonce");
            DOM.with(|dom| {
                dom.borrow_mut()
                    .as_mut()
                    // invariant: natives run under the DomScope of an installed DOM
                    .unwrap()
                    .nonces
                    .insert(handle, value);
            });
        }
        "import" if kind == 9 => {
            let Ok(source) = v8::Local::<v8::Object>::try_from(args.get(2)) else {
                return type_error(scope);
            };
            match import_document_node(scope, node, source, args.get(3).boolean_value(scope)) {
                Ok(node) => rv.set(node.into()),
                Err(error) => {
                    if let Some(message) = v8::String::new(scope, error) {
                        rv.set(message.into())
                    }
                }
            }
        }
        "adopt" if kind == 9 => {
            let Ok(source) = v8::Local::<v8::Object>::try_from(args.get(2)) else {
                return type_error(scope);
            };
            match adopt(scope, node, source) {
                Ok(node) => rv.set(node.into()),
                #[cfg(feature = "host-internals")]
                Err(frame_removal::HOST_REMOVAL_ABORTED) => return,
                // DOM adopt: a shadow root is a HierarchyRequestError (turbo-dom#137).
                Err(error @ document_stream::ADOPTION_UNSUPPORTED) => {
                    throw_dom_error(scope, "NotSupportedError", error)
                }
                Err(error @ SHADOW_ROOT_ADOPTED) => {
                    throw_dom_error(scope, "HierarchyRequestError", error)
                }
                // invariant: engine-built name, far below V8's string length limit
                Err(error) => rv.set(v8::String::new(scope, error).unwrap().into()),
            }
        }
        _ => type_error(scope),
    }
}
fn type_error(scope: &mut v8::PinScope) {
    let message = v8::String::new(scope, "Illegal invocation").unwrap();
    let error = v8::Exception::type_error(scope, message);
    scope.throw_exception(error);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_name_index_overflow_preserves_exact_order() {
        let mut tree = Tree::parse("<body></body>");
        let body = tree.query_selector("body").unwrap();
        let first = tree.create_element("div");
        tree.set_attribute_utf16(first, "id", &[0xd800]);
        tree.append_child(body, first);
        for _ in 0..WINDOW_NAME_INDEX_NODES {
            let node = tree.create_element("i");
            tree.append_child(body, node);
        }
        let second = tree.create_element("form");
        tree.set_attribute_utf16(second, "name", &[0xd800]);
        tree.append_child(body, second);
        let index = WindowNames::build(&tree, &frame_identity::State::default());
        assert!(index.overflow && index.rows.is_empty());
        assert_eq!(
            scan_window_name(&tree, &[0xd800], &frame_identity::State::default()).elements,
            vec![first, second]
        );
        let mut large = Tree::parse("<body></body>");
        let body = large.query_selector("body").unwrap();
        let node = large.create_element("i");
        large.set_attribute_utf16(node, "id", &vec![b'x' as u16; WINDOW_NAME_INDEX_UNITS + 1]);
        large.append_child(body, node);
        assert!(WindowNames::build(&large, &frame_identity::State::default()).overflow);
        assert_eq!(
            scan_window_name(
                &large,
                &vec![b'x' as u16; WINDOW_NAME_INDEX_UNITS + 1],
                &frame_identity::State::default()
            )
            .elements,
            vec![node]
        );
    }

    #[test]
    fn fragment_id_lookup_is_iterative_and_distinguishes_repaired_scalar_ids() {
        let mut tree = Tree::parse("<body></body>");
        let root = tree.create_document_fragment();
        let mut parent = root;
        for _ in 0..8192 {
            let child = tree.create_element("div");
            tree.append_child(parent, child);
            parent = child;
        }
        tree.set_attribute_utf16(parent, "id", &[0xd800]);
        let replacement = tree.create_element("span");
        tree.set_attribute_utf16(replacement, "id", &[0xfffd]);
        tree.append_child(root, replacement);
        assert_eq!(fragment_by_id(&tree, root, &[0xd800]), Some(parent));
        assert_eq!(fragment_by_id(&tree, root, &[0xfffd]), Some(replacement));
        assert_eq!(fragment_by_id(&tree, root, &[]), None);
    }

    #[test]
    fn native_deep_adoption_snapshot_keeps_shadow_namespace_and_original_units_without_recursion() {
        std::thread::Builder::new()
            .stack_size(512 * 1024)
            .spawn(|| {
                let source = format!("{}x{}", "<div>".repeat(8192), "</div>".repeat(8192));
                let mut tree = Tree::parse(&source);
                let root = tree.query_selector("body").unwrap();
                let node = tree.first_child(root).unwrap();
                let snapshot = capture(&mut tree, node).unwrap();
                assert_eq!(snapshot.len(), 8193);
                let mut target = Tree::parse("<body>");
                let mut mapping = Vec::new();
                let moved = materialize(&mut target, snapshot, None, &mut mapping);
                assert_eq!(mapping.len(), 8193);
                assert_eq!(target.text_content(moved), "x");
                assert_eq!(
                    turbo_dom_parser::rtdom::serialize::serialize_outer_utf16(&target, moved),
                    source.encode_utf16().collect::<Vec<_>>()
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }
    fn check_script(source: &str) {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<!DOCTYPE html><html><head></head><body></body></html>",
        );
        let inert = parse_html_document(scope, "<!doctype html><body>", false);
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "inertDocument").unwrap();
        global.set(scope, key.into(), inert.into());
        let scope = std::pin::pin!(v8::TryCatch::new(scope));
        let scope = &mut scope.init();
        let source = v8::String::new(scope, source).unwrap();
        let result = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
        if result.is_none() {
            let error = scope
                .exception()
                .map(|error| error.to_rust_string_lossy(scope));
            panic!("document fixture failed: {error:?}");
        }
        assert!(result.unwrap().is_true());
        reset();
    }

    #[test]
    fn inert_document_factories_preserve_receiver_ownership_and_control_state() {
        check_script(
            r#"(()=>{
          for(const tag of ['div','input','textarea','select','script','link','canvas','iframe']){
            const node=inertDocument.createElement(tag);node.id='inert-'+tag;
            if(node.ownerDocument!==inertDocument)throw new Error('wrong factory owner '+tag);
            inertDocument.body.append(node);
            if(inertDocument.getElementById(node.id)!==node||document.getElementById(node.id)!==null)throw new Error('factory trees alias');
          }
          const input=inertDocument.getElementById('inert-input');input.value='live';input.setAttribute('value','default');
          if(input.value!=='live'||input.defaultValue!=='default')throw new Error('control wrapper lost');
          let calls=0;const coerced=inertDocument.createElement({toString(){calls++;return 'span';}});
          if(calls!==1||coerced.ownerDocument!==inertDocument||coerced.localName!=='span')throw new Error('tag conversion repeated');
          const borrowed=Document.prototype.createElement.call(inertDocument,'em');
          if(borrowed.ownerDocument!==inertDocument||borrowed.parentNode!==null)throw new Error('borrowed factory owner');
          let converted=false,error;try{Document.prototype.createElement.call({}, {toString(){converted=true;return 'div';}})}catch(caught){error=caught.name}
          if(error!=='TypeError'||converted)throw new Error('brand validation after coercion');
          for(const [run,wanted] of [[()=>inertDocument.createElement(),'TypeError'],[()=>inertDocument.createElement(Symbol('tag')),'TypeError'],[()=>inertDocument.createElement('bad tag'),'InvalidCharacterError']]){let error;try{run()}catch(caught){error=caught.name}if(error!==wanted)throw new Error('factory validation '+error);}
          const nodes=[inertDocument.createTextNode('text'),inertDocument.createComment('comment'),inertDocument.createDocumentFragment(),inertDocument.createElementNS('urn:custom','x:node'),inertDocument.createAttribute('data-test'),inertDocument.createAttributeNS('urn:custom','x:value')];
          if(nodes.some(node=>node.ownerDocument!==inertDocument))throw new Error('other factory ownership');
          return true;
        })()"#,
        );
    }

    #[test]
    fn create_element_uses_dom_element_name_rules_in_html_and_xml() {
        check_script(
            r#"(()=>{
          for (const doc of [document,inertDocument,document.implementation.createDocument(null, '')]) {
            const html=doc.contentType==='text/html';
            for(const name of ['A\u0001','A=','A\u007f',':A','\u0080','\ud800','a\ud800']) {
              const element=doc.createElement(name);
              const expected=html?name.replace(/[A-Z]/g,c=>c.toLowerCase()):name;
              if(element.localName!==expected || element.ownerDocument!==doc)throw Error('valid '+JSON.stringify(name));
            }
            for(const name of ['','9x','A/','A\n',':\u0001','é\u0001']) {
              let result;try{doc.createElement(name)}catch(error){result=error.name}
              if(result!=='InvalidCharacterError')throw Error('invalid '+JSON.stringify(name)+' '+result);
            }
          }
          return true;
        })()"#,
        );
    }

    #[test]
    fn namespace_resolvers_keep_native_node_identity_and_resolution() {
        check_script(
            r#"(()=>{
          const root=inertDocument.documentElement,child=inertDocument.createElementNS('urn:custom','x:node');root.append(child);
          child.setAttributeNS('http://www.w3.org/2000/xmlns/','xmlns:y','urn:declared');
          for(const node of [root,child,inertDocument,child.firstChild||inertDocument.createTextNode('text')])if(document.createNSResolver(node)!==node)throw new Error('resolver identity');
          const resolver=inertDocument.createNSResolver(child);
          if(resolver.lookupNamespaceURI('x')!=='urn:custom'||resolver.lookupNamespaceURI('y')!=='urn:declared'||document.createNSResolver(root).lookupNamespaceURI(null)!=='http://www.w3.org/1999/xhtml')throw new Error('namespace resolution');
          let converted=false;for(const action of [()=>document.createNSResolver(),()=>document.createNSResolver(null),()=>document.createNSResolver({toString(){converted=true;return 'node'}}),()=>Document.prototype.createNSResolver.call({},child)]){let error;try{action()}catch(caught){error=caught.name}if(error!=='TypeError'||converted)throw new Error('resolver brand');}
          return true;
        })()"#,
        );
    }

    #[test]
    fn integrity_reflection_is_branded_and_updates_the_loader_attribute() {
        check_script(
            r#"(()=>{
          for(const [tag,ctor] of [['script',HTMLScriptElement],['link',HTMLLinkElement]]){
            const node=inertDocument.createElement(tag),property=Object.getOwnPropertyDescriptor(ctor.prototype,'integrity');
            if(node.integrity!=='')throw new Error('initial integrity');
            node.integrity='sha384-example';if(node.getAttribute('integrity')!=='sha384-example')throw new Error('loader attribute missing');
            node.setAttribute('integrity','sha256-updated');if(node.integrity!=='sha256-updated')throw new Error('attribute reflection');
            node.integrity=null;if(node.integrity!=='null')throw new Error('DOMString null conversion');
            let calls=0;node.integrity={toString(){calls++;return 'sha512-once';}};if(calls!==1||node.getAttribute('integrity')!=='sha512-once')throw new Error('conversion repeated');
            let converted=false;for(const wrong of [{},document.createElement('div'),document.createElementNS('urn:custom',tag)]){
              let error;try{property.set.call(wrong,{toString(){converted=true;return 'bad';}})}catch(caught){error=caught.name}if(error!=='TypeError'||converted)throw new Error('wrong receiver accepted');
            }
            let error;try{node.integrity=Symbol('bad')}catch(caught){error=caught.name}if(error!=='TypeError'||node.integrity!=='sha512-once')throw new Error('symbol conversion mutated attribute');
            node.removeAttribute('integrity');if(property.get.call(node)!=='')throw new Error('removed integrity');
          }
          return true;
        })()"#,
        );
    }

    #[test]
    fn moves_preserve_native_identity_control_state_focus_listeners_and_order() {
        check_script(
            r#"(()=>{
          const a=document.createElement('section'),b=document.createElement('section'),input=document.createElement('input'),sentinel=document.createElement('span');
          document.body.append(a,b);a.append(input);b.append(sentinel);input.value='live';input.payload={kept:true};input.focus();let events=0;input.addEventListener('probe',()=>events++);
          const children=b.children,result=b.moveBefore(input,sentinel);input.dispatchEvent(new Event('probe'));
          if(result!==undefined||b.firstChild!==input||children[0]!==input||children.length!==2||a.children.length||input.value!=='live'||!input.payload.kept||events!==1||document.activeElement!==input)throw new Error('move lost state');
          b.moveBefore(input,input);if(b.firstChild!==input||input.nextSibling!==sentinel)throw new Error('self reference');
          b.moveBefore(input,null);if(b.lastChild!==input||b.firstChild!==sentinel)throw new Error('append order');
          const host=document.createElement('div');document.body.append(host);const shadow=host.attachShadow({mode:'open'});shadow.moveBefore(input,null);
          if(input.parentNode!==shadow||input.value!=='live'||!input.isConnected)throw new Error('shadow move');
          const f=document.createDocumentFragment(),one=document.createElement('i'),two=document.createElement('b');f.append(one,two);f.moveBefore(two,one);if(f.firstChild!==two)throw new Error('detached root order');
          const comment=document.createComment('kept');document.body.append(comment);document.moveBefore(comment,document.documentElement);if(document.firstChild!==document.doctype||document.doctype.nextSibling!==comment)throw new Error('document comment order');
          return true;
        })()"#,
        );
    }

    #[test]
    fn moves_reject_invalid_roots_references_nodes_and_cycles_before_mutation() {
        check_script(
            r#"(()=>{
          const a=document.createElement('div'),b=document.createElement('div'),c=document.createElement('span'),detached=document.createElement('i');document.body.append(a,b);a.append(c);
          const errors=[];for(const action of [()=>b.moveBefore(detached,null),()=>c.moveBefore(a,null),()=>b.moveBefore(c,document.body),()=>b.moveBefore(document.createDocumentFragment(),null),()=>document.moveBefore(c,null),()=>document.moveBefore(c,document.doctype),()=>b.moveBefore(null,null),()=>b.moveBefore(c),()=>Element.prototype.moveBefore.call({},c,null)])try{action();errors.push('missing')}catch(error){errors.push(error.name)}
          if(JSON.stringify(errors)!==JSON.stringify(['HierarchyRequestError','HierarchyRequestError','NotFoundError','HierarchyRequestError','HierarchyRequestError','HierarchyRequestError','TypeError','TypeError','TypeError']))throw new Error(JSON.stringify(errors));
          if(c.parentNode!==a||a.parentNode!==document.body||b.childNodes.length!==0)throw new Error('invalid move mutated tree');
          const host=document.createElement('div');document.body.append(host);const shadow=host.attachShadow({mode:'open'});try{shadow.moveBefore(host,null);throw new Error('missing')}catch(error){if(error.name!=='HierarchyRequestError')throw error;}
          return true;
        })()"#,
        );
    }

    #[test]
    fn obsolete_document_methods_preserve_contents_and_ignore_arguments_with_real_receiver_checks()
    {
        check_script(
            r#"(()=>{
          inertDocument.body.innerHTML='<p>retained</p>';
          const before=inertDocument.body.innerHTML;
          for(const name of ['clear','captureEvents','releaseEvents']){
            const descriptor=Object.getOwnPropertyDescriptor(Document.prototype,name),fn=descriptor.value;
            if(fn.name!==name||fn.length!==0||!descriptor.enumerable||!descriptor.configurable||!descriptor.writable||Object.hasOwn(fn,'prototype')||!Function.prototype.toString.call(fn).includes('[native code]'))throw new Error('descriptor '+name);
            let hooks=0;const ignored={toString(){hooks++;throw new Error('ignored argument')}};
            if(fn.call(inertDocument,ignored)!==undefined||hooks||inertDocument.body.innerHTML!==before)throw new Error('legacy effects '+name);
            for(const receiver of [{},null,Object.create(Document.prototype)]){
              let denied=false;try{fn.call(receiver)}catch(error){denied=error instanceof TypeError}
              if(!denied)throw new Error('receiver '+name);
            }
          }
          return true;
        })()"#,
        );
    }

    #[test]
    fn unscopables_are_webidl_null_prototype_records_and_aliases_track_documents() {
        check_script(
            r#"(()=>{
          for(const owner of [Document,DocumentFragment,Element,CharacterData,DocumentType]){
            const descriptor=Object.getOwnPropertyDescriptor(owner.prototype,Symbol.unscopables),blocked=descriptor.value;
            if(descriptor.writable||descriptor.enumerable||!descriptor.configurable||Object.getPrototypeOf(blocked)!==null)throw new Error('descriptor '+owner.name);
            for(const name of Object.keys(blocked))if(blocked[name]!==true)throw new Error('blocked value');
          }
          let append='outer';with(document){if(append!=='outer')throw new Error('with document');}
          const body=document.body;let remove='outer';with(body){if(remove!=='outer')throw new Error('with element');}
          if(document.webkitHidden!==document.hidden||document.webkitVisibilityState!==document.visibilityState||document.webkitFullscreenElement!==document.fullscreenElement||document.webkitCurrentFullScreenElement!==document.fullscreenElement||document.webkitIsFullScreen!==false)throw new Error('aliases');
          let denied=false;try{Object.getOwnPropertyDescriptor(Document.prototype,'webkitHidden').get.call({});}catch(error){denied=error instanceof TypeError;}if(!denied)throw new Error('brand');
          return true;
        })()"#,
        );
    }
    #[test]
    fn readonly_collection_writes_match_chrome_strict_and_reflect_modes() {
        check_script(
            r#"(()=>{
          document.body.innerHTML='<div id="root"><i id="named"></i></div><form><input name="field"></form><select><option></option></select>';
          const root=document.getElementById('root'), lists=[root.children,root.childNodes,root.querySelectorAll('i'),document.querySelector('form').elements];
          for(const list of lists){
            for(const key of ['0','9','4294967294']){
              const before=list[key];
              list[key]='loose';if(list[key]!==before)throw Error('loose index '+key);
              let denied=false;try{(function(){'use strict';list[key]='strict'})()}catch(e){denied=e instanceof TypeError}if(!denied)throw Error('strict index '+key);
              if(!Reflect.set(list,key,'reflect')||list[key]!==before)throw Error('reflect index '+key);
              denied=false;try{Object.defineProperty(list,key,{value:'defined'})}catch(e){denied=e instanceof TypeError}if(!denied)throw Error('define index '+key);
              if(!Reflect.defineProperty(list,key,{value:'defined'})||list[key]!==before)throw Error('reflect define '+key);
            }
            list['4294967295']='own';if(list['4294967295']!=='own')throw Error('ordinary key');
          }
          const html=root.children,original=html.named;
          let denied=false;try{(function(){'use strict';html.named='x'})()}catch(e){denied=e instanceof TypeError}if(!denied||html.named!==original)throw Error('named strict');
          if(!Reflect.set(html,'named','x')||html.named!==original)throw Error('named reflect');
          html.future='own';const child=document.createElement('i');child.id='future';root.append(child);
          if(html.future!=='own'||html.namedItem('future')!==child)throw Error('expando remains');
          const options=document.querySelector('select').options;options[0]=new Option('changed');if(options[0].text!=='changed')throw Error('options setter');
          const RealTypeError=TypeError;let touched=false;globalThis.TypeError=function(){touched=true};
          try{let caught;try{(function(){'use strict';html[0]=1})()}catch(e){caught=e}if(!(caught instanceof RealTypeError)||touched)throw Error('patched TypeError');}finally{globalThis.TypeError=RealTypeError}
          return true;
        })()"#,
        );
    }
    #[test]
    fn node_list_iterable_methods_are_captured_array_methods() {
        check_script(
            r#"(()=>{
          for(const name of ['entries','keys','values','forEach']){
            const desc=Object.getOwnPropertyDescriptor(NodeList.prototype,name);
            if(desc.value!==Array.prototype[name]||!desc.writable||!desc.enumerable||!desc.configurable)throw Error('method '+name);
          }
          const iterator=Object.getOwnPropertyDescriptor(NodeList.prototype,Symbol.iterator);
          if(iterator.value!==Array.prototype.values||!iterator.writable||iterator.enumerable||!iterator.configurable)throw Error('iterator descriptor');
          const fake={0:'x',length:1};if([...NodeList.prototype.values.call(fake)].join()!=='x')throw Error('generic values');
          let result='';NodeList.prototype.forEach.call(fake,value=>result+=value);if(result!=='x')throw Error('generic forEach');
          const saved=Array.prototype.values;try{Array.prototype.values=()=>{throw Error('patched')};if(NodeList.prototype.values!==saved)throw Error('captured identity');}finally{Array.prototype.values=saved}
          return true;
        })()"#,
        );
    }
    #[test]
    fn window_names_survive_repeated_install() {
        crate::browser_env::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html_checked(scope, "<body><div id=first></div>");
        let save = v8::String::new(
            scope,
            "globalThis.retiredProps=Object.getPrototypeOf(Window.prototype)",
        )
        .unwrap();
        v8::Script::compile(scope, save, None)
            .unwrap()
            .run(scope)
            .unwrap();
        install_independent_html_checked(scope, "<body><div id=second></div>");
        let source = v8::String::new(scope, "window.second===document.getElementById('second') && window.first===undefined && retiredProps.first===undefined && retiredProps.second===undefined && (()=>{try{DocumentFragment.prototype.querySelector.call({},'x');return false}catch(e){return e instanceof TypeError}})()").unwrap();
        assert!(v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .is_true());
        reset();
    }

    #[test]
    fn window_named_properties_follow_live_document_without_guest_hooks() {
        check_script(
            r#"(()=>{
          document.body.innerHTML='<div id="alpha"></div><div id="dupe"></div><span id="dupe"></span><div name="plainname"></div><form name="formname"></form><template><div id="intemplate"></div></template><div id="shadowhost"></div>';
          const alpha=document.getElementById('alpha'),props=Object.getPrototypeOf(Window.prototype);
          document.getElementById('shadowhost').attachShadow({mode:'open'}).innerHTML='<div id="inshadow"></div>';
          if(window.alpha!==alpha||globalThis.alpha!==alpha||Function('return alpha')()!==alpha)throw Error('single id');
          if(window.plainname!==undefined||window.formname!==document.querySelector('form')||window.intemplate!==undefined||window.inshadow!==undefined)throw Error('eligibility');
          const d=Object.getOwnPropertyDescriptor(props,'alpha');if(!d||d.value!==alpha||!d.writable||d.enumerable||!d.configurable||Reflect.ownKeys(props).includes('alpha'))throw Error('descriptor');
          if(Object.create(props).alpha!==alpha||Reflect.deleteProperty(props,'alpha')!==false)throw Error('prototype semantics');
          let strict=false;try{(function(){'use strict';props.alpha=1})()}catch(e){strict=e instanceof TypeError}if(!strict||props.alpha!==alpha)throw Error('prototype assignment');
          let defined=false;try{Object.defineProperty(props,'alpha',{value:1})}catch(e){defined=e instanceof TypeError}if(!defined||!Reflect.defineProperty(props,'alpha',{value:1})||props.alpha!==alpha)throw Error('prototype definition');
          const all=window.dupe;if(!(all instanceof HTMLCollection)||all!==window.dupe||all.length!==2)throw Error('collection');
          const second=all[1];second.remove();if(all.length!==1||window.dupe!==all[0])throw Error('live removal');document.body.append(second);if(all.length!==2||window.dupe!==all)throw Error('live reinsertion');
          window.alpha=42;if(window.alpha!==42||!Object.hasOwn(window,'alpha'))throw Error('own masking');delete window.alpha;if(window.alpha!==alpha)throw Error('unmask');
          const original=Element.prototype.getAttribute;let touched=false;try{Element.prototype.getAttribute=function(){touched=true;throw Error('guest')};if(window.alpha!==alpha||touched)throw Error('guest hook')}finally{Element.prototype.getAttribute=original}
          document.body.insertAdjacentHTML('beforeend','<section id="freshnamed"></section>');
          const savedSet=Object.setPrototypeOf,savedHas=WeakSet.prototype.has;try{Object.setPrototypeOf=WeakSet.prototype.has=function(){throw Error('hostile prototype')};if(window.freshnamed.localName!=='section')throw Error('fresh projection')}finally{Object.setPrototypeOf=savedSet;WeakSet.prototype.has=savedHas}

          const weird=document.createElement('i');weird.id='\uD800';document.body.append(weird);if(window['\uD800']!==weird)throw Error('UTF-16');
          alpha.id='changed';if(window.alpha!==undefined||window.changed!==alpha)throw Error('invalidation');
          const other=document.implementation.createHTMLDocument('');other.adoptNode(alpha);if(window.changed!==undefined)throw Error('adoption invalidation');
          document.open();document.write('<body><div id="afterwrite"></div></body>');document.close();if(window.dupe!==undefined||window.afterwrite!==document.getElementById('afterwrite'))throw Error('document replacement');
          return true;
        })()"#,
        );
    }

    #[test]
    fn public_move_and_adopt_validate_real_node_arguments_without_mutation() {
        check_script(
            r#"(()=>{
          const moved=document.createElement('span');document.body.append(moved);
          for(const reference of [1,{},Symbol('reference')]){
            let error;try{document.body.moveBefore(moved,reference)}catch(caught){error=caught.name}
            if(error!=='TypeError'||moved.parentNode!==document.body)throw Error('move reference validation');
          }
          for(const value of [null,1,Symbol('node')]){
            let error;try{document.adoptNode(value)}catch(caught){error=caught.name}
            if(error!=='TypeError')throw Error('adopt argument validation');
          }
          const xml=document.implementation.createDocument(null,'');
          const doctype=document.implementation.createDocumentType('root','','');xml.append(doctype);
          let error;try{xml.moveBefore(doctype,null)}catch(caught){error=caught.name}
          if(error!=='HierarchyRequestError'||xml.firstChild!==doctype||xml.childNodes.length!==1)throw Error('doctype move validation');
          return true;
        })()"#,
        );
    }

    #[test]
    fn same_document_adoption_blurs_before_detaching_the_focused_control() {
        check_script(
            r#"(()=>{
          const input=document.createElement('input');document.body.append(input);input.focus();
          if(document.activeElement!==input)throw Error('focus setup');
          const events=[];input.addEventListener('blur',()=>events.push('blur'));input.addEventListener('focusout',()=>events.push('focusout'));
          const adopted=document.adoptNode(input);
          if(adopted!==input||input.ownerDocument!==document||input.parentNode!==null)throw Error('same-document adoption identity');
          if(document.activeElement!==document.body||events.join(',')!=='blur,focusout')throw Error('adoption focus cleanup');
          return true;
        })()"#,
        );
    }

    #[test]
    fn window_named_lookup_keeps_element_identity_after_unit_budget_overflow() {
        check_script(
            r#"(()=>{
          const first=document.createElement('div'),second=document.createElement('form'),frame=document.createElement('iframe');
          const firstKey='x'.repeat(140000),secondKey='y'.repeat(140000);
          first.id=firstKey;second.name=secondKey;frame.id='covered-frame';document.body.append(first,second,frame);
          if(window[firstKey]!==first||window[secondKey]!==second)throw Error('overflow element lookup');
          if(window['covered-frame']!==frame)throw Error('overflow id-named frame element');
          if(window['']!==undefined)throw Error('empty named lookup');
          second.remove();if(window[secondKey]!==undefined||window[firstKey]!==first)throw Error('overflow index invalidation');
          return true;
        })()"#,
        );
    }

    #[test]
    fn cross_document_adoption_clears_focus_reentered_inside_the_moved_subtree() {
        check_script(
            r#"(()=>{
          const root=document.createElement('div'),first=document.createElement('input'),second=document.createElement('input');
          root.append(first,second);document.body.append(root);first.focus();
          let reentered=false;first.addEventListener('blur',()=>{second.focus();reentered=document.activeElement===second},{once:true});
          const target=document.implementation.createHTMLDocument('');
          if(target.adoptNode(root)!==root||!reentered)throw Error('reentrant adoption setup');
          if(root.parentNode!==null||first.ownerDocument!==target||second.ownerDocument!==target)throw Error('adopted identities');
          if(document.activeElement!==document.body||target.activeElement!==target.body)throw Error('adoption leaked focused subtree');
          target.body.append(root);
          if(target.activeElement!==target.body||root.firstChild!==first||root.lastChild!==second)throw Error('adopted focus and topology');
          return true;
        })()"#,
        );
    }

    #[test]
    fn document_move_rejects_an_element_before_a_doctype_without_mutating_the_tree() {
        let mut tree = Tree::empty_xml_document();
        let root = tree.root();
        let doctype = tree.create_document_type("root", "", "");
        tree.append_child(root, doctype);
        assert_eq!(
            validate_move_into_document(&tree, root, 1, Some(doctype)),
            Err("HierarchyRequestError")
        );
        assert_eq!(tree.children(root), vec![doctype]);
        assert_eq!(validate_move_into_document(&tree, root, 1, None), Ok(()));
        assert_eq!(tree.children(root), vec![doctype]);
    }

    #[test]
    fn window_name_scan_separates_named_frames_from_id_elements() {
        let mut tree = Tree::parse("<body><iframe name='target'></iframe><div id='target'></div><form name='target'></form></body>");
        let rows = scan_window_name(
            &tree,
            &"target".encode_utf16().collect::<Vec<_>>(),
            &frame_identity::State::default(),
        );
        assert_eq!(rows.frames, vec![tree.query_selector("iframe").unwrap()]);
        assert_eq!(
            rows.elements,
            vec![
                tree.query_selector("div").unwrap(),
                tree.query_selector("form").unwrap()
            ]
        );
    }

    #[test]
    fn native_nonce_copy_and_document_adoption_refuse_wrong_host_objects() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<!doctype html><body><script nonce='secret'></script></body>",
        );
        let source = v8::String::new(scope, "document.querySelector('script')").unwrap();
        let script = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let plain = v8::Object::new(scope);
        copy_nonces(scope, plain, script, true);
        copy_nonces(scope, script, plain, true);
        assert_eq!(nonce(scope, script).as_deref(), Some("secret"));
        assert!(nonce(scope, plain).is_none());
        let source = v8::String::new(scope, "document.createTextNode('text')").unwrap();
        let text = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_object(scope)
            .unwrap();
        assert_eq!(adopt(scope, text, script), Err("Illegal invocation"));
        assert_eq!(nonce(scope, script).as_deref(), Some("secret"));
        reset();
    }

    #[test]
    fn named_rows_without_an_installed_document_are_empty() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::plain_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        let rows = window_named_rows(scope, &[b'x' as u16]);
        assert_eq!(rows.length(), 2);
        for index in 0..2 {
            let value = rows.get_index(scope, index).unwrap();
            let value = v8::Local::<v8::Array>::try_from(value).unwrap();
            assert_eq!(value.length(), 0);
        }
        reset();
    }

    #[test]
    fn document_bridge_rejects_bad_import_and_name_inputs_without_mutating_owner() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<!doctype html><body><i id='kept'>ok</i></body>",
        );
        let callback = v8::Function::new(scope, dispatch).unwrap();
        let global = context.global(scope);
        let name = v8::String::new(scope, "documentBridge").unwrap();
        assert_eq!(global.set(scope, name.into(), callback.into()), Some(true));
        let source = v8::String::new(
            scope,
            r#"(()=>{
          const before=document.body.innerHTML,errors=[];
          for(const call of [
            ()=>documentBridge('body',null),
            ()=>documentBridge('import',document,17,false),
            ()=>documentBridge('windowNamed',document,Symbol('bad'))
          ]){try{call();errors.push('accepted')}catch(error){errors.push(error.name)}}
          return errors.every(name=>name==='TypeError')&&errors.length===3&&
            documentBridge('body',document)===document.body&&document.body.innerHTML===before;
        })()"#,
        )
        .unwrap();
        assert!(v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .is_true());
        reset();
    }
}
