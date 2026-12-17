//! Host shutdown must leave queued event work inert and keep native checks fail closed.
use super::*;

fn evaluate<'s>(scope: &mut v8::PinScope<'s, '_>, text: &str) -> v8::Local<'s, v8::Value> {
    let source = v8::String::new(scope, text).unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
}

#[test]
fn retired_realm_event_phases_and_signal_subscriptions_are_inert() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
    let values = evaluate(scope, "globalThis.calls=0;addEventListener('late',()=>calls++,true);[new Event('late'),new AbortController().signal,()=>calls++]");
    let values = v8::Local::<v8::Array>::try_from(values).unwrap();
    let event = values
        .get_index(scope, 0)
        .unwrap()
        .to_object(scope)
        .unwrap();
    let signal = values
        .get_index(scope, 1)
        .unwrap()
        .to_object(scope)
        .unwrap();
    let hook = v8::Local::<v8::Function>::try_from(values.get_index(scope, 2).unwrap()).unwrap();
    let signal = v8::Weak::new(scope, signal);
    let hook = v8::Weak::new(scope, hook);
    assert!(!aborted(scope, &signal));
    clear_context(context);
    assert!(aborted(scope, &signal));
    phase(scope, event, true);
    subscription(scope, &signal, &hook, true);
    subscription(scope, &signal, &hook, false);
    assert!(evaluate(scope, "calls === 0").is_true());
    crate::browser_env::clear_context_capabilities(scope);
    crate::browser_env::reset();
    phase(scope, event, false);
    assert!(evaluate(scope, "calls === 0").is_true());
}

#[cfg(feature = "host-internals")]
#[test]
fn host_seeded_fragment_updates_target_matching_and_handler_document_urls() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(
        scope,
        "<!doctype html><body><p id='selected'>target</p></body>",
    );
    assert!(evaluate(
        scope,
        "!document.getElementById('selected').matches(':target')"
    )
    .is_true());
    let document = evaluate(scope, "document").to_object(scope).unwrap();
    assert!(crate::host_internals::seed_primary_document_location(
        scope,
        document,
        "https://example.test/page#selected"
    ));
    assert!(evaluate(scope, "document.getElementById('selected').matches(':target') && document.URL === 'https://example.test/page#selected'").is_true());
    reset();
}

#[test]
fn collected_signal_checks_fail_closed_without_requiring_a_live_wrapper() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_checked(scope);
    let signal = {
        v8::scope!(let inner, scope);
        let signal = evaluate(inner, "new AbortController().signal")
            .to_object(inner)
            .unwrap();
        let weak = v8::Weak::new(inner, signal);
        assert!(!aborted(inner, &weak));
        weak
    };
    for _ in 0..3 {
        scope.low_memory_notification();
    }
    assert!(signal.to_local(scope).is_none());
    assert!(aborted(scope, &signal));
    reset();
}
