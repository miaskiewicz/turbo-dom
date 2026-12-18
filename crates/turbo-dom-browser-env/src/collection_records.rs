//! V8-private Web IDL records follow their owning objects across realms.
//! The isolate retains only a context-free key, never a page's map or functions.
use super::*;
use std::rc::Rc;

struct Records {
    key: v8::Global<v8::Private>,
}
fn initialize(scope: &mut v8::PinScope) {
    if scope.get_slot::<Rc<Records>>().is_some() || scope.is_execution_terminating() {
        return;
    }
    // An isolate made from a startup snapshot keeps the snapshot's key, whichever context
    // first needs it: records on the snapshotted objects of every context stay readable.
    rehydrate(scope, SNAPSHOT_DATA);
    if scope.get_slot::<Rc<Records>>().is_some() {
        return;
    }
    let key = v8::Private::new(scope, None);
    scope.set_slot(Rc::new(Records {
        key: v8::Global::new(scope, key),
    }));
}
/// The isolate data index a startup snapshot carries the record key at (turbo-dom#249):
/// the key is the only isolate data, so it is always index 0. V8 hands isolate data out
/// once per isolate; the key then lives in the isolate slot, shared by every context.
pub(super) const SNAPSHOT_DATA: usize = 0;

/// The isolate's record key, for a startup snapshot to carry (turbo-dom#249).
pub(super) fn key<'s>(scope: &mut v8::PinScope<'s, '_>) -> Option<v8::Local<'s, v8::Private>> {
    let records = scope.get_slot::<Rc<Records>>()?;
    Some(v8::Local::new(scope, &records.key))
}
/// Adopt the record key a startup snapshot carried (its isolate data at `index`), so the
/// records on the snapshotted objects stay readable. A no-op once the isolate has a key.
pub(super) fn rehydrate(scope: &mut v8::PinScope, index: usize) {
    if scope.get_slot::<Rc<Records>>().is_some() {
        return;
    }
    if let Ok(key) = scope.get_isolate_data_from_snapshot_once::<v8::Private>(index) {
        let key = v8::Global::new(scope, key);
        scope.set_slot(Rc::new(Records { key }));
    }
}
pub fn get<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    object: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Value>> {
    if scope.is_execution_terminating() {
        return None;
    }
    let records = scope.get_slot::<Rc<Records>>()?;
    let key = v8::Local::new(scope, &records.key);
    #[cfg(test)]
    tests::reenter_after_local_key(scope, object);
    object
        .get_private(scope, key)
        .filter(|value| !value.is_undefined())
}
/// Platform objects without HTML serialization steps keep their private brand.
pub(super) fn is_uncloneable_platform_object<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    object: v8::Local<'s, v8::Object>,
) -> bool {
    let Some(record) =
        get(scope, object).and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
    else {
        return false;
    };
    let key = v8::String::new(scope, "kind").unwrap();
    let Some(kind) = record
        .get(scope, key.into())
        .filter(|value| value.is_string())
    else {
        return false;
    };
    matches!(
        kind.to_rust_string_lossy(scope).as_str(),
        "URL" | "URLSearchParams" | "TextEncoder" | "TextDecoder"
    )
}
pub fn set<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    object: v8::Local<'s, v8::Object>,
    record: v8::Local<'s, v8::Value>,
) -> bool {
    if scope.is_execution_terminating() {
        return false;
    }
    let Some(records) = scope.get_slot::<Rc<Records>>() else {
        return false;
    };
    let key = v8::Local::new(scope, &records.key);
    object.set_private(scope, key, record) == Some(true)
}
fn get_callback<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    count_crossing();
    // A trusted resource consumer may publish the record during pending delivery.
    // Read after that callback so a stale miss cannot replace its host state.
    mutation_observers::flush(scope);
    if let Ok(object) = v8::Local::<v8::Object>::try_from(args.get(0)) {
        if let Some(value) = get(scope, object) {
            rv.set(value);
        }
    }
}
fn set_callback<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    if let Ok(object) = v8::Local::<v8::Object>::try_from(args.get(0)) {
        set(scope, object, args.get(1));
    }
}
fn image_creation_service_callback<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    if scope.is_execution_terminating() {
        return;
    }
    let Ok(image) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    if let Some(service) = image_creation_service(scope, image) {
        rv.set(service);
    }
}

pub(super) fn image_creation_service<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    image: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Value>> {
    let _owner = DomScope::for_object(scope, image);
    let Some(handle) = handle_of(scope, image) else {
        return None;
    };
    if with_tree(|tree| tree.namespace_id(handle) == 0 && tree.local_name(handle) == Some("img"))
        != Some(true)
    {
        return None;
    }
    let Some(context) = image.get_creation_context(scope) else {
        return None;
    };
    let global = context.global(scope);
    let Some(namespace) = crate_surface::engine_namespace_of(scope, global) else {
        return None;
    };
    let key = v8::String::new(scope, "imageStateService").unwrap();
    let Some(descriptor) = namespace.get_own_property_descriptor(scope, key.into()) else {
        return None;
    };
    let Ok(descriptor) = v8::Local::<v8::Object>::try_from(descriptor) else {
        return None;
    };
    let key = v8::String::new(scope, "value").unwrap();
    if descriptor.has_own_property(scope, key.into()) == Some(true) {
        if let Some(service) = descriptor.get(scope, key.into()) {
            return Some(service);
        }
    }
    None
}

pub(super) fn image_source_changed<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    image: v8::Local<'s, v8::Object>,
) {
    image_service_call(scope, image, "sourceChanged");
}

pub(super) fn image_service_call<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    image: v8::Local<'s, v8::Object>,
    method: &str,
) {
    let Some(service) =
        image_creation_service(scope, image).and_then(|value| value.to_object(scope))
    else {
        return;
    };
    let key = v8::String::new(scope, method).unwrap();
    let Some(callback) = service
        .get(scope, key.into())
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    else {
        return;
    };
    let receiver = v8::undefined(scope);
    callback.call(scope, receiver.into(), &[image.into()]);
}

// The private SVG length factory belongs to the element wrapper's creation realm.
// This callback is captured during engine installation and removed before guest code.
fn svg_length_creation_service_callback<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    if scope.is_execution_terminating() {
        return;
    }
    let Ok(object) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    let Some(context) = object.get_creation_context(scope) else {
        return;
    };
    let Some(namespace) = crate_surface::engine_namespace_of(scope, context.global(scope)) else {
        return;
    };
    let key = v8::String::new(scope, "svgLengthFactory").unwrap();
    let Some(descriptor) = namespace.get_own_property_descriptor(scope, key.into()) else {
        return;
    };
    let Ok(descriptor) = v8::Local::<v8::Object>::try_from(descriptor) else {
        return;
    };
    let value = v8::String::new(scope, "value").unwrap();
    if descriptor.has_own_property(scope, value.into()) == Some(true) {
        if let Some(service) = descriptor.get(scope, value.into()) {
            rv.set(service);
        }
    }
}

pub fn clear(isolate: &mut v8::Isolate) {
    isolate.remove_slot::<Rc<Records>>();
}
pub(super) fn register_platform(scope: &mut v8::PinScope, namespace: v8::Local<v8::Object>) {
    initialize(scope);
    bind_method(scope, namespace, "platformSetRecord", set_callback);
    bind_method(scope, namespace, "platformGetRecord", get_callback);
}
pub fn register(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    initialize(scope);
    bind_method(scope, global, "__getCollectionRecord", get_callback);
    bind_method(scope, global, "__setCollectionRecord", set_callback);
    bind_method(
        scope,
        global,
        "__getSVGLengthCreationService",
        svg_length_creation_service_callback,
    );
    bind_method(
        scope,
        global,
        "__getImageCreationService",
        image_creation_service_callback,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn svg_length_creation_service_rejects_non_objects_and_missing_service() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::plain_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        let callback = v8::Function::new(scope, svg_length_creation_service_callback).unwrap();
        let receiver = v8::undefined(scope).into();
        let values = [v8::null(scope).into(), v8::Object::new(scope).into()];
        for value in values {
            assert!(callback
                .call(scope, receiver, &[value])
                .unwrap()
                .is_undefined());
        }
        assert!(!scope.is_execution_terminating());
    }
    #[test]
    fn image_creation_service_rejects_non_objects_and_unbranded_objects() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        let callback = v8::Function::new(scope, image_creation_service_callback).unwrap();
        let receiver = v8::undefined(scope).into();
        let values = [v8::null(scope).into(), v8::Object::new(scope).into()];
        for value in values {
            assert!(callback
                .call(scope, receiver, &[value])
                .unwrap()
                .is_undefined());
        }
        assert!(!scope.is_execution_terminating());
    }
    thread_local! {
        static REENTER_AFTER_LOCAL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    pub(super) fn reenter_after_local_key<'s>(
        scope: &mut v8::PinScope<'s, '_>,
        object: v8::Local<'s, v8::Object>,
    ) {
        if !REENTER_AFTER_LOCAL.with(|enabled| enabled.replace(false)) {
            return;
        }
        clear(scope);
        initialize(scope);
        scope.low_memory_notification();
        assert!(get(scope, object).is_none());
        let replacement = v8::Integer::new(scope, 23);
        assert!(set(scope, object, replacement.into()));
        assert_eq!(get(scope, object).unwrap().int32_value(scope), Some(23));
    }
    #[test]
    fn nested_get_after_slot_reset_keeps_outer_local_key() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        initialize(scope);
        let object = v8::Object::new(scope);
        let value = v8::Integer::new(scope, 17);
        assert!(set(scope, object, value.into()));
        REENTER_AFTER_LOCAL.with(|enabled| enabled.set(true));
        assert_eq!(get(scope, object).unwrap().int32_value(scope), Some(17));
        assert_eq!(get(scope, object).unwrap().int32_value(scope), Some(23));
        assert!(!REENTER_AFTER_LOCAL.with(std::cell::Cell::get));
        clear(scope);
    }
    #[test]
    fn private_records_ignore_guest_proxy_hooks_and_reset_without_retaining_a_realm() {
        super::super::tests::init_v8();
        let mut isolate = crate::browser_env::tests::new_isolate();
        let context = {
            v8::scope!(let scope,&mut isolate);
            let context = v8::Context::new(scope, Default::default());
            let scope = &mut v8::ContextScope::new(scope, context);
            initialize(scope);
            let code=v8::String::new(scope,"globalThis.hooks=0;[Object.freeze({}),new Proxy({},{get(){hooks++;throw Error('proxy hook');},defineProperty(){hooks++;throw Error('proxy hook');}})]").unwrap();
            let values = v8::Script::compile(scope, code, None)
                .unwrap()
                .run(scope)
                .unwrap()
                .to_object(scope)
                .unwrap();
            for index in 0..2 {
                let object = values
                    .get_index(scope, index)
                    .unwrap()
                    .to_object(scope)
                    .unwrap();
                let value = v8::Integer::new(scope, 17);
                assert!(set(scope, object, value.into()));
                assert_eq!(get(scope, object).unwrap().int32_value(scope), Some(17));
                let key = v8::String::new(scope, "hooks").unwrap();
                assert_eq!(
                    context
                        .global(scope)
                        .get(scope, key.into())
                        .unwrap()
                        .int32_value(scope),
                    Some(0)
                );
            }
            let object = values
                .get_index(scope, 0)
                .unwrap()
                .to_object(scope)
                .unwrap();
            clear(scope);
            assert!(get(scope, object).is_none());
            initialize(scope);
            assert!(get(scope, object).is_none());
            v8::Weak::new(scope, context)
        };
        for _ in 0..3 {
            isolate.low_memory_notification();
        }
        assert!(context.is_empty());
        clear(&mut isolate);
    }
    #[test]
    fn local_private_key_survives_slot_removal_and_gc() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        initialize(scope);
        let object = v8::Object::new(scope);
        let value = v8::Integer::new(scope, 17);
        assert!(set(scope, object, value.into()));
        let old_key = key(scope).unwrap();
        clear(scope);
        scope.low_memory_notification();
        assert_eq!(
            object
                .get_private(scope, old_key)
                .unwrap()
                .int32_value(scope),
            Some(17)
        );
        initialize(scope);
        assert!(get(scope, object).is_none());
        clear(scope);
    }
    #[test]
    fn private_record_lookups_preserve_a_materialized_termination() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        initialize(scope);
        let object = v8::Object::new(scope);
        let value = v8::Integer::new(scope, 7);
        assert!(set(scope, object, value.into()));
        v8::tc_scope!(let scope,scope);
        scope.terminate_execution();
        let code = v8::String::new(scope, "1").unwrap();
        let _ = v8::Script::compile(scope, code, None).and_then(|script| script.run(scope));
        assert!(get(scope, object).is_none());
        assert!(!set(scope, object, value.into()));
        assert!(scope.has_terminated() || scope.is_execution_terminating());
        scope.cancel_terminate_execution();
        scope.reset();
        assert_eq!(get(scope, object).unwrap().int32_value(scope), Some(7));
        clear(scope);
    }
}
