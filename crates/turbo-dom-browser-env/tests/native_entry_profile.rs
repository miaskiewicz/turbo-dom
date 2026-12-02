//! Host-only native entry counts from actual V8 callbacks.
use std::sync::Once;
use turbo_dom_browser_env::{browser_env, native_entry_profile};

fn init_v8() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        v8::V8::set_flags_from_string("--no-concurrent-recompilation --allow-natives-syntax");
        v8::V8::initialize_platform(v8::new_default_platform(0, false).make_shared());
        v8::V8::initialize();
    });
}

#[test]
fn host_session_counts_slow_fast_and_projected_accessors() {
    init_v8();
    let isolate = &mut v8::Isolate::new(Default::default());
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    browser_env::install_independent_html(scope, "<main id=root data-x=1><p>x</p></main>");
    assert!(native_entry_profile::start());
    let code = r#"(() => {
        const root = document.getElementById('root');
        function child(node) { return node.hasChildNodes(); }
        function attr(node) { return node.hasAttribute('data-x'); }
        %PrepareFunctionForOptimization(child); %PrepareFunctionForOptimization(attr);
        child(root); attr(root);
        %OptimizeFunctionOnNextCall(child); %OptimizeFunctionOnNextCall(attr);
        child(root); attr(root);
        const type = root.nodeType;
        document.querySelector('main');
        return String(type) + ':' + typeof globalThis.native_entry_profile;
    })()"#;
    let source = v8::String::new(scope, code).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert_eq!(result.to_rust_string_lossy(scope), "1:undefined");
    let rows = native_entry_profile::finish().unwrap();
    let count = |name: &str| {
        rows.iter()
            .find(|(key, _)| key == name)
            .map_or(0, |(_, count)| *count)
    };
    assert!(count("fast:Node.hasChildNodes") > 0, "{rows:?}");
    assert!(count("fast:Element.hasAttribute") > 0, "{rows:?}");
    assert!(count("accessor:get:Node.nodeType") > 0, "{rows:?}");
    assert!(
        rows.iter()
            .any(|(name, n)| name.starts_with("method:") && *n > 0),
        "{rows:?}"
    );
    assert_eq!(native_entry_profile::finish(), None);
}
