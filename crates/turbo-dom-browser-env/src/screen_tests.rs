//! Screen and orientation surface, pinned to a real headless Chrome 158 realm.
use super::*;

#[test]
fn screen_and_orientation_match_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    let source = v8::String::new(scope, include_str!("screen_probe.js")).unwrap();
    let value = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let promise = v8::Local::<v8::Promise>::try_from(value).unwrap();
    for _ in 0..10 {
        scope.perform_microtask_checkpoint();
        if promise.state() != v8::PromiseState::Pending {
            break;
        }
    }
    assert_eq!(promise.state(), v8::PromiseState::Fulfilled);
    let actual: serde_json::Value =
        serde_json::from_str(&promise.result(scope).to_rust_string_lossy(scope)).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("screen_chrome158.json")).unwrap();
    use sha2::Digest;
    assert_eq!(expected["version"], "158.0.8127.88");
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("screen_probe.js"))
        ),
        expected["probeSha256"].as_str().unwrap()
    );
    assert_eq!(actual, expected["result"]);
    branch_coverage::save(scope);
    reset();
}

#[test]
fn orientation_unlock_inactive_uses_the_document_profile() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    let source = v8::String::new(scope, "document").unwrap();
    let document = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_object(scope)
        .unwrap();
    let _owner = DomScope::for_object(scope, document);
    DOM.with(|dom| dom.borrow_mut().as_mut().unwrap().browsing_context = false);
    for (mode, expected) in [
        (DomConformance::Chrome158, "ok"),
        (DomConformance::Spec, "InvalidStateError"),
    ] {
        set_dom_conformance(scope, mode);
        let source = v8::String::new(
            scope,
            "(()=>{try{screen.orientation.unlock();return 'ok'}catch(e){return e.name}})()",
        )
        .unwrap();
        let actual = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_rust_string_lossy(scope);
        assert_eq!(actual, expected);
    }
    DOM.with(|dom| dom.borrow_mut().as_mut().unwrap().browsing_context = true);
    branch_coverage::save(scope);
    reset();
}

#[test]
fn virtual_screen_metrics_and_replaceable_host_provider_are_honest() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    let source = v8::String::new(scope, "(()=>{innerWidth=1234;innerHeight=777;const s=screen;const metrics=[s.width,s.height,s.availWidth,s.availHeight,s.availLeft,s.availTop,s.colorDepth,s.pixelDepth,s.orientation.type,s.orientation.angle];screen={host:true};return JSON.stringify([metrics,screen.host,Object.getOwnPropertyDescriptor(window,'screen').writable])})()").unwrap();
    let actual = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(
        actual,
        r#"[[0,0,0,0,0,0,24,24,"landscape-primary",0],true,true]"#
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn screen_runtime_uses_captured_intrinsics() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    let source = v8::String::new(scope, r#"(() => {
      const s=screen,o=s.orientation,event=new Event('change');
      const oldString=String,oldReject=Promise.reject,oldHas=WeakSet.prototype.has,oldApply=Reflect.apply,oldDefine=Object.defineProperty;
      const denied=()=>{throw Error('guest intrinsic')};let result,stage='patch',failure;
      try {
        globalThis.String=denied;Promise.reject=denied;WeakSet.prototype.has=denied;Reflect.apply=denied;Object.defineProperty=denied;
        let calls=0;stage='onchange';o.onchange=()=>calls++;stage='dispatch';o.dispatchEvent(event);stage='clear';o.onchange=null;
        stage='unlock';o.unlock();stage='replace';screen={host:1};stage='lock';const promise=o.lock('portrait');promise.catch(()=>{});
        stage='read';result=[s.width,o.angle,o.type,calls,screen.host,promise instanceof Promise];
      } catch(error) { failure=error; }
      finally {globalThis.String=oldString;Promise.reject=oldReject;WeakSet.prototype.has=oldHas;Reflect.apply=oldApply;Object.defineProperty=oldDefine;}
      return JSON.stringify(failure?{stage,error:failure.stack}:result);
    })()"#).unwrap();
    let actual = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(actual, r#"[0,0,"landscape-primary",1,1,true]"#);
    branch_coverage::save(scope);
    reset();
}

#[test]
fn screen_host_provider_and_missing_event_target_are_not_overwritten() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    run_js_checked(scope, "globalThis.reads=0;Object.defineProperty(globalThis,'screen',{get(){reads++;throw Error('host screen')},configurable:true});");
    run_js_checked(scope, include_str!("screen.js"));
    run_js_checked(scope, "if(reads!==0)throw Error('host getter ran');delete globalThis.screen;__tsNs.eventTargetConstructor=null;globalThis.EventTarget=null;");
    run_js_checked(scope, include_str!("screen.js"));
    run_js_checked(
        scope,
        "if('screen' in globalThis)throw Error('screen without EventTarget');",
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn screen_orientation_handlers_and_all_lock_values_are_safe() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    run_js_checked(scope, "delete globalThis.screen;globalThis.savedAdd=EventTarget.prototype.addEventListener;EventTarget.prototype.addEventListener=function(type,listener){globalThis.staleScreenListener=listener;return Reflect.apply(savedAdd,this,[type,listener])};");
    run_js_checked(scope, include_str!("screen.js"));
    run_js_checked(scope, "EventTarget.prototype.addEventListener=savedAdd;");
    let source = v8::String::new(scope, r#"(async()=>{const o=screen.orientation;let calls=0;o.onchange=()=>calls++;o.onchange=()=>calls+=2;o.dispatchEvent(new Event('change'));o.onchange=null;o.onchange=null;staleScreenListener.call(o,new Event('change'));if(calls!==2)throw Error('handler state');const values=['any','natural','landscape','portrait','portrait-primary','portrait-secondary','landscape-primary','landscape-secondary'];for(const value of values){try{await o.lock(value);throw Error('lock succeeded')}catch(error){if(error.name!=='NotSupportedError')throw error}}return 'ok'})()"#).unwrap();
    let value = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let promise = v8::Local::<v8::Promise>::try_from(value).unwrap();
    scope.perform_microtask_checkpoint();
    assert_eq!(promise.state(), v8::PromiseState::Fulfilled);
    assert_eq!(promise.result(scope).to_rust_string_lossy(scope), "ok");
    branch_coverage::save(scope);
    reset();
}

#[test]
fn orientation_native_guard_refuses_non_documents() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    let global = context.global(scope);
    bind_method(
        scope,
        global,
        "testOrientationActive",
        screen_orientation_active,
    );
    run_js_checked(
        scope,
        "if(testOrientationActive(null)!==false||testOrientationActive({})!==false||testOrientationActive(document.body)!==false||testOrientationActive(document)!==true)throw Error('invalid native argument');",
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn fullscreen_screen_option_uses_the_canonical_screen_brand() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    let source = v8::String::new(scope,r#"(async()=>{const out=[];for(const value of [1,Object.create(Screen.prototype),screen]){try{await document.body.requestFullscreen({screen:value});out.push(false)}catch(error){out.push(error.message.includes("Failed to convert value to 'Screen'"))}}return JSON.stringify(out)})()"#).unwrap();
    let value = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let promise = v8::Local::<v8::Promise>::try_from(value).unwrap();
    scope.perform_microtask_checkpoint();
    assert_eq!(promise.state(), v8::PromiseState::Fulfilled);
    assert_eq!(
        promise.result(scope).to_rust_string_lossy(scope),
        "[true,true,false]"
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn screen_realms_and_retained_frames_match_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    let source = v8::String::new(scope, include_str!("screen_realms_probe.js")).unwrap();
    v8::tc_scope!(let scope, scope);
    let value = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let promise = v8::Local::<v8::Promise>::try_from(value).unwrap();
    for _ in 0..10 {
        scope.perform_microtask_checkpoint();
        if promise.state() != v8::PromiseState::Pending {
            break;
        }
    }
    assert_eq!(
        promise.state(),
        v8::PromiseState::Fulfilled,
        "{}",
        promise.result(scope).to_rust_string_lossy(scope)
    );
    let actual: serde_json::Value =
        serde_json::from_str(&promise.result(scope).to_rust_string_lossy(scope)).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("screen_realms_chrome158.json")).unwrap();
    use sha2::Digest;
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("screen_realms_probe.js"))
        ),
        expected["probeSha256"].as_str().unwrap()
    );
    assert_eq!(actual, expected["result"]);
    branch_coverage::save(scope);
    reset();
}

#[test]
fn screen_private_records_survive_snapshot_rehydration() {
    tests::init_v8();
    snapshot_blob().expect("browser environment snapshot");
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            SNAPSHOT_PATH_FOR_TEST.with(|value| value.set(self.0));
        }
    }
    let previous = SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(true));
    let _restore = Restore(previous);
    screen_realms_and_retained_frames_match_chrome158();
}

#[test]
fn private_screen_brands_reject_other_genuine_platform_objects() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    let source=v8::String::new(scope,r#"(()=>{const width=Object.getOwnPropertyDescriptor(Screen.prototype,'width').get,angle=Object.getOwnPropertyDescriptor(ScreenOrientation.prototype,'angle').get,windowScreen=Object.getOwnPropertyDescriptor(window,'screen').get;const rows=[];for(const read of [()=>width.call(screen.orientation),()=>angle.call(screen),()=>windowScreen.call(screen)])try{read();rows.push('accepted')}catch(error){rows.push(error.name)}return JSON.stringify(rows)})()"#).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(result, r#"["TypeError","TypeError","TypeError"]"#);
    branch_coverage::save(scope);
    reset();
}
