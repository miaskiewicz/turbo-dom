//! Abnormal host-injected hook failures, not public Chrome query-time reachability.
use super::*;
use crate::host_internals::{prepare_selector, SelectorPreparationError};

fn eval<'s>(scope: &mut v8::PinScope<'s, '_>, text: &str) -> v8::Local<'s, v8::Value> {
    let source = v8::String::new(scope, text).unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
}

fn hook(scope: &mut v8::PinScope, source: &str) {
    let callback = eval(scope, source);
    let callback = v8::Local::<v8::Function>::try_from(callback).unwrap();
    scope
        .get_current_context()
        .set_slot(std::rc::Rc::new(InterestHook(v8::Weak::new(
            scope, callback,
        ))));
}

fn page(test: impl FnOnce(&mut v8::PinScope)) {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><button id=target></button>",
    );
    let _owner = DomScope::enter(context.get_slot::<DomContextId>().unwrap().0);
    eval(
        scope,
        "globalThis.hooks=0;globalThis.reports=0;globalThis.conversions=0;\
        globalThis.originalError=new TypeError('private-interest-sentinel');\
        globalThis.queryReceiver=document.getElementById('target');",
    );
    hook(
        scope,
        "((kind)=>{if(kind==='sources'||kind==='targets'){hooks++;throw originalError}})",
    );
    set_engaged(scope, true);
    test(scope);
    reset();
}

fn assert_original_error(scope: &mut v8::PinScope, query: &str) {
    let result = eval(
        scope,
        &format!(
            r#"JSON.stringify((()=>{{
        const selector={{toString(){{conversions++;return ':interest-source'}}}};
        try {{{query};return ['completed']}} catch(e) {{
            return [e===originalError,e.name,e.message,e instanceof TypeError,hooks,reports,conversions];
        }}
    }})())"#
        ),
    );
    assert_eq!(
        result.to_rust_string_lossy(scope),
        r#"[true,"TypeError","private-interest-sentinel",true,1,1,1]"#
    );
}

#[test]
fn invalidating_report_propagates_original_error_once() {
    for query in [
        "document.querySelector(selector)",
        "document.querySelectorAll(selector)",
        "queryReceiver.matches(selector)",
        "queryReceiver.closest(selector)",
        "queryReceiver.webkitMatchesSelector(selector)",
    ] {
        page(|scope| {
            eval(scope, "onerror=()=>{reports++;document.body.setAttribute('data-report',String(reports));return true}");
            assert_original_error(scope, query);
        });
    }
}

#[test]
fn stable_report_preserves_two_reports_and_null() {
    page(|scope| {
        eval(scope, "onerror=()=>{reports++;return true}");
        let result = eval(
            scope,
            r#"JSON.stringify([
            document.querySelector({toString(){conversions++;return ':interest-source'}}),
            hooks,reports,conversions])"#,
        );
        assert_eq!(result.to_rust_string_lossy(scope), "[null,2,2,1]");
    });
}

fn gc(scope: &mut v8::PinScope, _: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
    scope.low_memory_notification();
}

#[test]
fn invalidating_report_adoption_and_gc_preserve_error_and_recovery() {
    page(|scope| {
        let global = scope.get_current_context().global(scope);
        bind_method(scope, global, "__gcReportedError", gc);
        eval(
            scope,
            "globalThis.foreign=document.implementation.createHTMLDocument('foreign');\
            onerror=()=>{reports++;foreign.body.appendChild(foreign.adoptNode(queryReceiver));\
            __gcReportedError();return true}",
        );
        assert_original_error(scope, "queryReceiver.querySelector(selector)");
        assert!(eval(scope, "queryReceiver.ownerDocument===foreign").is_true());
        hook(scope, "(()=>[])");
        let result = eval(scope, "JSON.stringify([queryReceiver.matches('button'),\
            queryReceiver.querySelector(':interest-source'),document.body.children.length,reports])");
        assert_eq!(result.to_rust_string_lossy(scope), "[true,null,0,1]");
    });
}

#[test]
fn reporting_exception_has_priority_over_original_error() {
    page(|scope| {
        eval(
            scope,
            "globalThis.reportingError=new RangeError('reporting-sentinel')",
        );
        let callback = eval(
            scope,
            "(()=>{document.body.setAttribute('data-report','yes');throw reportingError})",
        );
        let callback = v8::Local::<v8::Function>::try_from(callback).unwrap();
        let entry = context_rehydrate::entries()
            .find(|entry| entry.name.ends_with("::ErrorHook"))
            .unwrap();
        let context = scope.get_current_context();
        assert!((entry.set)(scope, context, callback.into()));
        let result = eval(
            scope,
            r#"JSON.stringify((()=>{
            try {document.querySelector(':interest-source');return ['completed']}
            catch(e){return [e===reportingError,e.name,e.message,hooks,reports]}
        })())"#,
        );
        assert_eq!(
            result.to_rust_string_lossy(scope),
            r#"[true,"RangeError","reporting-sentinel",1,0]"#
        );
    });
}

fn terminate(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
    scope.terminate_execution();
    let callback = v8::Local::<v8::Function>::try_from(args.get(0)).unwrap();
    let receiver = v8::undefined(scope).into();
    assert!(callback.call(scope, receiver, &[]).is_none());
}

#[test]
fn strict_exception_and_termination_keep_priority() {
    page(|scope| {
        eval(
            scope,
            "onerror=()=>{reports++;document.body.setAttribute('data-report','yes');return true}",
        );
        let document = eval(scope, "document").to_object(scope).unwrap();
        let original = eval(scope, "originalError");
        {
            v8::tc_scope!(let scope, scope);
            assert_eq!(
                prepare_selector(scope, document, ":interest-source").unwrap_err(),
                SelectorPreparationError::Exception
            );
            assert!(scope.exception().unwrap().strict_equals(original));
            scope.reset();
        }
        assert_eq!(
            eval(scope, "JSON.stringify([hooks,reports])").to_rust_string_lossy(scope),
            "[1,0]"
        );
        let global = scope.get_current_context().global(scope);
        bind_method(scope, global, "__terminateInterestWitness", terminate);
        hook(
            scope,
            "(()=>{__terminateInterestWitness(()=>{});globalThis.afterTermination=true;return []})",
        );
        let source = v8::String::new(scope, "document.querySelector(':interest-source')").unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        {
            v8::tc_scope!(let scope, scope);
            assert!(script.run(scope).is_none());
            assert!(scope.has_terminated());
            scope.cancel_terminate_execution();
            scope.reset();
        }
        assert_eq!(
            eval(
                scope,
                "JSON.stringify([reports,globalThis.afterTermination??false])"
            )
            .to_rust_string_lossy(scope),
            "[0,false]"
        );
    });
}

#[test]
fn reporting_termination_has_priority_over_original_error() {
    page(|scope| {
        let global = scope.get_current_context().global(scope);
        bind_method(scope, global, "__terminateInterestWitness", terminate);
        let callback = eval(
            scope,
            "(()=>{document.body.setAttribute('data-report','yes');\
            __terminateInterestWitness(()=>{});globalThis.afterTermination=true;return null})",
        );
        let callback = v8::Local::<v8::Function>::try_from(callback).unwrap();
        let entry = context_rehydrate::entries()
            .find(|entry| entry.name.ends_with("::ErrorHook"))
            .unwrap();
        let context = scope.get_current_context();
        assert!((entry.set)(scope, context, callback.into()));
        let source = v8::String::new(scope, "document.querySelector(':interest-source')").unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        {
            v8::tc_scope!(let scope, scope);
            assert!(script.run(scope).is_none());
            assert!(scope.has_terminated());
            scope.cancel_terminate_execution();
            scope.reset();
        }
        assert_eq!(
            eval(
                scope,
                "JSON.stringify([hooks,reports,globalThis.afterTermination??false])"
            )
            .to_rust_string_lossy(scope),
            "[1,0,false]"
        );
    });
}
