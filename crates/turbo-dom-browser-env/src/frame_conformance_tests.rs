use super::*;

fn json(scope: &mut v8::PinScope, source: &str) -> serde_json::Value {
    with_checked_bootstrap(|| json_checked(scope, source))
}

fn json_checked(scope: &mut v8::PinScope, source: &str) -> serde_json::Value {
    let source = v8::String::new(scope, &format!("JSON.stringify({source})")).unwrap();
    v8::tc_scope!(let catch, scope);
    let result = v8::Script::compile(catch, source, None)
        .and_then(|code| code.run(catch))
        .unwrap_or_else(|| panic!("{}", catch.exception().unwrap().to_rust_string_lossy(catch)));
    serde_json::from_str(&result.to_rust_string_lossy(catch)).unwrap()
}

const CONTROLS: &str = r#"w => {
    let accepted = false;
    try { accepted = w.document.createProcessingInstruction('\ufffd', '').target === '\ufffd'; }
    catch (e) { if (e.name !== 'InvalidCharacterError') throw e; }
    const order = [], t = new w.EventTarget();
    t.addEventListener('x', () => order.push('bubble'));
    t.addEventListener('x', () => order.push('capture'), true);
    t.dispatchEvent(new w.Event('x'));
    return [accepted, typeof w.DOMError, order.join(',')];
}"#;

fn expected(mode: DomConformance) -> serde_json::Value {
    if mode == DomConformance::Spec {
        serde_json::json!([true, "undefined", "capture,bubble"])
    } else {
        serde_json::json!([false, "function", "bubble,capture"])
    }
}

struct ClearInit;
impl Drop for ClearInit {
    fn drop(&mut self) {
        clear_init_scripts();
    }
}
fn register_boot_control() -> ClearInit {
    add_init_script("globalThis.bootMode = (() => { try { document.createProcessingInstruction('\\ufffd', ''); return typeof DOMError === 'undefined'; } catch (e) { return e.name === 'InvalidCharacterError' ? false : String(e); } })()");
    ClearInit
}

#[test]
fn actual_frames_inherit_native_owner_policy_and_isolate_realms() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let chrome = v8::Context::new(scope, Default::default());
    let spec = v8::Context::new(scope, Default::default());
    // Same-origin access permits genuine cross-root adoption and borrowed APIs.
    spec.set_security_token(chrome.get_security_token(scope));
    for (context, mode) in [
        (chrome, DomConformance::Chrome158),
        (spec, DomConformance::Spec),
    ] {
        let scope = &mut v8::ContextScope::new(scope, context);
        if mode == DomConformance::Spec {
            set_dom_conformance(scope, mode);
        }
        install_independent_html_checked(scope, "<!doctype html><body><iframe></iframe>");
        let other = if context == spec { chrome } else { spec };
        let name = v8::String::new(scope, "peer").unwrap();
        let global = other.global(scope);
        context.global(scope).set(scope, name.into(), global.into());
    }
    let _clear_init = register_boot_control();
    for (context, mode) in [
        (spec, DomConformance::Spec),
        (chrome, DomConformance::Chrome158),
    ] {
        let scope = &mut v8::ContextScope::new(scope, context);
        let result = json(
            scope,
            &format!(
                r#"(() => {{
          const control = ({CONTROLS});
          const f = document.querySelector('iframe');
          Object.defineProperty(f, 'ownerDocument', {{get(){{throw Error('guest owner')}}}});
          Object.defineProperty(f, 'isConnected', {{get(){{throw Error('guest connection')}}}});
          f.__realm = peer; f.domConformance = 'forged';
          const getter = Object.getOwnPropertyDescriptor(peer.HTMLIFrameElement.prototype, 'contentWindow').get;
          const first = getter.call(f), result = [control(globalThis), control(first)];
          if (first.bootMode !== result[0][0]) throw Error('init policy');
          const nested = first.document.createElement('iframe'); first.document.body.append(nested);
          result.push(control(nested.contentWindow));
          const sibling = document.createElement('iframe'); document.body.append(sibling);
          result.push(control(sibling.contentWindow));
          f.remove(); document.body.append(f);
          const replacement = f.contentWindow;
          if (replacement === first) throw Error('same frame after replacement');
          result.push(control(replacement));
          peer.document.body.append(f);
          const adopted = getter.call(f);
          result.push(control(adopted), control(replacement));
          document.body.append(f);
          result.push(control(f.contentWindow));
          const d = f.contentDocument; d.open(); d.write('<body><iframe></iframe>'); d.close();
          result.push(control(f.contentWindow), control(d.querySelector('iframe').contentWindow));
          globalThis.keptChild = f.contentWindow;
          return result;
        }})()"#
            ),
        );
        let own = expected(mode);
        let peer = expected(if mode == DomConformance::Spec {
            DomConformance::Chrome158
        } else {
            DomConformance::Spec
        });
        assert_eq!(
            result,
            serde_json::json!([own, own, own, own, own, peer, own, own, own, own])
        );
        let changed = if mode == DomConformance::Spec {
            DomConformance::Chrome158
        } else {
            DomConformance::Spec
        };
        set_dom_conformance(scope, changed);
        assert_eq!(json(scope, &format!("(() => {{ const f=document.createElement('iframe'); document.body.append(f); return [({CONTROLS})(keptChild), ({CONTROLS})(f.contentWindow)]; }})()")), serde_json::json!([expected(mode),expected(changed)]));
        set_dom_conformance(scope, mode);
        // A fresh unrelated context must not inherit the active scope's policy.
        let unrelated = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, unrelated);
        install_independent_html_checked(scope, "<body>");
        assert_eq!(
            json(scope, &format!("({CONTROLS})(globalThis)")),
            expected(DomConformance::Chrome158)
        );
    }
    reset();
}

#[test]
fn actual_frames_inherit_policy_after_snapshot_rehydration() {
    with_snapshot(actual_frames_inherit_native_owner_policy_and_isolate_realms);
}

#[test]
#[cfg(feature = "host-internals")]
fn managed_children_inherit_policy_after_snapshot_rehydration() {
    with_snapshot(|| {
        staged_children_and_navigation_inherit_before_guest_init();
        new_popups_inherit_but_named_targets_keep_their_policy();
    });
}

fn with_snapshot(run: impl FnOnce()) {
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
    run();
}

#[test]
#[cfg(feature = "host-internals")]
fn staged_children_and_navigation_inherit_before_guest_init() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let template = auxiliary_window_proxy::template(scope);
    let parent = v8::Context::new(
        scope,
        v8::ContextOptions {
            global_template: Some(template),
            ..Default::default()
        },
    );
    let scope = &mut v8::ContextScope::new(scope, parent);
    set_dom_conformance(scope, DomConformance::Spec);
    with_checked_bootstrap(|| auxiliary_contexts::initialize_document(scope, "<body>"));
    assert!(auxiliary_contexts::install(
        scope,
        parent,
        "https://mode.test/",
        None
    ));
    let _clear_init = register_boot_control();
    for explicit_chrome in [false, true] {
        let child = auxiliary_window_proxy::create_context(scope, None);
        child.set_security_token(parent.get_security_token(scope));
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            if explicit_chrome {
                set_dom_conformance(scope, DomConformance::Chrome158);
            }
            with_checked_bootstrap(|| auxiliary_contexts::initialize_document(scope, "<body>"));
        }
        assert!(auxiliary_contexts::install_nested(
            scope,
            child,
            parent,
            "https://mode.test/child",
            &[],
            None
        ));
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            assert_eq!(json(scope, "typeof bootMode"), "undefined");
        }
        assert!(auxiliary_contexts::run_init_scripts(scope, child));
        let scope = &mut v8::ContextScope::new(scope, child);
        assert_eq!(json(scope, "bootMode"), !explicit_chrome);
        assert_eq!(
            json(scope, &format!("({CONTROLS})(globalThis)")),
            expected(if explicit_chrome {
                DomConformance::Chrome158
            } else {
                DomConformance::Spec
            })
        );
    }
    // Same-proxy navigation gets policy before parsing/initializing its new DOM.
    let replacement = auxiliary_window_proxy::create_context(scope, Some(parent));
    assert_eq!(
        *replacement.get_slot::<DomConformance>().unwrap(),
        DomConformance::Spec
    );
    {
        let scope = &mut v8::ContextScope::new(scope, replacement);
        with_checked_bootstrap(|| auxiliary_contexts::initialize_document(scope, "<body>"));
    }
    assert!(auxiliary_contexts::commit_navigation(
        scope,
        parent,
        replacement,
        "https://mode.test/new"
    ));
    assert!(auxiliary_contexts::run_init_scripts(scope, replacement));
    {
        let scope = &mut v8::ContextScope::new(scope, replacement);
        assert_eq!(json(scope, "bootMode"), true);
    }
    let separated = auxiliary_window_proxy::create_context(scope, None);
    {
        let scope = &mut v8::ContextScope::new(scope, separated);
        with_checked_bootstrap(|| auxiliary_contexts::initialize_document(scope, "<body>"));
    }
    assert!(auxiliary_contexts::commit_isolated_navigation(
        scope,
        replacement,
        separated,
        "https://other.test/"
    ));
    assert!(auxiliary_contexts::run_init_scripts(scope, separated));
    {
        let scope = &mut v8::ContextScope::new(scope, separated);
        assert_eq!(json(scope, "bootMode"), true);
        assert_eq!(
            json(scope, &format!("({CONTROLS})(globalThis)")),
            expected(DomConformance::Spec)
        );
    }
    reset();
}

#[cfg(feature = "host-internals")]
fn admit_popup<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    source: v8::Local<'s, v8::Context>,
    selected: Option<v8::Local<'s, v8::Context>>,
    _request: &auxiliary_contexts::OpenRequest,
) -> Option<v8::Local<'s, v8::Context>> {
    if let Some(selected) = selected {
        return Some(selected);
    }
    let target = auxiliary_window_proxy::create_context(scope, None);
    target.set_security_token(source.get_security_token(scope));
    {
        let scope = &mut v8::ContextScope::new(scope, target);
        with_checked_bootstrap(|| auxiliary_contexts::initialize_document(scope, "<body>"));
    }
    Some(target)
}

#[test]
#[cfg(feature = "host-internals")]
fn new_popups_inherit_but_named_targets_keep_their_policy() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let template = auxiliary_window_proxy::template(scope);
    let parent = v8::Context::new(
        scope,
        v8::ContextOptions {
            global_template: Some(template),
            ..Default::default()
        },
    );
    let scope = &mut v8::ContextScope::new(scope, parent);
    set_dom_conformance(scope, DomConformance::Spec);
    with_checked_bootstrap(|| auxiliary_contexts::initialize_document(scope, "<body>"));
    assert!(auxiliary_contexts::install(
        scope,
        parent,
        "https://mode.test/",
        Some(auxiliary_contexts::AuxiliaryHost {
            open: admit_popup,
            close: |_, _| true,
        })
    ));
    assert_eq!(json(scope, &format!("(() => {{ globalThis.keptPopup = open('', 'mode'); return ({CONTROLS})(keptPopup); }})()")), expected(DomConformance::Spec));
    set_dom_conformance(scope, DomConformance::Chrome158);
    assert_eq!(json(scope, &format!("(() => {{ if (open('', 'mode') !== keptPopup) throw Error('named target identity'); return [({CONTROLS})(keptPopup), ({CONTROLS})(open('', '_blank'))]; }})()")), serde_json::json!([expected(DomConformance::Spec),expected(DomConformance::Chrome158)]));
    reset();
}
