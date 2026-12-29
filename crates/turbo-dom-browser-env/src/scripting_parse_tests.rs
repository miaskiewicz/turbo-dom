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

fn original_wpt(scope: &mut v8::PinScope) -> serde_json::Value {
    use sha2::{Digest, Sha256};
    let html = include_str!(
        "../tests/fixtures/scripting-options/domparsing/DOMParser-parseFromString-html.html"
    );
    let harness = include_str!("../tests/fixtures/scripting-options/resources/testharness.js");
    let report = include_str!("../tests/fixtures/scripting-options/resources/testharnessreport.js");
    for (source, expected) in [
        (
            html,
            "2182f12266e5bafb2e1dacbd649b1bc067deab5c3a65b6bd9ae6e2e90c071e85",
        ),
        (
            harness,
            "7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
        ),
        (
            report,
            "3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae",
        ),
    ] {
        assert_eq!(format!("{:x}", Sha256::digest(source.as_bytes())), expected);
    }
    // Test host pumps only zero-delay tasks. These original tests are synchronous.
    evaluate(
        scope,
        r#"globalThis.__wptTasks=[];globalThis.__wptResult={tests:[],complete:null};globalThis.setTimeout=(fn,delay=0,...args)=>{const task={fn,delay,args,live:true};__wptTasks.push(task);return __wptTasks.length};globalThis.clearTimeout=id=>{if(__wptTasks[id-1])__wptTasks[id-1].live=false};'host-ready'"#,
    );
    let source = Tree::parse(html);
    let scripts = source
        .handles()
        .filter(|&node| source.local_name(node) == Some("script"))
        .collect::<Vec<_>>();
    assert_eq!(scripts.len(), 3);
    for node in scripts {
        match source.get_attribute(node, "src") {
            Some("/resources/testharness.js") => {
                evaluate(scope, harness);
                evaluate(scope, "setup({output:false,explicit_done:true});add_result_callback(t=>__wptResult.tests.push({name:t.name,status:t.status,message:t.message}));add_completion_callback((tests,status)=>{__wptResult.complete={status:status.status,message:status.message,count:tests.length}});'callbacks-ready'");
            }
            Some("/resources/testharnessreport.js") => {
                evaluate(scope, report);
            }
            Some(other) => panic!("unreviewed WPT resource {other}"),
            None => {
                evaluate(scope, &source.text_content(node));
            }
        }
    }
    let result = evaluate(scope, "dispatchEvent(new Event('load'));done();for(let i=0;i<__wptTasks.length;i++){if(i>=100)throw Error('unit task budget');const task=__wptTasks[i];if(task.live&&Number(task.delay)===0){task.live=false;task.fn(...task.args)}}JSON.stringify(__wptResult)");
    serde_json::from_str(&result).unwrap()
}

#[test]
fn scripting_parse_original_wpt_domparser_keeps_scripting_disabled() {
    tests::init_v8();
    for mode in [DomConformance::Spec, DomConformance::Chrome158] {
        let isolate = &mut tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        set_dom_conformance(scope, mode);
        install_with_html_checked(scope, "<!doctype html><body>");
        let result = original_wpt(scope);
        eprintln!("original DOMParser WPT {mode:?}: {result}");
        assert_eq!(result["complete"]["status"], 0, "{result}");
        assert_eq!(result["complete"]["count"], 10, "{result}");
        let tests = result["tests"].as_array().unwrap();
        assert_eq!(tests.len(), 10);
        assert!(tests.iter().all(|test| test["status"] == 0), "{result}");
        reset();
    }
}
