use super::*;

fn eval<'s>(scope: &mut v8::PinScope<'s, '_>, text: &str) -> v8::Local<'s, v8::Value> {
    let source = v8::String::new(scope, text).unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
}

#[test]
fn queue_microtask_orders_callbacks_and_reports_errors() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    eval(
        scope,
        r#"globalThis.log=[];const n=document.createElement('i');new MutationObserver(()=>{log.push('observer');queueMicrotask(()=>log.push('observer-q'))}).observe(n,{attributes:true});Promise.resolve().then(()=>log.push('promise'));queueMicrotask(()=>log.push('q'));n.setAttribute('x','1');queueMicrotask(()=>log.push('q2'));globalThis.err=[];addEventListener('error',e=>{err.push([e.target===window,e.message]);e.preventDefault()});queueMicrotask(()=>{throw Error('queue-control')});"#,
    );
    scope.perform_microtask_checkpoint();
    assert_eq!(
        eval(scope, "JSON.stringify([log,err])").to_rust_string_lossy(scope),
        r#"[["promise","q","observer","q2","observer-q"],[[true,"Uncaught Error: queue-control"]]]"#
    );
    reset();
}

#[test]
fn queue_microtask_checks_receiver_and_callback() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let value = eval(
        scope,
        r#"JSON.stringify([()=>queueMicrotask(),()=>queueMicrotask(null),()=>queueMicrotask(1),()=>queueMicrotask({}),()=>queueMicrotask(Symbol()),()=>queueMicrotask.call({},()=>{})].map(f=>{try{f();return 'ok'}catch(e){return e.name}}))"#,
    );
    assert_eq!(
        value.to_rust_string_lossy(scope),
        r#"["TypeError","TypeError","TypeError","TypeError","TypeError","TypeError"]"#
    );
    eval(
        scope,
        r#"globalThis.receivers=[];const prox=new Proxy(function(){'use strict';receivers.push(this===undefined)},{});queueMicrotask(prox);"#,
    );
    scope.perform_microtask_checkpoint();
    assert_eq!(
        eval(scope, "JSON.stringify(receivers)").to_rust_string_lossy(scope),
        "[true]"
    );
    reset();
}

#[test]
fn queue_microtask_uses_callback_realm_and_retained_frame() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    eval(
        scope,
        r#"globalThis.errors=[];addEventListener('error',e=>{errors.push('parent:'+e.message);e.preventDefault()});const f=document.createElement('iframe');document.body.append(f);const w=f.contentWindow;w.addEventListener('error',e=>{errors.push('child:'+e.message);e.preventDefault()});globalThis.log=[];const child=w.Function('throw Error("child-callback")');const parent=()=>{throw Error('parent-callback')};queueMicrotask.call(w,child);w.queueMicrotask.call(window,parent);globalThis.realmChecks=[];for(const m of [queueMicrotask,w.queueMicrotask]){try{m.call({},()=>{})}catch(e){realmChecks.push([e instanceof TypeError,e instanceof w.TypeError])}}const retained=w.queueMicrotask;f.remove();retained.call(w,()=>log.push('retained'));"#,
    );
    scope.perform_microtask_checkpoint();
    assert_eq!(
        eval(scope, "JSON.stringify([errors,realmChecks,log])").to_rust_string_lossy(scope),
        r#"[["child:Uncaught Error: child-callback","parent:Uncaught Error: parent-callback"],[[true,false],[false,true]],["retained"]]"#
    );
    reset();
}

#[test]
fn queue_microtask_survives_snapshot_restore() {
    tests::init_v8();
    let blob = startup_snapshot::build().expect("every callback is registered");
    let params = v8::CreateParams::default()
        .snapshot_blob(blob.data)
        .external_references(std::borrow::Cow::Borrowed(blob.references));
    let isolate = &mut v8::Isolate::new(params);
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    assert!(startup_snapshot::rehydrate(scope));
    attach_document(
        scope,
        Tree::parse_with_processing_instructions("<!doctype html><body></body>"),
    );
    eval(
        scope,
        "globalThis.log=[];queueMicrotask(()=>log.push('restored'))",
    );
    scope.perform_microtask_checkpoint();
    assert_eq!(
        eval(scope, "JSON.stringify(log)").to_rust_string_lossy(scope),
        r#"["restored"]"#
    );
    reset();
}

#[test]
fn queue_microtask_has_window_function_shape() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    assert_eq!(eval(scope, r#"JSON.stringify((()=>{const d=Object.getOwnPropertyDescriptor(window,'queueMicrotask'),f=d.value;return [d.writable,d.enumerable,d.configurable,f.name,f.length,Object.hasOwn(f,'prototype'),Object.getPrototypeOf(f)===Function.prototype]})())"#).to_rust_string_lossy(scope), r#"[true,true,true,"queueMicrotask",1,false,true]"#);
    reset();
}

#[test]
fn queue_microtask_rejects_unregistered_child_context() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let window = eval(scope, "globalThis.frame=document.createElement('iframe');document.body.append(frame);globalThis.child=frame.contentWindow;child");
    let window = v8::Local::<v8::Object>::try_from(window).unwrap();
    let child_context = window.get_creation_context(scope).unwrap();
    let owner = child_context.remove_slot::<DomContextId>().unwrap();
    assert_eq!(
        eval(
            scope,
            "try{queueMicrotask.call(child,()=>{});'accepted'}catch(e){e.name}"
        )
        .to_rust_string_lossy(scope),
        "TypeError"
    );
    child_context.set_slot(owner);
    reset();
}

#[test]
fn queue_microtask_reports_callable_proxy_errors_in_proxy_realm() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    eval(
        scope,
        r#"globalThis.events=[];addEventListener('error',e=>{events.push(['parent',e.message]);e.preventDefault()});const f=document.createElement('iframe');document.body.append(f);const w=f.contentWindow;w.addEventListener('error',e=>{events.push(['child',e.message]);e.preventDefault()});const child=w.Function('throw Error("child-target")'),parent=()=>{throw Error('parent-target')};queueMicrotask(new Proxy(child,{}));w.queueMicrotask(new w.Proxy(parent,{}));const a=Proxy.revocable(()=>{},{});a.revoke();queueMicrotask(a.proxy);const b=w.Proxy.revocable(w.Function('return 1'),{});b.revoke();w.queueMicrotask.call(window,b.proxy);"#,
    );
    scope.perform_microtask_checkpoint();
    assert_eq!(
        eval(scope, "JSON.stringify(events)").to_rust_string_lossy(scope),
        r#"[["parent","Uncaught Error: child-target"],["child","Uncaught Error: parent-target"],["parent","Uncaught TypeError: Cannot perform 'apply' on a proxy that has been revoked"],["child","Uncaught TypeError: Cannot perform 'apply' on a proxy that has been revoked"]]"#
    );
    reset();
}

fn terminate(scope: &mut v8::PinScope, _: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
    scope.terminate_execution();
}

#[test]
fn queue_microtask_termination_does_not_report_error() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let global = context.global(scope);
    bind_method(scope, global, "__terminate", terminate);
    eval(scope, "globalThis.events=[];addEventListener('error',()=>events.push('error'));queueMicrotask(()=>{__terminate();events.push('after')});queueMicrotask(()=>events.push('later'))");
    {
        v8::tc_scope!(let scope, scope);
        scope.perform_microtask_checkpoint();
        assert!(scope.has_terminated());
        scope.cancel_terminate_execution();
        scope.reset();
    }
    assert_eq!(
        eval(scope, "JSON.stringify(events)").to_rust_string_lossy(scope),
        "[]"
    );
    reset();
}

#[test]
fn queue_microtask_chrome_controls_are_pinned() {
    use sha2::{Digest, Sha256};
    let rows: &[(&[u8], &str)] = &[
        (
            include_bytes!(
                "../tests/fixtures/published-controls/queue-microtask-chrome-control.cjs"
            ),
            "c77fd3363a3d79762241d4b778477fab828e03c3b068269d21e81542d45d2d2e",
        ),
        (
            include_bytes!("../tests/fixtures/published-controls/queue-microtask-chrome-158.json"),
            "c2636ea433bb83a5d94e8d5b99b17fb1872127c884478f16f82e4490acf5e2f5",
        ),
        (
            include_bytes!("../tests/fixtures/published-controls/queue-microtask-chrome-shape.cjs"),
            "bc73b72284d04fc80f4453f101154337702d639ed2969e2ea79bd7b9d5568a12",
        ),
        (
            include_bytes!(
                "../tests/fixtures/published-controls/queue-microtask-chrome-shape-158.json"
            ),
            "45302500b816483006f4f8b902b6fbc2f441b7cbc9d4a0d6f1bcc1396500d527",
        ),
        (
            include_bytes!("../tests/fixtures/published-controls/queue-microtask-chrome-proxy.cjs"),
            "c45d31d372ea999422522de3d2dfd10591b0055a5cee5ebccf2993519f19d3ec",
        ),
        (
            include_bytes!(
                "../tests/fixtures/published-controls/queue-microtask-chrome-proxy-158.json"
            ),
            "fed84ebbf5d204be90dc0022875c8f041c71bccf03a12951b2d45875feb993fc",
        ),
    ];
    for (bytes, hash) in rows {
        assert_eq!(format!("{:x}", Sha256::digest(bytes)), *hash);
    }
}
