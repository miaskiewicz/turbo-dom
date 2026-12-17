//! Public host scans must be complete, bounded and tied to the node's realm.
use super::*;
use host_internals::{
    frame_host_still_in_removal, frame_hosts_in_removal_order, FrameRemovalScanError,
};

fn page(body: impl FnOnce(&mut v8::PinScope)) {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    body(scope);
    reset();
}

fn eval<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Value> {
    let source = v8::String::new(scope, source).unwrap();
    v8::tc_scope!(let scope, scope);
    v8::Script::compile(scope, source, None)
        .and_then(|code| code.run(scope))
        .unwrap_or_else(|| panic!("{}", scope.exception().unwrap().to_rust_string_lossy(scope)))
}

fn object<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Object> {
    v8::Local::try_from(eval(scope, source)).unwrap()
}

#[test]
fn frame_lifecycle_scan_rejects_non_nodes_and_invalid_budgets() {
    page(|scope| {
        let root = object(scope, "document.body");
        let fake = object(scope, "({nodeType:1,localName:'iframe',isConnected:true})");
        assert_eq!(
            frame_hosts_in_removal_order(scope, fake, true, &mut 100).unwrap_err(),
            FrameRemovalScanError::InvalidRoot
        );
        assert_eq!(
            frame_host_still_in_removal(scope, root, fake, true, &mut 100).unwrap_err(),
            FrameRemovalScanError::InvalidRoot
        );
        for mut budget in [0, 100_001] {
            assert_eq!(
                frame_hosts_in_removal_order(scope, root, true, &mut budget).unwrap_err(),
                FrameRemovalScanError::LimitExceeded
            );
            assert_eq!(
                frame_host_still_in_removal(scope, root, root, true, &mut budget).unwrap_err(),
                FrameRemovalScanError::LimitExceeded
            );
        }
        assert!(frame_hosts_in_removal_order(scope, root, true, &mut 100)
            .unwrap()
            .is_empty());
    });
}

#[test]
fn frame_lifecycle_scan_fails_closed_at_depth_and_width_limits() {
    page(|scope| {
        eval(
            scope,
            "document.body.innerHTML='<main><section><iframe></iframe></section></main>'",
        );
        let frame = object(scope, "document.querySelector('iframe')");
        // Four ancestors must be paid for before the subtree can be visited.
        assert_eq!(
            frame_hosts_in_removal_order(scope, frame, true, &mut 2).unwrap_err(),
            FrameRemovalScanError::LimitExceeded
        );
        let mut budget = 100;
        assert_eq!(
            frame_hosts_in_removal_order(scope, frame, true, &mut budget).unwrap(),
            vec![frame]
        );
        assert!(budget < 100);
        eval(scope, "document.body.innerHTML='<main><iframe></iframe><iframe></iframe><iframe></iframe><iframe></iframe></main>'");
        let root = object(scope, "document.querySelector('main')");
        // Remaining work cannot hold all pending siblings: no partial list escapes.
        assert_eq!(
            frame_hosts_in_removal_order(scope, root, true, &mut 6).unwrap_err(),
            FrameRemovalScanError::LimitExceeded
        );
        assert_eq!(
            frame_hosts_in_removal_order(scope, root, true, &mut 100)
                .unwrap()
                .len(),
            4
        );
        eval(scope, "document.body.innerHTML='<main></main>';document.querySelector('main').attachShadow({mode:'closed'}).innerHTML='<iframe></iframe>'");
        let root = object(scope, "document.querySelector('main')");
        for mut budget in [4, 5] {
            assert_eq!(
                frame_hosts_in_removal_order(scope, root, true, &mut budget).unwrap_err(),
                FrameRemovalScanError::LimitExceeded
            );
        }
        assert_eq!(
            frame_hosts_in_removal_order(scope, root, true, &mut 100)
                .unwrap()
                .len(),
            1
        );
    });
}

#[test]
fn frame_lifecycle_revalidation_checks_namespace_owner_and_live_ancestry() {
    page(|scope| {
        eval(scope, "document.body.innerHTML='<main id=root><iframe id=frame></iframe></main><iframe id=carrier></iframe>'");
        let root = object(scope, "document.querySelector('#root')");
        let frame = object(scope, "document.querySelector('#frame')");
        let nonframe = object(scope, "document.createElement('div')");
        let foreign_namespace = object(scope, "document.createElementNS('urn:foreign','iframe')");
        for node in [nonframe, foreign_namespace] {
            assert_eq!(
                frame_host_still_in_removal(scope, root, node, true, &mut 100).unwrap_err(),
                FrameRemovalScanError::InvalidRoot
            );
        }
        let child_body = object(
            scope,
            "document.querySelector('#carrier').contentDocument.body",
        );
        let child_frame = object(scope, "(()=>{const d=document.querySelector('#carrier').contentDocument;const f=d.createElement('iframe');d.body.append(f);return f})()");
        assert!(!frame_host_still_in_removal(scope, root, child_frame, true, &mut 100).unwrap());
        assert!(
            frame_host_still_in_removal(scope, child_body, child_frame, true, &mut 100).unwrap()
        );
        // Reading a foreign tree must restore the caller's document owner.
        assert_eq!(
            frame_hosts_in_removal_order(scope, root, true, &mut 100).unwrap(),
            vec![frame]
        );
        eval(
            scope,
            "globalThis.detached=document.querySelector('#root');detached.remove()",
        );
        assert!(!frame_host_still_in_removal(scope, root, frame, true, &mut 100).unwrap());
        assert_eq!(
            frame_hosts_in_removal_order(scope, root, true, &mut 100).unwrap_err(),
            FrameRemovalScanError::Disconnected
        );
        eval(scope, "document.body.append(detached)");
        assert!(frame_host_still_in_removal(scope, root, frame, true, &mut 100).unwrap());
    });
}

fn reject_unexpected_removal<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    _node: v8::Local<'s, v8::Object>,
    _include_root: bool,
) {
    let message = v8::String::new(scope, "inert document must not unload a frame").unwrap();
    let error = v8::Exception::error(scope, message);
    scope.throw_exception(error);
}

#[test]
fn frame_lifecycle_inert_document_does_not_dispatch_host_unload() {
    page(|scope| {
        let context = scope.get_current_context();
        host_internals::set_frame_removal_handler(context, Some(reject_unexpected_removal));
        let answer = eval(
            scope,
            r#"(() => {
          const inert = document.implementation.createHTMLDocument('');
          const frame = inert.createElement('iframe'); inert.body.append(frame);
          if (frame.contentWindow !== null) throw Error('inert child realm');
          frame.remove();
          if (frame.parentNode !== null || frame.ownerDocument !== inert) throw Error('inert removal');
          inert.body.append(frame); inert.body.replaceChildren();
          return inert.body.childNodes.length === 0;
        })()"#,
        );
        assert!(answer.is_true());
        host_internals::set_frame_removal_handler(context, None);
        assert!(eval(scope, "document.body.ownerDocument === document").is_true());
    });
}

#[test]
fn frame_lifecycle_host_scans_refuse_a_terminated_isolate_and_allow_retry() {
    page(|scope| {
        eval(
            scope,
            "document.body.innerHTML='<main><iframe></iframe></main>'",
        );
        let root = object(scope, "document.querySelector('main')");
        let frame = object(scope, "document.querySelector('iframe')");
        let mut budget = 100;
        let source = v8::String::new(scope, "0").unwrap();
        let interrupted = v8::Script::compile(scope, source, None).unwrap();
        v8::tc_scope!(let scope, scope);
        scope.terminate_execution();
        assert!(interrupted.run(scope).is_none());
        assert_eq!(
            frame_hosts_in_removal_order(scope, root, true, &mut budget).unwrap_err(),
            FrameRemovalScanError::Terminated
        );
        assert_eq!(
            frame_host_still_in_removal(scope, root, frame, true, &mut budget).unwrap_err(),
            FrameRemovalScanError::Terminated
        );
        assert_eq!(budget, 100, "termination must not consume scan work");
        scope.cancel_terminate_execution();
        scope.reset();
        assert_eq!(
            frame_hosts_in_removal_order(scope, root, true, &mut budget).unwrap(),
            vec![frame]
        );
        assert!(frame_host_still_in_removal(scope, root, frame, true, &mut budget).unwrap());
        assert!(eval(
            scope,
            "document.querySelector('iframe').parentNode===document.querySelector('main')"
        )
        .is_true());
    });
}

fn reject_frame_adoption<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    _node: v8::Local<'s, v8::Object>,
    _include_root: bool,
) {
    let message = v8::String::new(scope, "host refuses frame adoption").unwrap();
    let error = v8::Exception::error(scope, message);
    scope.throw_exception(error);
}

fn terminate_focusout(
    scope: &mut v8::PinScope,
    _: v8::FunctionCallbackArguments,
    _: v8::ReturnValue,
) {
    scope.terminate_execution();
}

#[test]
fn frame_lifecycle_rejected_adoption_stops_when_focusout_terminates_guest() {
    page(|scope| {
        let context = scope.get_current_context();
        let function = v8::Function::new(scope, terminate_focusout).unwrap();
        let key = v8::String::new(scope, "terminateFocusoutForTest").unwrap();
        context
            .global(scope)
            .set(scope, key.into(), function.into())
            .unwrap();
        eval(scope, "document.body.innerHTML='<main><input><iframe></iframe></main>';globalThis.adoptionTarget=document.implementation.createHTMLDocument('');const input=document.querySelector('input');input.focus();input.addEventListener('focusout',terminateFocusoutForTest)");
        host_internals::set_frame_removal_handler(context, Some(reject_frame_adoption));
        let source = v8::String::new(
            scope,
            "adoptionTarget.adoptNode(document.querySelector('main'))",
        )
        .unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        {
            v8::tc_scope!(let scope, scope);
            assert!(script.run(scope).is_none());
            assert!(scope.has_terminated());
            scope.cancel_terminate_execution();
        }
        host_internals::set_frame_removal_handler(context, None);
        assert!(eval(scope, "document.querySelector('main').isConnected && document.querySelector('iframe').ownerDocument===document && adoptionTarget.querySelector('main')===null").is_true());
        eval(scope, "document.querySelector('input').removeEventListener('focusout',terminateFocusoutForTest);globalThis.adoptedForTest=adoptionTarget.adoptNode(document.querySelector('main'))");
        assert!(eval(scope, "document.querySelector('main')===null && adoptedForTest.parentNode===null && adoptedForTest.querySelector('iframe').ownerDocument===adoptionTarget").is_true());
    });
}
