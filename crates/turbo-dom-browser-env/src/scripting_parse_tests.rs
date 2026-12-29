//! Live and inert document parser policy (#696).
use super::*;

const HTML: &str = concat!(
    "<!doctype html><body><noscript id=off>",
    "<script id=hidden>globalThis.hiddenRan=1</script>",
    "<b id=hiddenElement>hidden</b></noscript>",
    "<script id=outside nonce=real>globalThis.outsideRan=1</script>",
    "<template id=template><script id=templateScript>globalThis.templateRan=1</script></template>"
);

fn evaluate(scope: &mut v8::PinScope, source: &str) -> String {
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, source).unwrap();
    v8::Script::compile(scope, source, None)
        .and_then(|code| code.run(scope))
        .unwrap_or_else(|| panic!("{}", scope.exception().unwrap().to_rust_string_lossy(scope)))
        .to_rust_string_lossy(scope)
}

fn live_document(scope: &mut v8::PinScope) {
    let observed = evaluate(
        scope,
        "JSON.stringify([document.querySelectorAll('script').length,document.getElementById('hidden')===null,document.getElementById('hiddenElement')===null,document.getElementById('off').firstChild.nodeType,document.getElementById('off').textContent])",
    );
    let expected = serde_json::json!([
        1,
        true,
        true,
        3,
        "<script id=hidden>globalThis.hiddenRan=1</script><b id=hiddenElement>hidden</b>"
    ]);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&observed).unwrap(),
        expected
    );
    let name = v8::String::new(scope, "document").unwrap();
    let document = scope
        .get_current_context()
        .global(scope)
        .get(scope, name.into())
        .unwrap();
    let document = v8::Local::<v8::Object>::try_from(document).unwrap();
    let scripts = script_state::parser_scripts(scope, document);
    assert_eq!(scripts.len(), 1);
    let prepared = script_state::prepare_script(scope, scripts[0]).unwrap();
    assert!(prepared.parser_inserted);
    assert_eq!(prepared.source, "globalThis.outsideRan=1");
    evaluate(scope, &prepared.source);
    assert_eq!(
        evaluate(
            scope,
            "JSON.stringify([outsideRan,typeof hiddenRan,typeof templateRan])"
        ),
        "[1,\"undefined\",\"undefined\"]"
    );
    assert!(script_state::prepare_script(scope, scripts[0]).is_none());
}

#[test]
fn scripting_parse_live_root_has_no_noscript_parser_work() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, HTML);
    live_document(scope);
    reset();
}

#[test]
fn scripting_parse_live_independent_has_no_noscript_parser_work() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, HTML);
    live_document(scope);
    reset();
}

#[test]
fn scripting_parse_domparser_remains_inert_markup() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body>");
    assert_eq!(
        evaluate(
            scope,
            r#"JSON.stringify((()=>{const d=new DOMParser().parseFromString('<body><noscript><p id=a>A</p><p id=b>B</p></noscript><script>globalThis.inertRan=1</script>', 'text/html');return [d.querySelectorAll('noscript p').length,d.getElementById('a').textContent,d.getElementById('b').textContent,typeof inertRan];})())"#
        ),
        "[2,\"A\",\"B\",\"undefined\"]"
    );
    reset();
}
