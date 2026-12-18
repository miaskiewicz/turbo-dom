//! Invoke Observable callbacks and report exceptions in the callback realm.
use super::*;

pub(super) fn call<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let Ok(callback) = v8::Local::<v8::Function>::try_from(args.get(0)) else {
        return;
    };
    let values = if args.get(2).is_true() {
        vec![args.get(3)]
    } else {
        Vec::new()
    };
    match event_listeners::call_listener(
        scope,
        callback.into(),
        callback.into(),
        args.get(1),
        &values,
        false,
    ) {
        event_listeners::Called::Returned(value) => rv.set(value),
        event_listeners::Called::Threw | event_listeners::Called::Terminated => {}
    }
}

/// Make the native entry that captures the caller before entering JS.
pub(super) fn error_factory(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let Ok(delegate) = v8::Local::<v8::Function>::try_from(args.get(0)) else {
        return;
    };
    let Some(key) = template_data::key(scope, delegate.into()) else {
        return;
    };
    let template = v8::FunctionTemplate::builder(ext!(FunctionCallback, error_entry))
        .data(key)
        .constructor_behavior(v8::ConstructorBehavior::Throw)
        .length(1)
        .build(scope);
    let name = v8::String::new(scope, "error").unwrap();
    template.set_class_name(name);
    template.remove_prototype();
    if let Some(function) = template.get_function(scope) {
        rv.set(function.into());
    }
}

fn error_entry(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let context = scope.get_incumbent_context();
    let global = context.global(scope);
    let Some(Ok(delegate)) =
        template_data::of_call(scope, &args).map(v8::Local::<v8::Function>::try_from)
    else {
        return;
    };
    let count = v8::Integer::new(scope, args.length());
    if let Some(value) = delegate.call(
        scope,
        args.this().into(),
        &[args.get(0), global.into(), count.into()],
    ) {
        rv.set(value);
    }
}

/// Report in the caller realm captured by the native entry.
pub(super) fn report_incumbent(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    let Ok(global) = v8::Local::<v8::Object>::try_from(args.get(1)) else {
        return;
    };
    let Some(context) = global.get_creation_context(scope) else {
        return;
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    custom_elements::report_value(scope, args.get(0));
}

/// Test the V8 Promise brand without invoking guest code.
pub(super) fn is_promise(
    _scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    rv.set_bool(args.get(0).is_promise());
}

/// Attach Promise reactions without consulting guest-visible `then`.
pub(super) fn promise_then(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    let (Ok(promise), Ok(fulfilled), Ok(rejected)) = (
        v8::Local::<v8::Promise>::try_from(args.get(0)),
        v8::Local::<v8::Function>::try_from(args.get(1)),
        v8::Local::<v8::Function>::try_from(args.get(2)),
    ) else {
        return;
    };
    let _ = promise.then2(scope, fulfilled, rejected);
}
