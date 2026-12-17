//! Execution termination (an embedder's watchdog calling `terminate_execution`) while the
//! binding is inside a DOM call: the call unwinds without running further guest code, the
//! DOM change the call made stays made, and once the embedder cancels the termination the
//! realm keeps working. Guest code ends the script through `__terminate()`.
use crate::browser_env::*;

fn terminate(scope: &mut v8::PinScope, _args: v8::FunctionCallbackArguments, _rv: v8::ReturnValue) {
    scope.terminate_execution();
}

thread_local! {
    static WRAPPED: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Terminates, lets the interrupt land in a guest call, then wraps a node that has no
/// wrapper yet: wrapping while terminating yields the global object and caches nothing.
fn wrap_while_terminating(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    scope.terminate_execution();
    let callback = v8::Local::<v8::Function>::try_from(args.get(0)).unwrap();
    let receiver = v8::undefined(scope).into();
    assert!(callback.call(scope, receiver, &[]).is_none());
    assert!(scope.is_execution_terminating());
    let handle = with_tree_mut(|tree| tree.create_element("aside")).unwrap();
    let object = wrap_inner(scope, handle);
    let global = scope.get_current_context().global(scope);
    let cached = DOM.with(|dom| dom.borrow().as_ref().unwrap().cache.contains_key(&handle));
    WRAPPED.with(|wrapped| wrapped.set(Some(object == global && !cached)));
}

/// Run `source` in a fresh page; it must end by termination. Then cancel it and return
/// `after`'s JSON.
fn terminated(html: &str, source: &str, after: &str) -> String {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, html);
    let global = context.global(scope);
    bind_method(scope, global, "__terminate", terminate);
    bind_method(
        scope,
        global,
        "__wrapWhileTerminating",
        wrap_while_terminating,
    );
    {
        v8::tc_scope!(let scope, scope);
        let code = v8::String::new(scope, source).unwrap();
        let result = v8::Script::compile(scope, code, None).unwrap().run(scope);
        assert!(result.is_none(), "{source} completed");
        assert!(scope.has_terminated(), "{source} did not terminate");
        scope.cancel_terminate_execution();
        scope.reset();
    }
    let code = v8::String::new(scope, &format!("JSON.stringify({after})")).unwrap();
    let value = v8::Script::compile(scope, code, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    reset();
    value
}

#[test]
fn wrapping_while_terminating_returns_the_global_and_caches_nothing() {
    WRAPPED.with(|wrapped| wrapped.set(None));
    assert_eq!(
        terminated(
            "<!doctype html><p id=p></p>",
            "globalThis.ran = 0; __wrapWhileTerminating(() => { ran++; }); ran = 99",
            "[ran, document.getElementById('p').id]"
        ),
        r#"[0,"p"]"#
    );
    assert_eq!(WRAPPED.with(|wrapped| wrapped.get()), Some(true));
}

/// A listener that terminates inside dispatchEvent: later listeners do not run.
#[test]
fn termination_inside_dispatch_stops_the_remaining_listeners() {
    assert_eq!(
        terminated(
            "<!doctype html><p id=p></p>",
            "globalThis.log = []; const p = document.getElementById('p'); p.addEventListener('x', () => { log.push(1); __terminate(); log.push('after'); }); p.addEventListener('x', () => log.push(2)); document.body.addEventListener('x', () => log.push(3)); p.dispatchEvent(new Event('x', { bubbles: true })); log.push('end')",
            "log"
        ),
        "[1]"
    );
}

/// A custom element reaction that terminates when a method's [CEReactions] scope ends: the
/// attribute is set, nothing after the reaction runs.
#[test]
fn termination_in_a_method_reaction_keeps_the_mutation() {
    assert_eq!(
        terminated(
            "<!doctype html>",
            "globalThis.log = []; customElements.define('x-term', class extends HTMLElement { static observedAttributes = ['a']; attributeChangedCallback(name, old, value) { log.push(value); if (value === 'stop') __terminate(); } }); globalThis.el = document.body.appendChild(document.createElement('x-term')); el.setAttribute('a', 'stop'); log.push('end')",
            "[log, el.getAttribute('a')]"
        ),
        r#"[["stop"],"stop"]"#
    );
}

/// The same for a setter's reaction (an upgrade the innerHTML setter queued).
#[test]
fn termination_in_a_setter_reaction_keeps_the_mutation() {
    assert_eq!(
        terminated(
            "<!doctype html><div id=host></div>",
            "globalThis.log = []; customElements.define('x-stop', class extends HTMLElement { connectedCallback() { log.push('connected'); __terminate(); } }); globalThis.host = document.getElementById('host'); host.innerHTML = '<x-stop></x-stop><x-stop></x-stop>'; log.push('end')",
            "[log, host.children.length]"
        ),
        r#"[["connected"],2]"#
    );
}

/// An install that runs while the isolate is terminating (an embedder's watchdog fired just
/// before a frame was set up) leaves no projected document and does not panic; once the
/// termination is cancelled, installing again yields a working document.
#[test]
fn install_while_terminating_unwinds() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    {
        v8::tc_scope!(let scope, scope);
        scope.terminate_execution();
        install_with_html(scope, "<!doctype html><p id=p>x</p>");
        scope.cancel_terminate_execution();
        scope.reset();
    }
    reset();
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><p id=p>x</p>");
    let code = v8::String::new(scope, "document.getElementById('p').textContent").unwrap();
    let value = v8::Script::compile(scope, code, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(value, "x");
    reset();
}

/// A realm whose engine namespace was frozen before install (by an embedder's engine
/// script) cannot receive the node projector: the
/// install still completes without panicking and the document is reachable.
#[test]
fn install_into_a_frozen_namespace_degrades_without_panicking() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::run_engine_script(scope, "Object.freeze(__tsNs)").unwrap();
    {
        v8::tc_scope!(let scope, scope);
        install_with_html(scope, "<!doctype html><p id=p>x</p>");
        scope.reset();
    }
    let value = crate::browser_env::run_engine_script(
        scope,
        "return [typeof __tsNs.projectNativeNode, typeof document].join()",
    )
    .unwrap()
    .to_rust_string_lossy(scope);
    assert_eq!(value, "undefined,object");
    reset();
}

/// Arm the test-only watchdog at `checkpoint`, run `source` (which must end by termination),
/// cancel the termination and return `after`'s JSON.
fn at_checkpoint(
    checkpoint: &'static str,
    nested: Option<bool>,
    source: &str,
    after: &str,
) -> String {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><p id=p class=c>x</p>");
    {
        v8::tc_scope!(let scope, scope);
        TERMINATE_AT.with(|at| at.set(Some((checkpoint, nested))));
        let code = v8::String::new(scope, source).unwrap();
        let result = v8::Script::compile(scope, code, None).unwrap().run(scope);
        let armed = TERMINATE_AT.with(|at| at.replace(None));
        assert!(armed.is_none(), "{checkpoint} was never reached");
        assert!(result.is_none(), "{checkpoint}: {source} completed");
        assert!(scope.has_terminated(), "{checkpoint}: no termination");
        scope.cancel_terminate_execution();
        scope.reset();
    }
    let code = v8::String::new(scope, &format!("JSON.stringify({after})")).unwrap();
    let value = v8::Script::compile(scope, code, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    reset();
    value
}

#[test]
fn watchdog_checkpoints_unwind_and_leave_a_working_document() {
    let wrap = "globalThis.made = document.createElement('aside'); globalThis.done = true";
    let wrap_after = "[typeof made, typeof done, document.createElement('aside').localName, document.getElementById('p') === document.getElementById('p')]";
    let method = "const p = document.getElementById('p'); p.setAttribute('data-a', '1'); globalThis.done = true";
    let method_after = "[typeof done, document.getElementById('p').getAttribute('data-a'), document.getElementById('p').hasAttribute('class')]";
    let setter = "const p = document.getElementById('p'); p.id = 'q'; globalThis.done = true";
    let setter_after = "[typeof done, document.querySelector('p').id]";
    let mut rows = Vec::new();
    for (checkpoint, nested, source, after) in [
        ("wrap:instance", Some(false), wrap, wrap_after),
        ("wrap:cache", Some(false), wrap, wrap_after),
        ("wrap:project", Some(false), wrap, wrap_after),
        ("wrap:instance", None, wrap, wrap_after),
        ("wrap:project", None, wrap, wrap_after),
        ("method:pinned", Some(false), method, method_after),
        ("method:pinned", Some(true), method, method_after),
        ("method:called", Some(false), method, method_after),
        ("method:called", Some(true), method, method_after),
        ("method:flushed", Some(false), method, method_after),
        ("method:reconciled", Some(false), method, method_after),
        ("setter:pinned", Some(false), setter, setter_after),
        ("setter:pinned", Some(true), setter, setter_after),
        ("setter:called", Some(false), setter, setter_after),
        ("setter:called", Some(true), setter, setter_after),
        ("setter:flushed", Some(false), setter, setter_after),
        ("setter:reconciled", Some(false), setter, setter_after),
    ] {
        rows.push(format!(
            "{checkpoint}/{nested:?}: {}",
            at_checkpoint(checkpoint, nested, source, after)
        ));
    }
    // The script never finishes; a setter terminated after it ran keeps its change (the
    // method rows terminate in the first native method the setAttribute path calls, before the
    // attribute is set); wrapper identity and fresh wrapping keep working.
    let expected = [
        r#"wrap:instance/Some(false): ["undefined","undefined","aside",true]"#,
        r#"wrap:cache/Some(false): ["undefined","undefined","aside",true]"#,
        r#"wrap:project/Some(false): ["undefined","undefined","aside",true]"#,
        r#"wrap:instance/None: ["undefined","undefined","aside",true]"#,
        r#"wrap:project/None: ["undefined","undefined","aside",true]"#,
        r#"method:pinned/Some(false): ["undefined",null,true]"#,
        r#"method:pinned/Some(true): ["undefined",null,true]"#,
        r#"method:called/Some(false): ["undefined",null,true]"#,
        r#"method:called/Some(true): ["undefined",null,true]"#,
        r#"method:flushed/Some(false): ["undefined",null,true]"#,
        r#"method:reconciled/Some(false): ["undefined",null,true]"#,
        r#"setter:pinned/Some(false): ["undefined","p"]"#,
        r#"setter:pinned/Some(true): ["undefined","p"]"#,
        r#"setter:called/Some(false): ["undefined","q"]"#,
        r#"setter:called/Some(true): ["undefined","q"]"#,
        r#"setter:flushed/Some(false): ["undefined","q"]"#,
        r#"setter:reconciled/Some(false): ["undefined","q"]"#,
    ];
    assert_eq!(rows, expected);
}

/// Listener records hold their callback and AbortSignal weakly. When the collector has taken
/// a callback, dispatch skips that listener; when a signal was aborted without its abort
/// hook running (the hook's realm was collected), dispatch drops the listener on sight.
#[test]
fn dispatch_skips_collected_callbacks_and_drops_listeners_of_aborted_signals() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><p id=p>x</p>");
    let run = |scope: &mut v8::PinScope, source: &str| -> String {
        let code = v8::String::new(scope, source).unwrap();
        v8::Script::compile(scope, code, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_rust_string_lossy(scope)
    };
    run(
        scope,
        "globalThis.log = []; globalThis.p = document.getElementById('p'); p.addEventListener('gone', () => log.push('gone')); p.addEventListener('gone', () => log.push('kept')); p.addEventListener('stale', () => log.push('stale')); globalThis.aborted = new AbortController(); aborted.abort();",
    );
    let signal = {
        let code = v8::String::new(scope, "aborted.signal").unwrap();
        let value = v8::Script::compile(scope, code, None)
            .unwrap()
            .run(scope)
            .unwrap();
        v8::Local::<v8::Object>::try_from(value).unwrap()
    };
    let signal = v8::Weak::new(scope, signal);
    LISTENERS.with(|listeners| {
        for ((_, kind), list) in listeners.borrow_mut().iter_mut() {
            match kind.as_str() {
                // The collector took the first 'gone' callback.
                "gone" => list[0].callback = v8::Weak::empty(scope),
                "stale" => list[0].signal = Some(signal.clone()),
                _ => {}
            }
        }
    });
    assert_eq!(
        run(
            scope,
            "p.dispatchEvent(new Event('gone')); p.dispatchEvent(new Event('stale')); p.dispatchEvent(new Event('stale')); JSON.stringify(log)"
        ),
        r#"["kept"]"#
    );
    let stale = LISTENERS.with(|listeners| {
        listeners
            .borrow()
            .iter()
            .filter(|((_, kind), _)| kind == "stale")
            .map(|(_, list)| {
                list.iter()
                    .filter(|listener| !listener.removed.get())
                    .count()
            })
            .sum::<usize>()
    });
    assert_eq!(stale, 0);
    reset();
}

/// Every captured node intrinsic (bootstrap's `$N` table) resolves to a function once install
/// finishes; a member captured before another engine script defines it would otherwise surface
/// only as "apply was called on undefined" at call time.
#[test]
fn every_captured_node_intrinsic_is_a_function_after_install() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><p>x</p>");
    let value =
        crate::browser_env::run_engine_script(scope, "return __tsNs.completeNodeIntrinsics()")
            .unwrap()
            .to_rust_string_lossy(scope);
    assert_eq!(
        value,
        "appendChild,attr.localName,attr.name,attr.namespaceURI,attr.ownerElement,attr.prefix,attr.value,childNodes,contains,createTextNode,documentElement,element.attributes,element.localName,element.namespaceURI,element.prefix,firstChild,getAttribute,getAttributeNode,getAttributeNodeNS,getBoundingClientRect,getRootNode,insertBefore,nativeAttributes,nextSibling,nodeName,nodeType,nodeValue,ownerDocument,parentElement,parentNode,removeAttributeNode,setAttributeNode,setAttributeNodeNS"
    );
    reset();
}

/// A watchdog interrupt during lazy handler compilation is not a JavaScript
/// error. Cancelling the interrupt must not later report a spurious null error.
#[test]
fn inline_handler_termination_does_not_queue_a_script_error() {
    assert_eq!(
        at_checkpoint(
            "handler:compile",
            Some(false),
            "globalThis.errors = []; addEventListener('error', e => { errors.push(e.error); e.preventDefault(); }); \
             const p = document.getElementById('p'); p.setAttribute('onclick', '}'); \
             void p.onclick; globalThis.resumed = true;",
            "[globalThis.resumed ?? false, document.getElementById('p').onclick, errors]",
        ),
        "[false,null,[]]",
    );
}

#[cfg(feature = "host-internals")]
#[test]
fn termination_recovery_keeps_complete_parent_usable_after_partial_child_install() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    v8::scope!(let scope, isolate);
    let parent = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, parent);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><p id=kept>parent</p>");
    let before = host_internals::style_revisions();
    let child = v8::Context::new(scope, Default::default());
    {
        let child_scope = &mut v8::ContextScope::new(scope, child);
        v8::tc_scope!(let catch, child_scope);
        TERMINATE_AT_RUN_JS.with(|at| at.set(Some(0)));
        install_independent_html(catch, "<!doctype html><p>partial child</p>");
        assert!(TERMINATE_AT_RUN_JS.with(|at| at.get()).is_none());
        assert_eq!(
            setup_result(catch),
            Err(SetupTerminated),
            "native install interruption must be recorded even after inner TryCatch unwinds"
        );
        catch.cancel_terminate_execution();
        catch.reset();
    }
    assert!(child.get_slot::<TerminationRecovery>().is_none());
    assert_eq!(host_internals::recover_after_termination(scope), Ok(()));
    assert_ne!(
        host_internals::style_revisions(),
        before,
        "the complete parent must actually be recovered"
    );
    let source = v8::String::new(scope, "document.getElementById('kept').textContent").unwrap();
    let value = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert_eq!(value.to_rust_string_lossy(scope), "parent");
    reset();
}

#[cfg(feature = "host-internals")]
fn interrupted_recovery_capture(checkpoint: &'static str, captured: bool) {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    {
        v8::tc_scope!(let catch, scope);
        TERMINATE_AT.with(|at| at.set(Some((checkpoint, None))));
        install_with_html(catch, "<!doctype html><p>partial</p>");
        assert!(TERMINATE_AT.with(|at| at.get()).is_none());
        assert_eq!(setup_result(catch), Err(SetupTerminated));
        catch.cancel_terminate_execution();
        catch.reset();
    }
    assert_eq!(
        context.get_slot::<TerminationRecovery>().is_some(),
        captured
    );
    assert_eq!(interrupted_before_recovery_capture(context), !captured);
    assert_eq!(host_internals::recover_after_termination(scope), Ok(()));
    reset();
}

#[cfg(feature = "host-internals")]
#[test]
fn termination_recovery_admits_a_callback_captured_before_bootstrap_interruption() {
    interrupted_recovery_capture("install:before-recovery-capture", false);
    interrupted_recovery_capture("install:after-recovery-capture", true);
}

#[cfg(feature = "host-internals")]
#[test]
fn termination_recovery_does_not_downgrade_ready_realm_during_interrupted_reinstall() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><p>ready</p>");
    // A collected weak callback is distinct from an absent slot, but neither
    // may turn a previously ready realm into an interrupted-bootstrap skip.
    context.set_slot(std::rc::Rc::new(TerminationRecovery(v8::Weak::empty(
        scope,
    ))));
    assert_eq!(
        host_internals::recover_after_termination(scope),
        Err(host_internals::TerminationRecoveryError::CallbackUnavailable)
    );
    context.remove_slot::<TerminationRecovery>();
    assert_eq!(
        host_internals::recover_after_termination(scope),
        Err(host_internals::TerminationRecoveryError::CallbackUnavailable)
    );
    {
        v8::tc_scope!(let catch, scope);
        TERMINATE_AT_RUN_JS.with(|at| at.set(Some(0)));
        install_with_html(catch, "<!doctype html><p>replacement</p>");
        assert_eq!(setup_result(catch), Err(SetupTerminated));
        catch.cancel_terminate_execution();
        catch.reset();
    }
    assert!(!interrupted_before_recovery_capture(context));
    // A retry can recapture the old private helper even when its script was
    // interrupted. Genuine callback loss must still remain an error afterward.
    context.remove_slot::<TerminationRecovery>();
    assert_eq!(
        host_internals::recover_after_termination(scope),
        Err(host_internals::TerminationRecoveryError::CallbackUnavailable)
    );
    reset();
}

#[cfg(feature = "host-internals")]
#[test]
fn termination_recovery_rejects_callback_absence_with_unknown_lifecycle() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><p>ready</p>");
    context.remove_slot::<TerminationRecovery>();
    context.remove_slot::<RecoveryAdmission>();
    assert_eq!(
        host_internals::recover_after_termination(scope),
        Err(host_internals::TerminationRecoveryError::CallbackUnavailable)
    );
    reset();
}

#[cfg(feature = "host-internals")]
#[test]
fn termination_recovery_retry_cannot_reuse_previous_interrupted_admission() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    {
        v8::tc_scope!(let catch, scope);
        TERMINATE_AT_RUN_JS.with(|at| at.set(Some(0)));
        install_with_html(catch, "<!doctype html><p>partial</p>");
        assert_eq!(setup_result(catch), Err(SetupTerminated));
        catch.cancel_terminate_execution();
        catch.reset();
    }
    assert!(interrupted_before_recovery_capture(context));
    run_engine_script(scope, "Object.freeze(__tsNs)").unwrap();
    {
        v8::tc_scope!(let catch, scope);
        install_with_html(catch, "<!doctype html><p>ordinary failure</p>");
        assert_eq!(setup_result(catch), Ok(()));
        catch.reset();
    }
    assert!(context.get_slot::<TerminationRecovery>().is_none());
    assert!(!interrupted_before_recovery_capture(context));
    assert_eq!(
        host_internals::recover_after_termination(scope),
        Err(host_internals::TerminationRecoveryError::CallbackUnavailable)
    );
    reset();
}

#[cfg(feature = "host-internals")]
#[test]
fn termination_recovery_never_runs_init_scripts_in_an_aborted_bootstrap() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    v8::scope!(let scope, isolate);
    let aborted = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, aborted);
    add_init_script("globalThis.__initializationRan = 1");
    {
        v8::tc_scope!(let catch, scope);
        TERMINATE_AT_RUN_JS.with(|at| at.set(Some(0)));
        install_with_html(catch, "<!doctype html><p>partial</p>");
        assert_eq!(setup_result(catch), Err(SetupTerminated));
        catch.cancel_terminate_execution();
        catch.reset();
    }
    let source = v8::String::new(scope, "'__initializationRan' in globalThis").unwrap();
    assert!(v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_false());
    let complete = v8::Context::new(scope, Default::default());
    {
        let complete_scope = &mut v8::ContextScope::new(scope, complete);
        crate::browser_env::install_independent_html_checked(
            complete_scope,
            "<!doctype html><p>complete</p>",
        );
        let source = v8::String::new(complete_scope, "__initializationRan === 1").unwrap();
        assert!(v8::Script::compile(complete_scope, source, None)
            .unwrap()
            .run(complete_scope)
            .unwrap()
            .is_true());
    }
    clear_init_scripts();
    reset();
}

#[cfg(feature = "host-internals")]
#[test]
fn termination_recovery_reinstall_admits_rehydrated_callback_without_native_marker() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><p>ready</p>");
    // Startup snapshots restore function slots from their private store, not
    // arbitrary native context slots. Exercise that exact admission shape.
    context.remove_slot::<RecoveryAdmission>();
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><p>replacement</p>");
    assert!(context
        .get_slot::<RecoveryAdmission>()
        .is_some_and(|state| *state == RecoveryAdmission::Ready));
    assert_eq!(host_internals::recover_after_termination(scope), Ok(()));
    reset();
}

#[test]
fn initialization_errors_keep_dom_name_before_browser_constructor_installation() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    v8::tc_scope!(let catch, scope);
    throw_dom_error(catch, "NotSupportedError", "setup capability unavailable");
    let error = catch.exception().unwrap();
    assert!(error.is_native_error());
    let error = v8::Local::<v8::Object>::try_from(error).unwrap();
    for (key, expected) in [
        ("name", "NotSupportedError"),
        ("message", "setup capability unavailable"),
    ] {
        let key = v8::String::new(catch, key).unwrap();
        let actual = error.get(catch, key.into()).unwrap();
        assert_eq!(actual.to_rust_string_lossy(catch), expected);
    }
}

#[test]
fn interrupted_custom_element_clone_does_not_walk_its_clonable_shadow_tree() {
    assert_eq!(
        terminated(
            "<!doctype html><body>",
            r#"globalThis.rows=[];globalThis.stopClone=false;
              customElements.define('x-shadow-clone',class extends HTMLElement{constructor(){super();rows.push('outer');if(stopClone)__terminate()}});
              customElements.define('x-shadow-child',class extends HTMLElement{constructor(){super();rows.push('child')}});
              globalThis.original=document.createElement('x-shadow-clone');document.body.append(original);
              original.attachShadow({mode:'open',clonable:true}).append(document.createElement('x-shadow-child'));
              stopClone=true;original.cloneNode(true);rows.push('after');"#,
            r#"(() => {
              const interrupted=rows.slice();stopClone=false;const retry=original.cloneNode(true);
              return [interrupted,rows,retry.shadowRoot!==original.shadowRoot,retry.shadowRoot.firstChild.localName,original.shadowRoot.childNodes.length];
            })()"#,
        ),
        r#"[["outer","child","outer"],["outer","child","outer","outer","child"],true,"x-shadow-child",1]"#,
    );
}
