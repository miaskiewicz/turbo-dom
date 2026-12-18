//! Legacy event constructor contracts against pinned Chrome 158 controls.
use super::*;

fn evaluate(probe: &str) -> serde_json::Value {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
    );
    let source = v8::String::new(
        scope,
        &format!("JSON.stringify({})", probe.trim().trim_end_matches(';')),
    )
    .unwrap();
    let script = v8::Script::compile(scope, source, None).unwrap();
    let actual = script.run(scope).unwrap().to_rust_string_lossy(scope);
    branch_coverage::save(scope);
    reset();
    serde_json::from_str(&actual).unwrap()
}

#[test]
fn composition_event_matches_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("composition_event_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("composition_event_chrome158_v2.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}

#[test]
fn clipboard_event_matches_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("clipboard_event_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("clipboard_event_chrome158.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}

#[test]
fn clipboard_dictionary_order_matches_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("clipboard_dictionary_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("clipboard_dictionary_chrome158.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}

#[test]
fn composition_numeric_conversion_matches_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("composition_number_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("composition_number_chrome158.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}

#[test]
fn event_constructor_matches_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("event_constructor_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("event_constructor_chrome158.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}

#[test]
fn message_dictionary_matches_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("message_dictionary_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("message_dictionary_chrome158.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}

#[test]
fn message_extra_dictionary_matches_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("message_extra_dictionary_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("message_extra_dictionary_chrome158.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}

#[test]
fn message_ports_dictionary_matches_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("message_ports_dictionary_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("message_ports_dictionary_chrome158.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    let mut actual = evaluate(probe);
    let mut expected = oracle["result"].clone();
    // The standalone DOM harness has no iframe host. Two-context tests cover this row.
    actual.as_object_mut().unwrap().remove("foreign");
    expected.as_object_mut().unwrap().remove("foreign");
    assert_eq!(actual, expected);
}

#[test]
fn message_event_ports_accept_foreign_realms() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let parent = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, parent);
    crate::browser_env::install_checked(scope);
    let child = v8::Context::new(scope, Default::default());
    child.set_security_token(parent.get_security_token(scope));
    {
        let scope = &mut v8::ContextScope::new(scope, child);
        crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
    }
    let key = v8::String::new(scope, "child").unwrap();
    parent
        .global(scope)
        .set(scope, key.into(), child.global(scope).into());
    let source = v8::String::new(scope, r#"(() => {
      const port=new child.MessageChannel().port1;
      const e=new MessageEvent('x',{ports:[port],source:port});
      const foreign=new child.MessageEvent('x',{ports:[port],source:port});
      const ports=Object.getOwnPropertyDescriptor(MessageEvent.prototype,'ports').get;
      const source=Object.getOwnPropertyDescriptor(MessageEvent.prototype,'source').get;
      return e.source===port && e.ports[0]===port && ports.call(foreign)[0]===port && source.call(foreign)===port && new MessageEvent('x',{source:child}).source===child;
    })()"#).unwrap();
    v8::tc_scope!(let scope, scope);
    let result = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
    assert!(result
        .unwrap_or_else(|| panic!(
            "{}",
            crate::browser_env::crate_surface::harness_tests::thrown(scope.exception(), scope)
        ))
        .is_true());
    branch_coverage::save(scope);
    reset();
}

#[test]
fn message_event_ports_accept_foreign_realms_after_snapshot() {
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
    message_event_ports_accept_foreign_realms();
}

#[test]
fn legacy_event_brands_work_across_realms() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let parent = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, parent);
    crate::browser_env::install_checked(scope);
    let child = v8::Context::new(scope, Default::default());
    child.set_security_token(parent.get_security_token(scope));
    {
        let scope = &mut v8::ContextScope::new(scope, child);
        crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
    }
    let key = v8::String::new(scope, "child").unwrap();
    parent
        .global(scope)
        .set(scope, key.into(), child.global(scope).into());
    let js = v8::String::new(scope, r#"(() => {
      const c = new child.CompositionEvent('x',{data:'foreign'});
      const t = new child.DataTransfer();
      const e = new child.ClipboardEvent('x',{clipboardData:t});
      const cg = Object.getOwnPropertyDescriptor(CompositionEvent.prototype,'data').get;
      const eg = Object.getOwnPropertyDescriptor(ClipboardEvent.prototype,'clipboardData').get;
      CompositionEvent.prototype.initCompositionEvent.call(c,'new',false,false,null,'changed');
      const which=Object.getOwnPropertyDescriptor(UIEvent.prototype,'which').get;
      const keyboard=new child.KeyboardEvent('keydown',{keyCode:42});
      const mouse=new child.MouseEvent('click',{button:2});
      const foreignView = new CompositionEvent('view',{view:child}).view===child;
      const cap = new child.InputDeviceCapabilities({firesTouchEvents:true});
      Object.setPrototypeOf(cap,null);
      const foreignCapability = new CompositionEvent('cap',{sourceCapabilities:cap}).sourceCapabilities===cap;
      Object.defineProperty(Window,Symbol.hasInstance,{configurable:true,value(){return true}});
      let spoof=false;try {new CompositionEvent('view',{view:{}});} catch (error) {spoof=error.name==='TypeError';}
      return JSON.stringify([cg.call(c), eg.call(e)===t, new ClipboardEvent('x',{clipboardData:t}).clipboardData===t, c.type, c.view===null, c.detail,which.call(keyboard),which.call(mouse),foreignView,spoof,foreignCapability]);
    })()"#).unwrap();
    let actual = v8::Script::compile(scope, js, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(
        actual,
        r#"["changed",true,true,"new",true,0,42,3,true,true,true]"#
    );
    reset();
}

#[test]
fn image_data_specimens_match_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("image_data_specimen_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("image_data_specimen_chrome158.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}

#[test]
fn image_data_own_property_shadow_matches_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("image_data_own_property_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("image_data_own_property_chrome158.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}

#[test]
fn image_data_getters_match_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("image_data_getter_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("image_data_getter_chrome158.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}

#[test]
fn composition_dictionary_order_matches_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("composition_dictionary_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("composition_dictionary_chrome158.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}

#[test]
fn image_data_constructor_matches_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("image_data_constructor_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("image_data_constructor_chrome158.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}

#[test]
fn input_capabilities_matches_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("input_capabilities_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("input_capabilities_chrome158.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}

#[test]
fn host_input_capabilities_is_preserved_and_brands_composition_values() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::run_js_checked(
        scope,
        r#"(() => {const states=new WeakMap();class HostCapabilities {constructor(){states.set(this,true)}get firesTouchEvents(){if(!states.has(this))throw new TypeError('brand');return states.get(this)}};globalThis.InputDeviceCapabilities=HostCapabilities;globalThis.original=HostCapabilities})()"#,
    );
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><body>");
    let source = v8::String::new(scope, r#"(() => {const value=new InputDeviceCapabilities();let rejected=false;try{new CompositionEvent('x',{sourceCapabilities:{}})}catch(e){rejected=e.name==='TypeError'};return JSON.stringify([InputDeviceCapabilities===original,new CompositionEvent('x',{sourceCapabilities:value}).sourceCapabilities===value,rejected])})()"#).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(result, "[true,true,true]");
    reset();
}

#[test]
fn shared_ui_constructors_preserve_capability_and_read_order() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("ui_capabilities_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("ui_capabilities_chrome158.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}

#[test]
fn fallback_realm_accepts_genuine_foreign_host_capability() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let parent = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, parent);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><body>");
    let child = v8::Context::new(scope, Default::default());
    child.set_security_token(parent.get_security_token(scope));
    {
        let scope = &mut v8::ContextScope::new(scope, child);
        crate::browser_env::run_js_checked(
            scope,
            r#"(() => {const states=new WeakMap();globalThis.hostReads=0;class HostBase {constructor(){states.set(this,true)}get firesTouchEvents(){hostReads++;if(!states.has(this))throw new TypeError('brand');return states.get(this)}};class HostCapabilities extends HostBase {};globalThis.InputDeviceCapabilities=HostCapabilities})()"#,
        );
        crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
    }
    let key = v8::String::new(scope, "child").unwrap();
    parent
        .global(scope)
        .set(scope, key.into(), child.global(scope).into());
    let source = v8::String::new(scope, r#"(() => {
      const cap=new child.InputDeviceCapabilities();Object.setPrototypeOf(cap,null);
      function LocalTarget(){} const cross=Reflect.construct(child.InputDeviceCapabilities,[],LocalTarget);
      Object.defineProperty(child.InputDeviceCapabilities.prototype,'firesTouchEvents',{configurable:true,get(){throw new Error('poison')}});
      let rejected=false;try{new UIEvent('x',{sourceCapabilities:{}})}catch(e){rejected=e.name==='TypeError'}
      child.hostReads=0;const same=new CompositionEvent('x',{sourceCapabilities:cap}).sourceCapabilities===cap;const calls=child.hostReads;return JSON.stringify([same,new UIEvent('x',{sourceCapabilities:cap}).sourceCapabilities===cap,rejected,new UIEvent('x',{sourceCapabilities:cross}).sourceCapabilities===cross,calls]);
    })()"#).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(result, "[true,true,true,true,1]");
    reset();
}

#[test]
fn invalid_host_capability_prototype_walk_fails_closed() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::run_js_checked(
        scope,
        r#"(() => {function Host(){};Host.prototype=new Proxy({}, {getPrototypeOf(){throw new Error('hostile prototype')}});globalThis.InputDeviceCapabilities=Host})()"#,
    );
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><body>");
    let source = v8::String::new(scope, r#"(() => {try{new UIEvent('x',{sourceCapabilities:new InputDeviceCapabilities()});return 'accepted'}catch(e){return e.name}})()"#).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(result, "TypeError");
    reset();
}

#[test]
fn host_capability_non_getter_shadow_is_not_bypassed() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::run_js_checked(
        scope,
        r#"(() => {class Base {get firesTouchEvents(){return true}};class Host extends Base {};Object.defineProperty(Host.prototype,'firesTouchEvents',{value:true});globalThis.InputDeviceCapabilities=Host})()"#,
    );
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><body>");
    let source = v8::String::new(scope, r#"(() => {try{new UIEvent('x',{sourceCapabilities:new InputDeviceCapabilities()});return 'accepted'}catch(e){return e.name}})()"#).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(result, "TypeError");
    reset();
}
