//! CSS policy host cleanup must not read guest accessors or run during termination.
use super::*;

#[test]
fn policy_private_object_lookup_does_not_invoke_accessor_descriptors() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(
        scope,
        "({ get accessor(){ throw Error('guest accessor'); }, scalar: 1, data: {} })",
    )
    .unwrap();
    let value = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let object = v8::Local::<v8::Object>::try_from(value).unwrap();
    assert!(own_object(scope, object, "accessor").is_none());
    assert!(own_object(scope, object, "scalar").is_none());
    assert!(own_object(scope, object, "missing").is_none());
    assert!(own_object(scope, object, "data").is_some());
    assert!(!scope.has_caught());
}

#[test]
fn adopted_sheet_cleanup_ignores_forged_records_and_execution_termination() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
    let forged = v8::Object::new(scope);
    clear_adopted_sheets(scope, forged);
    let source = v8::String::new(scope, "document.body.attachShadow({mode:'open'})").unwrap();
    let value = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let fresh_shadow = v8::Local::<v8::Object>::try_from(value).unwrap();
    clear_adopted_sheets(scope, fresh_shadow);
    let source = v8::String::new(scope, "1").unwrap();
    let script = v8::Script::compile(scope, source, None).unwrap();
    {
        v8::tc_scope!(let scope, scope);
        scope.terminate_execution();
        assert!(script.run(scope).is_none());
        assert!(scope.has_terminated());
        clear_adopted_sheets(scope, forged);
        assert!(scope.has_terminated());
        scope.cancel_terminate_execution();
        scope.reset();
    }
    crate::browser_env::reset();
}
