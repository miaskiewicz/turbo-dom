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

fn install_mode(scope: &mut v8::PinScope, mode: &str) {
    let units = HTML.encode_utf16().collect::<Vec<_>>();
    with_checked_bootstrap(|| match mode {
        "independent-units" => install_independent_html_units(scope, &units),
        "independent-positions" => install_independent_utf16_source_positions(scope, &units),
        "root-positions" => install_with_utf16_source_positions(scope, &units),
        "root-scalar-positions" => install_with_html_source_positions(scope, HTML),
        "srcdoc" => install_independent_srcdoc_units(scope, &units, false),
        "srcdoc-positions" => install_independent_srcdoc_units(scope, &units, true),
        "auxiliary" => auxiliary_contexts::initialize_document(scope, HTML),
        "auxiliary-positions" => {
            auxiliary_contexts::initialize_utf16_source_positions(scope, &units)
        }
        "staged-root" => auxiliary_contexts::initialize_root_document(scope, HTML),
        "staged-root-positions" => {
            auxiliary_contexts::initialize_root_utf16_source_positions(scope, &units)
        }
        _ => unreachable!("fixed test mode list"),
    });
}

#[test]
fn scripting_parse_all_live_unit_position_and_staged_paths_agree() {
    tests::init_v8();
    for mode in [
        "independent-units",
        "independent-positions",
        "root-positions",
        "root-scalar-positions",
        "srcdoc",
        "srcdoc-positions",
        "auxiliary",
        "auxiliary-positions",
        "staged-root",
        "staged-root-positions",
    ] {
        let isolate = &mut tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        eprintln!("scripting parse live mode: {mode}");
        install_mode(scope, mode);
        live_document(scope);
        reset();
    }
}

#[test]
fn scripting_parse_snapshot_installs_the_same_raw_tree() {
    tests::init_v8();
    let mut window = install_from_snapshot(HTML).expect("snapshot available");
    let (isolate, context) = window.parts();
    v8::scope!(let scope, isolate);
    let context = v8::Local::new(scope, context);
    let scope = &mut v8::ContextScope::new(scope, context);
    live_document(scope);
    reset();
}

#[test]
fn scripting_parse_active_replacement_preserves_old_node_owner() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(
        scope,
        "<!doctype html><body><noscript id=retained><b id=old>old</b></noscript>",
    );
    evaluate(
        scope,
        "globalThis.retained=document.getElementById('retained');'saved'",
    );
    let name = v8::String::new(scope, "document").unwrap();
    let document = scope
        .get_current_context()
        .global(scope)
        .get(scope, name.into())
        .unwrap();
    let document = v8::Local::<v8::Object>::try_from(document).unwrap();
    let units = HTML.encode_utf16().collect::<Vec<_>>();
    let parser_work = replace_document_content(scope, document, &units).unwrap();
    assert_eq!(parser_work.len(), 1);
    assert_eq!(
        script_state::prepare_script(scope, parser_work[0])
            .unwrap()
            .source,
        "globalThis.outsideRan=1"
    );
    assert_eq!(evaluate(scope, "JSON.stringify([document.querySelectorAll('script').length,document.getElementById('hidden')===null,retained.textContent,retained.isConnected,retained.ownerDocument===document])"), "[1,true,\"<b id=old>old</b>\",false,true]");
    reset();
}

#[test]
fn scripting_parse_dynamic_noscript_keeps_normal_script_admission() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body>");
    evaluate(scope, "(()=>{const n=document.createElement('noscript'),s=document.createElement('script');s.textContent='globalThis.dynamicRan=1';n.append(s);document.body.append(n);return 'created'})()");
    let script = evaluate(
        scope,
        "JSON.stringify([document.querySelectorAll('noscript script').length,typeof dynamicRan])",
    );
    assert_eq!(script, "[1,\"undefined\"]");
    let source = v8::String::new(scope, "document.querySelector('noscript script')").unwrap();
    let node = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let node = v8::Local::<v8::Object>::try_from(node).unwrap();
    let prepared = script_state::prepare_script(scope, node).unwrap();
    assert!(!prepared.parser_inserted);
    evaluate(scope, &prepared.source);
    assert_eq!(evaluate(scope, "String(dynamicRan)"), "1");
    reset();
}
