//! Private lifetimes for standalone iframe windows.
use super::*;

const MAX_FRAMES: usize = 4096;
const MAX_WORK: usize = 100_000;
const MAX_GENERATION: u64 = 9_007_199_254_740_991;

struct Entry {
    object: v8::Weak<v8::Object>,
    window: Option<v8::Weak<v8::Object>>,
    generation: u64,
    target_name: Option<Vec<u16>>,
    name_order: u64,
}

impl Entry {
    fn retained(&self) -> bool {
        !self.object.is_empty()
            || self
                .window
                .as_ref()
                .is_some_and(|window| !window.is_empty())
            || self.target_name.is_some()
    }
}

#[derive(Clone, Copy)]
pub(super) struct Parent {
    owner: u64,
    serial: u64,
    handle: Handle,
    generation: u64,
}

#[derive(Default)]
pub(super) struct State {
    frames: HashMap<Handle, Entry>,
    unsupported: bool,
    next_name_order: u64,
}

impl State {
    fn register<'s>(
        &mut self,
        scope: &mut v8::PinScope<'s, '_>,
        handle: Handle,
        object: v8::Local<'s, v8::Object>,
    ) -> Option<u64> {
        self.register_with_limit(scope, handle, object, MAX_FRAMES)
    }

    fn register_with_limit<'s>(
        &mut self,
        scope: &mut v8::PinScope<'s, '_>,
        handle: Handle,
        object: v8::Local<'s, v8::Object>,
        limit: usize,
    ) -> Option<u64> {
        if self.unsupported {
            return None;
        }
        if let Some(entry) = self.frames.get_mut(&handle) {
            if entry.object.is_empty() && entry.retained() {
                entry.object = v8::Weak::new(scope, object);
            }
            if entry.object.to_local(scope) == Some(object) {
                return Some(entry.generation);
            }
        }
        if self.frames.len() >= limit {
            self.frames.retain(|_, entry| entry.retained());
            if self.frames.len() >= limit {
                return None;
            }
        }
        self.frames.insert(
            handle,
            Entry {
                object: v8::Weak::new(scope, object),
                window: None,
                generation: 0,
                target_name: None,
                name_order: 0,
            },
        );
        Some(0)
    }

    fn removing(&mut self, tree: &Tree, removed: Handle) {
        self.removing_with_budget(tree, removed, MAX_WORK);
    }

    fn removing_with_budget(&mut self, tree: &Tree, removed: Handle, mut budget: usize) {
        if self.frames.is_empty() || self.unsupported {
            return;
        }
        self.frames.retain(|_, entry| entry.retained());
        if self.frames.is_empty() || self.unsupported {
            return;
        }
        let mut root = Some(removed);
        let mut connected = false;
        while let Some(node) = root {
            if budget == 0 {
                self.unsupported = true;
                return;
            }
            budget -= 1;
            if node == tree.root() {
                connected = true;
                break;
            }
            root = tree.parent(node).or_else(|| tree.shadow_host(node));
        }
        if !connected {
            return;
        }
        for (&frame, entry) in &mut self.frames {
            let mut cursor = Some(frame);
            while let Some(node) = cursor {
                if budget == 0 {
                    self.unsupported = true;
                    return;
                }
                budget -= 1;
                if node == removed {
                    if entry.generation == MAX_GENERATION {
                        self.unsupported = true;
                        return;
                    }
                    entry.generation += 1;
                    entry.target_name = None;
                    break;
                }
                cursor = tree.parent(node).or_else(|| tree.shadow_host(node));
            }
        }
    }
}

impl State {
    pub(super) fn target_name(&self, handle: Handle) -> Option<&[u16]> {
        self.frames.get(&handle)?.target_name.as_deref()
    }

    pub(super) fn name_order(&self, handle: Handle) -> u64 {
        self.frames
            .get(&handle)
            .filter(|entry| entry.target_name.is_some())
            .map_or(u64::MAX, |entry| entry.name_order)
    }

    fn activate_name(&mut self, handle: Handle, name: Vec<u16>) -> Option<()> {
        let entry = self.frames.get_mut(&handle)?;
        if entry.target_name.is_none() {
            self.next_name_order = self.next_name_order.checked_add(1)?;
            entry.name_order = self.next_name_order;
            entry.target_name = Some(name);
        }
        Some(())
    }
}

// A child Window changes its navigable's name, not the iframe attribute.
pub(super) fn set_name<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let Ok(frame) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    let _owner = DomScope::for_object(scope, frame);
    let Some(handle) = handle_of(scope, frame) else {
        return;
    };
    if args.length() == 1 {
        let name = DOM.with(|state| {
            state.borrow().as_ref().and_then(|state| {
                state
                    .frame_identity
                    .target_name(handle)
                    .map(<[u16]>::to_vec)
            })
        });
        if let Some(name) = name {
            rv.set(unit_string(scope, &name).into());
        }
        return;
    }
    let Some(name) = dom_units(scope, args.get(1)) else {
        return;
    };
    let Some(generation) = args.get(2).number_value(scope) else {
        return;
    };
    DOM.with(|state| {
        let mut state = state.borrow_mut();
        let Some(state) = state.as_mut() else {
            return;
        };
        let Some(entry) = state.frame_identity.frames.get_mut(&handle) else {
            return;
        };
        if entry.generation as f64 == generation && entry.target_name.is_some() {
            entry.target_name = Some(name);
            state.window_names.invalidate();
        }
    });
}

pub(super) fn removing(node: Handle) {
    DOM.with(|state| {
        if let Some(state) = state.borrow_mut().as_mut() {
            state.frame_identity.removing(&state.tree, node);
        }
    });
}

pub(super) fn generation<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let Ok(node) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    if node.is_proxy() {
        return;
    }
    let _owner = DomScope::for_object(scope, node);
    let Some(handle) = handle_of(scope, node) else {
        return;
    };
    let valid = with_tree(|tree| {
        if tree.node_type_id(handle) != 1
            || tree.local_name(handle) != Some("iframe")
            || tree.namespace_uri(handle) != Some("http://www.w3.org/1999/xhtml")
        {
            return Some(false);
        }
        let mut current = Some(handle);
        for _ in 0..MAX_WORK {
            let Some(node) = current else {
                return Some(false);
            };
            if node == tree.root() {
                return Some(true);
            }
            if tree.node_type_id(node) == 11 && tree.shadow_host(node).is_none() {
                return Some(false);
            }
            current = tree.parent(node).or_else(|| tree.shadow_host(node));
        }
        None
    });
    let Some(Some(valid)) = valid else {
        throw_dom_error(scope, "NotSupportedError", "iframe ancestry limit exceeded");
        return;
    };
    if !valid || !document_live(DOM_ID.with(std::cell::Cell::get)) {
        return;
    }
    let generation = DOM.with(|state| {
        state.borrow_mut().as_mut().and_then(|state| {
            let generation = state.frame_identity.register(scope, handle, node)?;
            if state.frame_identity.target_name(handle).is_none() {
                let name = state
                    .tree
                    .get_attribute_ns_utf16(handle, None, "name")
                    .unwrap_or_default();
                state.frame_identity.activate_name(handle, name)?;
                state.window_names.invalidate();
            }
            Some(generation)
        })
    });
    match generation {
        Some(value) => {
            let owner_id = DOM_ID.with(std::cell::Cell::get);
            let Some(context) = DOM_CONTEXTS.with(|contexts| {
                contexts
                    .borrow()
                    .get(&owner_id)
                    .and_then(|context| context.to_local(scope))
            }) else {
                return;
            };
            let owner = v8::BigInt::new_from_u64(scope, owner_id);
            let generation = v8::Number::new(scope, value as f64);
            let window = context.global(scope);
            let Some(serial) = with_dom_state(owner_id, |state| state.serial) else {
                return;
            };
            let serial = v8::BigInt::new_from_u64(scope, serial);
            let token = v8::Array::new_with_elements(
                scope,
                &[
                    owner.into(),
                    generation.into(),
                    window.into(),
                    serial.into(),
                ],
            );
            rv.set(token.into());
        }
        None => throw_dom_error(
            scope,
            "NotSupportedError",
            "iframe lifetime tracking limit exceeded",
        ),
    }
}

/// Private wrapper record shared across realms; page script cannot inspect it.
pub(super) fn record<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let Ok(node) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    if node.is_proxy() || handle_of(scope, node).is_none() {
        return;
    }
    let Some(name) = v8::String::new(scope, "turbo.iframe.realm-record") else {
        return;
    };
    let key = v8::Private::for_api(scope, Some(name));
    if args.length() > 1 {
        let _ = node.set_private(scope, key, args.get(1));
    } else if let Some(value) = node.get_private(scope, key) {
        rv.set(value);
    }
}

/// Bind the new child to the active parent frame without retaining its wrapper.
pub(super) fn bind_child<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    frame: v8::Local<'s, v8::Object>,
    document: v8::Local<'s, v8::Object>,
    window: v8::Local<'s, v8::Object>,
) -> Option<()> {
    let _parent = DomScope::for_object(scope, frame);
    let handle = handle_of(scope, frame)?;
    let owner = DOM_ID.with(std::cell::Cell::get);
    let parent = DOM.with(|state| {
        let mut state = state.borrow_mut();
        let state = state.as_mut()?;
        let generation = state.frame_identity.register(scope, handle, frame)?;
        let entry = state.frame_identity.frames.get_mut(&handle)?;
        entry.window = Some(v8::Weak::new(scope, window));
        Some(Parent {
            owner,
            serial: state.serial,
            handle,
            generation,
        })
    })?;
    let _child = DomScope::for_object(scope, document);
    DOM.with(|state| {
        state
            .borrow_mut()
            .as_mut()
            .map(|state| state.frame_parent = Some(parent))
    })?;
    Some(())
}

/// Check parent generations and connected paths without consulting page properties.
pub(super) fn document_live(mut id: u64) -> bool {
    let mut budget = MAX_WORK;
    loop {
        if budget == 0 {
            return false;
        }
        budget -= 1;
        let Some((active, parent)) =
            with_dom_state(id, |state| (state.browsing_context, state.frame_parent))
        else {
            return false;
        };
        if !active {
            return false;
        }
        let Some(parent) = parent else {
            return true;
        };
        let valid = with_dom_state(parent.owner, |state| {
            if state.serial != parent.serial
                || state.frame_identity.unsupported
                || !state.tree.is_live(parent.handle)
                || state
                    .frame_identity
                    .frames
                    .get(&parent.handle)
                    .is_none_or(|entry| entry.generation != parent.generation)
            {
                return false;
            }
            let mut cursor = Some(parent.handle);
            while let Some(node) = cursor {
                if budget == 0 {
                    return false;
                }
                budget -= 1;
                if node == state.tree.root() {
                    return true;
                }
                if state.tree.node_type_id(node) == 11 && state.tree.shadow_host(node).is_none() {
                    return false;
                }
                cursor = state
                    .tree
                    .parent(node)
                    .or_else(|| state.tree.shadow_host(node));
            }
            false
        })
        .unwrap_or(false);
        if !valid {
            return false;
        }
        id = parent.owner;
    }
}

pub(super) fn parent_frame<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Object>> {
    let id = dom_id_of(scope, document);
    if !document_live(id) {
        return None;
    }
    let parent = with_dom_state(id, |state| state.frame_parent).flatten()?;
    let _owner = DomScope::enter(parent.owner);
    Some(wrap(scope, parent.handle))
}

pub(super) fn child_document<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    frame: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Object>> {
    let _owner = DomScope::for_object(scope, frame);
    let handle = handle_of(scope, frame)?;
    let window = DOM
        .with(|state| {
            state
                .borrow()
                .as_ref()?
                .frame_identity
                .frames
                .get(&handle)?
                .window
                .clone()
        })?
        .to_local(scope)?;
    let name = v8::String::new(scope, "turbo-dom.ownership.window-document")?;
    let key = v8::Private::for_api(scope, Some(name));
    let document = v8::Local::<v8::Object>::try_from(window.get_private(scope, key)?).ok()?;
    document_live(dom_id_of(scope, document)).then_some(document)
}

pub(super) fn frame_element<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let result = v8::Local::<v8::Object>::try_from(args.get(0))
        .ok()
        .and_then(|document| parent_frame(scope, document));
    match result {
        Some(frame) => rv.set(frame.into()),
        None => rv.set(v8::null(scope).into()),
    }
}

/// Recover a live frame realm if its wrapper was collected and recreated.
pub(super) fn existing<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let Ok(frame) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    if frame.is_proxy() {
        return;
    }
    let Some(document) = child_document(scope, frame) else {
        return;
    };
    let Some(context) = document.get_creation_context(scope) else {
        return;
    };
    let window = context.global(scope);
    let values = v8::Array::new_with_elements(scope, &[window.into(), document.into()]);
    rv.set(values.into());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "host-internals")]
    #[test]
    fn failed_host_factory_frame_is_collected_and_its_tracking_entry_is_swept() {
        fn failed_frame(scope: &mut v8::PinScope) -> v8::Weak<v8::Object> {
            v8::scope!(let scope, scope);
            v8::tc_scope!(let scope, scope);
            let value = crate::browser_env::run_engine_script(
                scope,
                r#"
              const frame=document.createElement('iframe');document.body.append(frame);
              const failure=new Error('supplied host factory failed');
              let caught;
              try { __tsNs.makeFrameRealm(frame,globalThis,()=>{throw failure}); }
              catch(error) { caught=error; }
              if(caught!==failure)throw Error('host factory error replaced');
              frame.remove();return frame;
            "#,
            )
            .unwrap();
            v8::Weak::new(scope, v8::Local::<v8::Object>::try_from(value).unwrap())
        }
        crate::browser_env::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html_checked(scope, "<!doctype html><body><div></div>");
        let _document = host_internals::enter_context_document(context).unwrap();
        let frame = failed_frame(scope);
        assert_eq!(
            DOM.with(|state| state.borrow().as_ref().unwrap().frame_identity.frames.len()),
            1
        );
        scope.perform_microtask_checkpoint();
        flush_ownership(scope);
        for _ in 0..3 {
            scope.low_memory_notification();
            flush_ownership(scope);
        }
        assert!(
            frame.is_empty(),
            "failed factory must not root the detached frame"
        );
        crate::browser_env::run_engine_script(scope, "document.querySelector('div').remove()")
            .unwrap();
        assert!(DOM.with(|state| state
            .borrow()
            .as_ref()
            .unwrap()
            .frame_identity
            .frames
            .is_empty()));
        reset();
    }

    #[cfg(feature = "host-internals")]
    #[test]
    fn host_rewrap_of_a_collected_frame_preserves_retired_child_generation() {
        fn detached(scope: &mut v8::PinScope) -> (Handle, v8::Weak<v8::Object>) {
            v8::scope!(let scope, scope);
            let value = crate::browser_env::run_engine_script(scope, r#"
              const frame=document.createElement('iframe');document.body.append(frame);
              const child=frame.contentWindow;globalThis.retainedChildForTest=child;
              // A host may replace the configurable viewport adapter after native setup.
              for(const name of ['innerWidth','innerHeight','outerWidth','outerHeight'])delete child[name];
              frame.remove();return frame;
            "#).unwrap();
            let frame = v8::Local::<v8::Object>::try_from(value).unwrap();
            (
                handle_of(scope, frame).unwrap(),
                v8::Weak::new(scope, frame),
            )
        }
        crate::browser_env::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html_checked(scope, "<!doctype html><body>");
        let _document = host_internals::enter_context_document(context).unwrap();
        let (handle, old_wrapper) = detached(scope);
        scope.perform_microtask_checkpoint();
        flush_ownership(scope);
        for _ in 0..3 {
            scope.low_memory_notification();
            flush_ownership(scope);
        }
        assert!(
            old_wrapper.is_empty(),
            "replaced viewport adapter must not root the removed frame"
        );
        let frame = host_internals::wrap(scope, handle);
        let name = v8::String::new(scope, "restoredFrameForTest").unwrap();
        context
            .global(scope)
            .set(scope, name.into(), frame.into())
            .unwrap();
        let answer=crate::browser_env::run_engine_script(scope,r#"
          document.body.append(restoredFrameForTest);
          const child=restoredFrameForTest.contentWindow;
          retainedChildForTest.name='retired-only-0812';
          return child!==retainedChildForTest&&child.frameElement===restoredFrameForTest&&retainedChildForTest.document.defaultView===null&&retainedChildForTest.frameElement===null&&globalThis['retired-only-0812']===undefined;
        "#).unwrap();
        assert!(answer.is_true());
        reset();
    }

    #[test]
    fn caps_and_generation_exhaustion_fail_closed() {
        crate::browser_env::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        let tree =
            Tree::parse("<div id=holder><iframe id=one></iframe><iframe id=two></iframe></div>");
        let holder = tree.get_element_by_id("holder").unwrap();
        let one = tree.get_element_by_id("one").unwrap();
        let two = tree.get_element_by_id("two").unwrap();
        let a = v8::Object::new(scope);
        let b = v8::Object::new(scope);
        let mut state = State::default();
        assert_eq!(state.register_with_limit(scope, one, a, 1), Some(0));
        assert_eq!(state.register_with_limit(scope, two, b, 1), None);
        assert_eq!(state.register_with_limit(scope, one, a, 1), Some(0));
        state.removing_with_budget(&tree, holder, 0);
        assert!(state.unsupported);
        assert_eq!(state.register_with_limit(scope, one, a, 1), None);

        let mut state = State::default();
        assert_eq!(state.register(scope, one, a), Some(0));
        state.frames.get_mut(&one).unwrap().generation = MAX_GENERATION;
        state.removing(&tree, holder);
        assert!(state.unsupported);
        assert_eq!(state.register(scope, one, a), None);
    }

    #[test]
    fn target_name_0812_is_private_and_bounded_by_context_lifetime() {
        crate::browser_env::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        let tree = Tree::parse("<body><iframe id=one></iframe><iframe id=two></iframe>");
        let one = tree.get_element_by_id("one").unwrap();
        let two = tree.get_element_by_id("two").unwrap();
        let first = v8::Object::new(scope);
        let second = v8::Object::new(scope);
        let mut state = State::default();
        assert_eq!(state.target_name(one), None);
        assert_eq!(state.name_order(one), u64::MAX);
        assert_eq!(state.activate_name(one, vec![65]), None);
        assert_eq!(state.register(scope, one, first), Some(0));
        assert_eq!(state.name_order(one), u64::MAX);
        assert_eq!(state.activate_name(one, vec![0xd800]), Some(()));
        assert_eq!(state.target_name(one), Some([0xd800].as_slice()));
        assert_eq!(state.activate_name(one, vec![66]), Some(()));
        assert_eq!(state.target_name(one), Some([0xd800].as_slice()));
        state.frames.get_mut(&one).unwrap().object = v8::Weak::empty(scope);
        assert_eq!(state.register(scope, one, first), Some(0));
        assert_eq!(state.target_name(one), Some([0xd800].as_slice()));
        assert_eq!(state.register(scope, two, second), Some(0));
        assert_eq!(state.activate_name(two, vec![]), Some(()));
        assert!(state.name_order(one) < state.name_order(two));
        state.removing(&tree, one);
        assert_eq!(state.target_name(one), None);
        assert_eq!(state.name_order(one), u64::MAX);
        state.next_name_order = u64::MAX;
        assert_eq!(state.activate_name(one, vec![67]), None);
        assert_eq!(state.target_name(one), None);
    }
}

#[cfg(test)]
pub(super) fn exhaust_for_test(node: Handle) {
    DOM.with(|state| {
        if let Some(state) = state.borrow_mut().as_mut() {
            state
                .frame_identity
                .removing_with_budget(&state.tree, node, 0);
        }
    });
}
