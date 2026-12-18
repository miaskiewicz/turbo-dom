//! turbo-dom#73: URL-reflecting `src` / `href` getters parse the attribute against the document
//! base URL (`<base href>`, else the document URL), against the Chrome 156 control
//! (`reflected_urls_probe.js` + `reflected_urls_cases.json` -> `reflected_urls_chrome156.json`,
//! recorded by scripts/select-element-chrome-control.mjs).
use super::*;
use sha2::{Digest, Sha256};

const PROBE: &str = include_str!("reflected_urls_probe.js");
const CASES: &[u8] = include_bytes!("reflected_urls_cases.json");
const CONTROL: &str = include_str!("reflected_urls_chrome156.json");

#[test]
fn reflected_urls_parse_against_the_document_base_like_chrome156() {
    let control: serde_json::Value = serde_json::from_str(CONTROL).unwrap();
    assert!(control["browser"]
        .as_str()
        .unwrap()
        .starts_with("Chrome/156."));
    assert_eq!(control["errors"], serde_json::json!([]));
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", Sha256::digest(PROBE.as_bytes()))
    );
    assert_eq!(
        control["casesSha256"],
        format!("{:x}", Sha256::digest(CASES))
    );
    let cases: serde_json::Value = serde_json::from_slice(CASES).unwrap();
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, cases[0]["html"].as_str().unwrap());
    {
        let id = context.get_slot::<DomContextId>().unwrap().0;
        let _dom = DomScope::enter(id);
        event_handlers::install(scope, None, "http://127.0.0.1/page/");
    }
    let code = format!("JSON.stringify({})", PROBE.trim().trim_end_matches(';'));
    let code = v8::String::new(scope, &code).unwrap();
    let value = {
        v8::tc_scope!(let scope, scope);
        v8::Script::compile(scope, code, None)
            .and_then(|script| script.run(scope))
            .unwrap_or_else(|| panic!("{}", scope.exception().unwrap().to_rust_string_lossy(scope)))
            .to_rust_string_lossy(scope)
    };
    let actual: serde_json::Value = serde_json::from_str(&value).unwrap();
    let expected = &control["result"][0]["result"];
    let mismatches: Vec<String> = expected
        .as_object()
        .unwrap()
        .iter()
        .filter(|(key, value)| &actual[key.as_str()] != *value)
        .map(|(key, value)| format!("{key}\n  binding: {}\n  chrome:  {value}", actual[key]))
        .collect();
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
    reset();
}

#[test]
fn frozen_base_native_history_causal_repro() {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><base href=assets/><a href=edit></a>",
    );
    let id = context.get_slot::<DomContextId>().unwrap().0;
    let _dom = DomScope::enter(id);
    event_handlers::install(scope, None, "https://example.com/shop/list");
    let source = v8::String::new(scope, "globalThis.a=document.querySelector('a');globalThis.b=document.querySelector('base');JSON.stringify([a.href])").unwrap();
    let before = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(before, r#"["https://example.com/shop/assets/edit"]"#);
    event_handlers::install(scope, None, "https://example.com/new/list");
    let source = v8::String::new(scope, "JSON.stringify([a.href])").unwrap();
    let after = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(after, r#"["https://example.com/shop/assets/edit"]"#);
    reset();
}

#[test]
fn handler_frozen_base_native_matches_chrome158_lifecycle() {
    for (probe, control) in [
        (
            include_str!("../tests/oracles/frozen-base-593/probe.js"),
            include_str!("../tests/oracles/frozen-base-593/chrome158-final.json"),
        ),
        (
            include_str!("../tests/oracles/frozen-base-593/probe-extra.js"),
            include_str!("../tests/oracles/frozen-base-593/chrome158-boundaries-final.json"),
        ),
        (
            include_str!("../tests/oracles/frozen-base-593/probe-attrs.js"),
            include_str!("../tests/oracles/frozen-base-593/chrome158-attrs.json"),
        ),
        (
            include_str!("../tests/oracles/frozen-base-593/probe-trusted.js"),
            include_str!("../tests/oracles/frozen-base-593/chrome158-trusted.json"),
        ),
        (
            include_str!("../tests/oracles/frozen-base-593/probe-c0.js"),
            include_str!("../tests/oracles/frozen-base-593/chrome158-c0.json"),
        ),
        (
            include_str!("../tests/oracles/frozen-base-593/order/probe.js"),
            include_str!("../tests/oracles/frozen-base-593/order/chrome158.json"),
        ),
        (
            include_str!("../tests/oracles/frozen-base-593/moves/probe.js"),
            include_str!("../tests/oracles/frozen-base-593/moves/chrome158.json"),
        ),
        (
            include_str!("../tests/oracles/frozen-base-593/invalid-form/probe.js"),
            include_str!("../tests/oracles/frozen-base-593/invalid-form/chrome158.json"),
        ),
        (
            include_str!("../tests/oracles/frozen-base-593/templates/probe.js"),
            include_str!("../tests/oracles/frozen-base-593/templates/chrome158.json"),
        ),
        (
            include_str!("../tests/oracles/frozen-base-593/shadow/probe.js"),
            include_str!("../tests/oracles/frozen-base-593/shadow/chrome158.json"),
        ),
    ] {
        let control: serde_json::Value = serde_json::from_str(control).unwrap();
        assert_eq!(control["browser"], "158.0.8127.88");
        assert_eq!(control["v8"], "15.8.62.31");
        assert_eq!(
            control["probeSha256"],
            format!("{:x}", Sha256::digest(probe.as_bytes()))
        );
        super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><html><head></head><body></body></html>",
        );
        let id = context.get_slot::<DomContextId>().unwrap().0;
        let _dom = DomScope::enter(id);
        crate::browser_env::run_js_checked(scope, "Object.assign(location,{href:'https://example.com/shop/list',origin:'https://example.com',protocol:'https:',host:'example.com',hostname:'example.com',port:'',pathname:'/shop/list',search:'',hash:''})");
        event_handlers::install(scope, None, "https://example.com/shop/list");
        let source = v8::String::new(scope, &format!("JSON.stringify({probe})")).unwrap();
        v8::tc_scope!(let scope, scope);
        let actual = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
        let actual = actual
            .unwrap_or_else(|| panic!("{}", scope.exception().unwrap().to_rust_string_lossy(scope)))
            .to_rust_string_lossy(scope);
        let actual: serde_json::Value = serde_json::from_str(&actual).unwrap();
        let mismatches = actual
            .as_array()
            .unwrap()
            .iter()
            .zip(control["rows"].as_array().unwrap())
            .filter(|(a, b)| a != b)
            .map(|(a, b)| format!("actual: {a}\nchrome: {b}"))
            .collect::<Vec<_>>();
        assert_eq!(
            actual.as_array().unwrap().len(),
            control["rows"].as_array().unwrap().len()
        );
        assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
        reset();
    }
}

#[test]
fn frozen_base_native_parser_documents_and_stream_reset() {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><base href=assets/><a href=edit></a>",
    );
    let id = context.get_slot::<DomContextId>().unwrap().0;
    let _dom = DomScope::enter(id);
    event_handlers::install(scope, None, "https://example.com/shop/list");
    let source = v8::String::new(scope, r#"(()=>{
      const inert=new DOMParser().parseFromString('<base href="https://parsed.test/assets/"><a href="edit"></a>','text/html');
      if(inert.baseURI!=='https://parsed.test/assets/'||inert.querySelector('a').href!=='https://parsed.test/assets/edit')throw Error('parsed inert base');
      document.open();document.write('<base href="written/"><a href="edit"></a>');document.close();
      return JSON.stringify([document.baseURI,document.querySelector('a').href]);
    })()"#).unwrap();
    v8::tc_scope!(let scope, scope);
    let actual = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
    let actual = actual
        .unwrap_or_else(|| panic!("{}", scope.exception().unwrap().to_rust_string_lossy(scope)))
        .to_rust_string_lossy(scope);
    assert_eq!(
        actual,
        r#"["https://example.com/shop/written/","https://example.com/shop/written/edit"]"#
    );
    reset();
}

#[test]
fn frozen_base_native_collection_preserves_frozen_provenance() {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    let context = {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><base href=assets/><a href=edit></a>",
        );
        let _dom = DomScope::enter(context.get_slot::<DomContextId>().unwrap().0);
        event_handlers::install(scope, None, "https://example.com/shop/list");
        event_handlers::install(scope, None, "https://example.com/new/list");
        crate::browser_env::run_js_checked(scope, "(()=>{const garbage=document.createElement('section');garbage.innerHTML='<i>garbage</i>';})()");
        v8::Global::new(scope, context)
    };
    for _ in 0..3 {
        isolate.low_memory_notification();
    }
    v8::scope!(let scope, isolate);
    let context = v8::Local::new(scope, &context);
    let scope = &mut v8::ContextScope::new(scope, context);
    let _dom = DomScope::enter(context.get_slot::<DomContextId>().unwrap().0);
    let budget = turbo_dom_parser::rtdom::tree::CollectionBudget {
        max_nodes: 100_000,
        max_edges: 1_000_000,
        max_payload_bytes: 16 * 1024 * 1024,
    };
    for pass in 0..2 {
        let report = storage_ownership::collect_native_storage(scope, budget, 32).unwrap();
        assert!(!report.documents.is_empty());
        let reclaimed: usize = report
            .documents
            .iter()
            .map(|(_, report)| report.reclaimed_nodes)
            .sum();
        if pass == 0 {
            assert!(reclaimed > 0, "disconnected garbage was reclaimed");
        } else {
            assert_eq!(reclaimed, 0);
        }
        let source = v8::String::new(
            scope,
            "JSON.stringify([document.baseURI,document.querySelector('a').href])",
        )
        .unwrap();
        let actual = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_rust_string_lossy(scope);
        assert_eq!(
            actual,
            r#"["https://example.com/shop/assets/","https://example.com/shop/assets/edit"]"#
        );
    }
    reset();
}

#[test]
fn frozen_base_native_reused_context_attach_seeds_new_trusted_url() {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><base href=old/>");
    let _dom = DomScope::enter(context.get_slot::<DomContextId>().unwrap().0);
    event_handlers::install(scope, None, "https://example.com/first/list");
    attach_document(
        scope,
        Tree::parse_with_processing_instructions(
            "<!doctype html><base href=assets/><a href=edit></a>",
        ),
    );
    event_handlers::install(scope, None, "https://example.com/second/list");
    event_handlers::install(scope, None, "https://example.com/third/list");
    let source = v8::String::new(
        scope,
        "JSON.stringify([document.URL,document.baseURI,document.querySelector('a').href])",
    )
    .unwrap();
    let actual = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(
        actual,
        r#"["https://example.com/third/list","https://example.com/second/assets/","https://example.com/second/assets/edit"]"#
    );
    reset();
}

#[test]
fn frozen_base_native_ordinary_mutations_do_not_rescan_existing_nodes() {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><main id=target><div></div></main>",
    );
    let _dom = DomScope::enter(context.get_slot::<DomContextId>().unwrap().0);
    DOM.with(|dom| {
        dom.borrow_mut()
            .as_mut()
            .unwrap()
            .document_base
            .scanned_allocations = 0
    });
    let target = with_tree(|tree| tree.get_element_by_id("target"))
        .flatten()
        .unwrap();
    for index in 0..50 {
        with_tree_mut(|tree| tree.set_attribute(target, "data-test", &index.to_string()));
    }
    assert_eq!(
        DOM.with(|dom| dom
            .borrow()
            .as_ref()
            .unwrap()
            .document_base
            .scanned_allocations),
        0
    );
    with_tree_mut(|tree| tree.create_element("div"));
    assert_eq!(
        DOM.with(|dom| dom
            .borrow()
            .as_ref()
            .unwrap()
            .document_base
            .scanned_allocations),
        1
    );
    reset();
}

#[test]
fn frozen_base_native_shadow_base_writes_leave_document_base_unchanged() {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><base href=assets/><div></div>",
    );
    let _dom = DomScope::enter(context.get_slot::<DomContextId>().unwrap().0);
    event_handlers::install(scope, None, "https://example.com/shop/list");
    crate::browser_env::run_js_checked(scope, "globalThis.baseShadow=document.querySelector('div').attachShadow({mode:'open'});baseShadow.innerHTML='<base href=wrong/>'");
    event_handlers::install(scope, None, "https://example.com/new/list");
    let source = v8::String::new(scope, "(()=>{baseShadow.querySelector('base').href='other/';baseShadow.querySelector('base').target='_blank';return document.baseURI;})()").unwrap();
    let actual = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(actual, "https://example.com/shop/assets/");
    reset();
}

fn base_work_fixture(html: &str, check: impl FnOnce(&mut v8::PinScope)) {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, html);
    let _dom = DomScope::enter(context.get_slot::<DomContextId>().unwrap().0);
    event_handlers::install(scope, None, "https://example.com/shop/list");
    event_handlers::install(scope, None, "https://example.com/new/list");
    document_base::WORK.with(|work| work.set([0; 3]));
    check(scope);
    reset();
}

#[test]
fn frozen_base_native_unchanged_two_base_order_does_not_visit_unrelated_prefix_or_tail() {
    let html = format!(
        "<!doctype html><body>{}<base href=assets/><base href=other/><i id=target></i>{}",
        "<div></div>".repeat(100),
        "<div></div>".repeat(100)
    );
    base_work_fixture(&html, |_| {
        let target = with_tree(|tree| tree.get_element_by_id("target"))
            .flatten()
            .unwrap();
        for index in 0..25 {
            with_tree_mut(|tree| tree.set_attribute(target, "data-test", &index.to_string()));
        }
        eprintln!(
            "two_base_unrelated_siblings={:?}",
            document_base::WORK.with(|work| work.get())
        );
        assert_eq!(
            document_base::WORK.with(|work| work.get()[2]),
            0,
            "unrelated writes need no child-order walk"
        );
    });
}

#[test]
fn frozen_base_native_many_base_members_use_linear_lookups() {
    let html = format!(
        "<!doctype html><body>{}<i id=target></i>",
        "<base href=assets/>".repeat(100)
    );
    base_work_fixture(&html, |_| {
        let target = with_tree(|tree| tree.get_element_by_id("target"))
            .flatten()
            .unwrap();
        for index in 0..25 {
            with_tree_mut(|tree| tree.set_attribute(target, "data-test", &index.to_string()));
        }
        eprintln!(
            "many_base_members={:?}",
            document_base::WORK.with(|work| work.get())
        );
        assert!(
            document_base::WORK.with(|work| work.get()[1]) <= 2500,
            "at most one member lookup per connected base and write"
        );
    });
}

#[test]
fn frozen_base_native_detached_base_creation_does_not_rescan_prior_candidates() {
    base_work_fixture("<!doctype html><body><i></i>", |_| {
        for _ in 0..25 {
            with_tree_mut(|tree| tree.create_element("base"));
        }
        eprintln!(
            "detached_base_creation={:?}",
            document_base::WORK.with(|work| work.get())
        );
        assert_eq!(
            document_base::WORK.with(|work| work.get()[0]),
            0,
            "unchanged connected checkpoint skips prior candidates"
        );
    });
}

#[test]
fn frozen_base_native_invalid_form_actions_match_chrome158() {
    let control: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/oracles/frozen-base-593/invalid-form/chrome158.json"
    ))
    .unwrap();
    let mismatches = control["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| {
            let raw = row[0].as_str().unwrap();
            let actual = invalid_form_action(raw);
            (actual != row[1].as_str().unwrap())
                .then(|| format!("{raw:?}: {actual:?} != {}", row[1]))
        })
        .collect::<Vec<_>>();
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
#[cfg(feature = "host-internals")]
fn handler_document_urls_seed_frozen_bases_and_follow_history_without_a_base() {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let template = auxiliary_window_proxy::template(scope);
    let context = v8::Context::new(
        scope,
        v8::ContextOptions {
            global_template: Some(template),
            ..Default::default()
        },
    );
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><base href=assets/><a href=edit></a>",
    );
    crate::browser_env::run_js_checked(scope, "Object.assign(location,{href:'https://example.test/shop/list',origin:'https://example.test',protocol:'https:',host:'example.test',hostname:'example.test',port:'',pathname:'/shop/list',search:'',hash:''})");
    assert!(auxiliary_contexts::install(
        scope,
        context,
        "https://example.test/shop/list",
        None,
    ));
    let source = v8::String::new(
        scope,
        r#"JSON.stringify((()=>{
          const link=document.querySelector('a');
          const read=()=>[document.URL,document.baseURI,link.href];
          const rows=[read()];
          history.pushState({},'', '/next/page');
          rows.push(read());
          document.querySelector('base').remove();
          rows.push(read());
          return rows;
        })())"#,
    )
    .unwrap();
    v8::tc_scope!(let scope, scope);
    let actual = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", scope.exception().unwrap().to_rust_string_lossy(scope)))
        .to_rust_string_lossy(scope);
    assert_eq!(
        actual,
        r#"[["https://example.test/shop/list","https://example.test/shop/assets/","https://example.test/shop/assets/edit"],["https://example.test/next/page","https://example.test/shop/assets/","https://example.test/shop/assets/edit"],["https://example.test/next/page","https://example.test/next/page","https://example.test/next/edit"]]"#
    );
    reset();
}
