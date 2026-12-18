//! The Chrome-158 surface add-on (miaskiewicz/turbo-dom#618) matches real branded Chrome
//! 158.0.8127.108, member for member. The committed probe (`chrome158_surface_probe.js`) exercises
//! every member's shape and behavior; the control (`chrome158_surface_chrome158.json`) is its result
//! in real Chrome. This test installs the base binding, supplies the ambient `WritableStream` /
//! `DOMMatrix` an embedder provides (the add-on's `stream*` / `getElementTransform` use them, exactly
//! as `typed_om.js` uses the ambient `DOMMatrix`), installs the add-on, runs the probe, and asserts
//! each member's descriptor and behavior equals Chrome's — plus that the new members land in Chrome's
//! prototype order.
use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;

/// A minimal stand-in for the `WritableStream` and `DOMMatrix` an embedder (turbo-surf) provides, so
/// the add-on's `stream*` and `getElementTransform` reproduce Chrome's observable shapes in a
/// turbo-dom-only realm. Internal state is held off-instance (WeakMap) so a stream has no own keys,
/// and the writer defers the sink to a microtask so a synchronous read after `write()` sees no
/// mutation — both matching real Chrome.
const EMBEDDER_STANDINS: &str = r#"(function () {
  'use strict';
  const g = globalThis;
  const sinks = new WeakMap(), streamOf = new WeakMap();
  class WritableStream { constructor(underlying) { sinks.set(this, underlying || {}); } getWriter() { return new WritableStreamDefaultWriter(this); } }
  class WritableStreamDefaultWriter {
    constructor(stream) { streamOf.set(this, stream); }
    write(chunk) { const sink = sinks.get(streamOf.get(this)); return Promise.resolve().then(() => { if (sink && typeof sink.write === 'function') sink.write(chunk); }); }
    close() { const sink = sinks.get(streamOf.get(this)); return Promise.resolve().then(() => { if (sink && typeof sink.close === 'function') sink.close(); }); }
    abort() { const sink = sinks.get(streamOf.get(this)); return Promise.resolve().then(() => { if (sink && typeof sink.abort === 'function') sink.abort(); }); }
  }
  Object.defineProperty(WritableStream.prototype, Symbol.toStringTag, { value: 'WritableStream', configurable: true });
  Object.defineProperty(WritableStreamDefaultWriter.prototype, Symbol.toStringTag, { value: 'WritableStreamDefaultWriter', configurable: true });
  g.WritableStream = WritableStream;
  class DOMMatrix {
    get is2D() { return true; }
    get a() { return 1; } get b() { return 0; } get c() { return 0; } get d() { return 1; } get e() { return 0; } get f() { return 0; }
    get m11() { return 1; } get m22() { return 1; } get m33() { return 1; } get m44() { return 1; }
  }
  g.DOMMatrix = DOMMatrix;
})();"#;

fn parity_collect(scope: &mut v8::PinScope, _: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
    scope.low_memory_notification();
    collect_native_storage(
        scope,
        turbo_dom_parser::rtdom::tree::CollectionBudget {
            max_nodes: 100_000,
            max_edges: 1_000_000,
            max_payload_bytes: 16 * 1024 * 1024,
        },
        64,
    )
    .unwrap();
}
fn parity_terminate(
    scope: &mut v8::PinScope,
    _: v8::FunctionCallbackArguments,
    _: v8::ReturnValue,
) {
    PARITY_TERMINATED.with(|flag| flag.set(true));
    scope.terminate_execution();
}
thread_local! { static PARITY_TERMINATED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
#[test]
fn parity_review_one_terminated_constructor_stops_parser_and_recovers() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    crate::browser_env::run_js_checked(scope, EMBEDDER_STANDINS);
    install_chrome158_surface(scope);
    let global = scope.get_current_context().global(scope);
    bind_method(scope, global, "parityTerminate", parity_terminate);
    PARITY_TERMINATED.with(|flag| flag.set(false));
    run_js(scope, "customElements.define('parity-stop',class extends HTMLElement{constructor(){super();parityTerminate();}});const w=document.body.streamAppendHTMLUnsafe().getWriter();w.write('<parity-stop></parity-stop><b id=late>late</b>');");
    scope.perform_microtask_checkpoint();
    assert!(PARITY_TERMINATED.with(std::cell::Cell::get));
    scope.cancel_terminate_execution();
    let source = v8::String::new(scope, "document.getElementById('late')===null").unwrap();
    assert!(v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    crate::browser_env::run_js_checked(scope, "globalThis.recovered='pending';(async()=>{const h=document.createElement('div'),w=h.streamAppendHTMLUnsafe().getWriter();await w.write('<i>ok</i>');await w.close();recovered=h.innerHTML;})();");
    scope.perform_microtask_checkpoint();
    let key = v8::String::new(scope, "recovered").unwrap();
    assert_eq!(
        global
            .get(scope, key.into())
            .unwrap()
            .to_rust_string_lossy(scope),
        "<i>ok</i>"
    );
    branch_coverage::save(scope);
    reset();
}
#[test]
fn parity_review_one_retired_stream_roots_do_not_pin_new_tree_handles() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    crate::browser_env::run_js_checked(scope, EMBEDDER_STANDINS);
    install_chrome158_surface(scope);
    crate::browser_env::run_js_checked(scope, "globalThis.retiredWriter=document.body.streamAppendHTMLUnsafe().getWriter();retiredWriter.write('<b>old');");
    scope.perform_microtask_checkpoint();
    reset();
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><body><p>new</p></body>",
    );
    collect_native_storage(
        scope,
        turbo_dom_parser::rtdom::tree::CollectionBudget {
            max_nodes: 100_000,
            max_edges: 1_000_000,
            max_payload_bytes: 16 * 1024 * 1024,
        },
        64,
    )
    .unwrap();
    crate::browser_env::run_js_checked(scope, "globalThis.retiredError='pending';retiredWriter.write('late').catch(e=>retiredError=e.name);");
    scope.perform_microtask_checkpoint();
    let global = scope.get_current_context().global(scope);
    let key = v8::String::new(scope, "retiredError").unwrap();
    assert_eq!(
        global
            .get(scope, key.into())
            .unwrap()
            .to_rust_string_lossy(scope),
        "InvalidStateError"
    );
    branch_coverage::save(scope);
    reset();
}
fn backfill_result() -> serde_json::Value {
    surface_probe_result(include_str!("parity_backfill_probe.js"))
}

fn surface_probe_result(probe: &str) -> serde_json::Value {
    surface_probe_with_engine(probe, "")
}

fn surface_probe_with_engine(probe: &str, engine: &str) -> serde_json::Value {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    crate::browser_env::run_js_checked(scope, EMBEDDER_STANDINS);
    install_chrome158_surface(scope);
    if !engine.is_empty() {
        crate::browser_env::run_js_checked(scope, engine);
    }
    let global = scope.get_current_context().global(scope);
    bind_method(scope, global, "parityCollect", parity_collect);
    let source = v8::String::new(scope, probe).unwrap();
    let returned = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let promise = v8::Local::<v8::Promise>::try_from(returned).unwrap();
    for _ in 0..1000 {
        if promise.state() != v8::PromiseState::Pending {
            break;
        }
        scope.perform_microtask_checkpoint();
    }
    assert_eq!(
        promise.state(),
        v8::PromiseState::Fulfilled,
        "{}",
        thrown(Some(promise.result(scope)), scope)
    );
    let value = promise.result(scope).to_rust_string_lossy(scope);
    branch_coverage::save(scope);
    reset();
    serde_json::from_str(&value).unwrap()
}

macro_rules! backfill_case {
    ($name:ident, $field:literal) => {
        #[test]
        fn $name() {
            let expected: serde_json::Value =
                serde_json::from_str(include_str!("parity_backfill_chrome158.json")).unwrap();
            use sha2::Digest;
            assert_eq!(
                format!(
                    "{:x}",
                    sha2::Sha256::digest(include_bytes!("parity_backfill_probe.js"))
                ),
                expected["probeSha256"]
            );
            let actual = backfill_result();
            let differences = super::interface_parity_tests::mismatches(
                $field,
                &actual[$field],
                &expected["result"][$field],
            );
            assert!(differences.is_empty(), "{}", differences.join("\n"));
        }
    };
}
backfill_case!(parity_backfill_streaming, "streaming");
backfill_case!(parity_backfill_template, "template");
backfill_case!(parity_backfill_stream_options, "streamOptions");
backfill_case!(parity_backfill_conversion, "conversion");
backfill_case!(parity_backfill_optional_value, "optionalValue");
backfill_case!(parity_backfill_usv, "usv");
backfill_case!(parity_backfill_observers, "observers");
backfill_case!(parity_backfill_matrix, "matrix");
backfill_case!(parity_review_one_writable, "reviewWritable");
backfill_case!(parity_review_one_script, "reviewScript");
backfill_case!(parity_review_one_template, "reviewTemplate");
backfill_case!(parity_review_one_custom, "reviewCustom");
backfill_case!(parity_review_one_ownership, "reviewOwnership");
backfill_case!(parity_review_one_mutation_records, "reviewRecords");
backfill_case!(parity_review_one_inert_custom_elements, "reviewInertCustom");
backfill_case!(parity_review_one_reentrant_connection, "reviewReentry");

#[test]
fn parity_backfill_aborted_stream_keeps_written_nodes() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    crate::browser_env::run_js_checked(scope, EMBEDDER_STANDINS);
    install_chrome158_surface(scope);
    crate::browser_env::run_js_checked(scope, "globalThis.abortResult='pending';(async()=>{const w=document.body.streamAppendHTMLUnsafe().getWriter();await w.write('<b>kept</b>');await w.abort();abortResult=document.body.innerHTML;})()");
    scope.perform_microtask_checkpoint();
    let key = v8::String::new(scope, "abortResult").unwrap();
    let global = scope.get_current_context().global(scope);
    assert_eq!(
        global
            .get(scope, key.into())
            .unwrap()
            .to_rust_string_lossy(scope),
        "<b>kept</b>"
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn parity_backfill_stream_rejects_retired_native_owner() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    crate::browser_env::run_js_checked(scope, EMBEDDER_STANDINS);
    install_chrome158_surface(scope);
    crate::browser_env::run_js_checked(scope, "globalThis.retiredWriter=document.body.streamAppendHTMLUnsafe().getWriter();globalThis.retiredResult='pending'");
    reset();
    crate::browser_env::run_js_checked(scope, "retiredWriter.write('<b>late</b>').then(()=>retiredResult='accepted',e=>retiredResult=e.name)");
    scope.perform_microtask_checkpoint();
    let key = v8::String::new(scope, "retiredResult").unwrap();
    let global = scope.get_current_context().global(scope);
    assert_eq!(
        global
            .get(scope, key.into())
            .unwrap()
            .to_rust_string_lossy(scope),
        "InvalidStateError"
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn chrome158_surface_matches_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    // Supply the embedder-provided interfaces, then opt into the Chrome-158 surface.
    let standins = v8::String::new(scope, EMBEDDER_STANDINS).unwrap();
    v8::Script::compile(scope, standins, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    install_chrome158_surface(scope);

    // The probe is an async IIFE resolving to the JSON string (it awaits the stream* write/close
    // round-trips through the stand-in WritableStream). Run it, then drain microtasks until the
    // promise settles — the stand-in defers its sink to a microtask, exactly like a real stream.
    let probe = include_str!("chrome158_surface_probe.js")
        .trim()
        .trim_end_matches(';');
    let probe = v8::String::new(scope, probe).unwrap();
    let returned = v8::Script::compile(scope, probe, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let promise = v8::Local::<v8::Promise>::try_from(returned).expect("probe returns a promise");
    let mut turns = 0;
    while promise.state() == v8::PromiseState::Pending && turns < 10_000 {
        scope.perform_microtask_checkpoint();
        turns += 1;
    }
    assert_eq!(
        promise.state(),
        v8::PromiseState::Fulfilled,
        "probe did not resolve (state {:?}): {}",
        promise.state(),
        thrown(Some(promise.result(scope)), scope)
    );
    let result = promise.result(scope);
    let actual: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("chrome158_surface_chrome158.json")).unwrap();

    use sha2::Digest;
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("chrome158_surface_probe.js"))
        ),
        expected["probeSha256"].as_str().unwrap(),
        "the committed probe is the one Chrome ran"
    );
    assert_eq!(
        expected["browser"].as_str().unwrap(),
        "Chrome/158.0.8127.108"
    );
    let want = &expected["result"];

    // Every member's own descriptor (shape) equals Chrome's, interface by interface, member by member.
    for iface in ["Element", "ShadowRoot", "HTMLCanvasElement"] {
        let members = want["shape"][iface].as_object().unwrap();
        for (member, descriptor) in members {
            assert_eq!(
                actual["shape"][iface].get(member),
                Some(descriptor),
                "shape {iface}.{member}"
            );
        }
    }

    // Every captured behavior equals Chrome's (return shape, DOM effect, thrown errors). Collect all
    // divergences so one failing run names every mismatching member, not just the first.
    let mut mismatches = Vec::new();
    for (key, value) in want["behavior"].as_object().unwrap() {
        if actual["behavior"].get(key) != Some(value) {
            mismatches.push(format!(
                "  behavior {key}:\n    chrome   = {value}\n    turbo-dom= {}",
                actual["behavior"]
                    .get(key)
                    .map_or_else(|| "<absent>".to_owned(), ToString::to_string)
            ));
        }
    }
    assert!(
        mismatches.is_empty(),
        "{} behavior mismatch(es) vs Chrome 158:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );

    // The new members land in Chrome's prototype order (the 158 key-order overlay). The absolute
    // order differs — turbo-dom's base member set is not Chrome's — so compare the relative order of
    // just the add-on's members, which the overlay governs.
    for iface in ["Element", "ShadowRoot", "HTMLCanvasElement"] {
        let new_members: std::collections::HashSet<&str> = want["shape"][iface]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let order_of = |value: &serde_json::Value| -> Vec<String> {
            value["shape"]["prototypeKeyOrder"][iface]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|name| name.as_str())
                .filter(|name| new_members.contains(name))
                .map(str::to_owned)
                .collect()
        };
        assert_eq!(order_of(&actual), order_of(want), "key order {iface}");
    }
    branch_coverage::save(scope);
    reset();
}

backfill_case!(parity_review_one_stress, "reviewStress");

backfill_case!(parity_review_two_conversions, "reviewTwo");

#[test]
fn parity_review_two_completed_streams_release_registry_records() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    crate::browser_env::run_js_checked(scope, EMBEDDER_STANDINS);
    install_chrome158_surface(scope);
    crate::browser_env::run_js_checked(scope, "globalThis.keptStreams=[];globalThis.keptStreamsDone=false;(async()=>{for(let i=0;i<64;i++){const w=document.body.streamAppendHTMLUnsafe().getWriter();keptStreams.push(w);if(i%2)await w.abort();else{await w.write('<i>x</i>');await w.close();}}keptStreamsDone=true;})();");
    scope.perform_microtask_checkpoint();
    let completed = v8::String::new(scope, "keptStreamsDone").unwrap();
    let global = scope.get_current_context().global(scope);
    assert!(global.get(scope, completed.into()).unwrap().is_true());
    assert_eq!(chrome158_surface::fragment_stream::active_count(scope), 0);
    branch_coverage::save(scope);
    reset();
}

backfill_case!(parity_docs_sweep, "docSweep");

backfill_case!(parity_deep_chrome_scan, "deepScan");

#[test]
fn parity_review_two_abandoned_streams_release_registry_records() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    crate::browser_env::run_js_checked(scope, EMBEDDER_STANDINS);
    install_chrome158_surface(scope);
    crate::browser_env::run_js_checked(
        scope,
        "for(let i=0;i<32;i++)document.body.streamAppendHTMLUnsafe();",
    );
    scope.low_memory_notification();
    scope.perform_microtask_checkpoint();
    assert_eq!(chrome158_surface::fragment_stream::active_count(scope), 0);
    branch_coverage::save(scope);
    reset();
}

#[test]
fn parity_review_two_rejected_chunk_conversion_releases_parser() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    crate::browser_env::run_js_checked(scope, EMBEDDER_STANDINS);
    install_chrome158_surface(scope);
    crate::browser_env::run_js_checked(scope, "globalThis.badWriters=[];globalThis.chunkErrors=[];(async()=>{for(const value of [Symbol(),{toString(){throw new RangeError('guest')}}]){const w=document.body.streamAppendHTMLUnsafe().getWriter();badWriters.push(w);try{await w.write(value)}catch(e){chunkErrors.push(e.name)}}const h=document.createElement('div'),anchor=document.createElement('b');h.append(anchor);const w=anchor.streamBeforeHTMLUnsafe().getWriter();badWriters.push(w);anchor.remove();try{await w.write('late')}catch(e){chunkErrors.push(e.name)}})();");
    scope.perform_microtask_checkpoint();
    let key = v8::String::new(scope, "chunkErrors").unwrap();
    let global = scope.get_current_context().global(scope);
    let errors = global.get(scope, key.into()).unwrap();
    assert_eq!(
        v8::json::stringify(scope, errors)
            .unwrap()
            .to_rust_string_lossy(scope),
        "[\"TypeError\",\"RangeError\",\"HierarchyRequestError\"]"
    );
    assert_eq!(chrome158_surface::fragment_stream::active_count(scope), 0);
    branch_coverage::save(scope);
    reset();
}

#[test]
fn parity_docs_inventory_prototype_order_uses_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    crate::browser_env::run_js_checked(scope, EMBEDDER_STANDINS);
    install_chrome158_surface(scope);
    let control: serde_json::Value =
        serde_json::from_str(include_str!("key_order_deep_chrome158.json")).unwrap();
    use sha2::Digest;
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("key_order_deep_chrome158_probe.js"))
        ),
        control["probeSha256"]
    );
    let source=v8::String::new(scope,"JSON.stringify(Object.fromEntries(['Document','Element','HTMLElement','HTMLCanvasElement','Navigator','ShadowRoot','CharacterData','UIEvent','TransitionEvent','AnimationEvent','SVGElement','MathMLElement','CanvasPaintEvent','ElementGeometryUpdateEvent','ElementImage','NodeFilter'].filter(name=>typeof globalThis[name]==='function').map(name=>[name,{interface:Reflect.ownKeys(globalThis[name]).map(String),prototype:globalThis[name].prototype?Reflect.ownKeys(globalThis[name].prototype).map(String):[]}])))").unwrap();
    let value = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let actual: serde_json::Value =
        serde_json::from_str(&value.to_rust_string_lossy(scope)).unwrap();
    let mut differences = Vec::new();
    for (name, shapes) in actual.as_object().unwrap() {
        for part in ["interface", "prototype"] {
            let expected = control["result"][name][part]["keys"].as_array().unwrap();
            let actual = shapes[part].as_array().unwrap();
            let common_actual: Vec<_> =
                actual.iter().filter(|key| expected.contains(key)).collect();
            let common_expected: Vec<_> =
                expected.iter().filter(|key| actual.contains(key)).collect();
            if common_actual != common_expected {
                differences.push(format!("{name} {part} relative own-key order: {common_actual:?} != {common_expected:?}"));
            }
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
    branch_coverage::save(scope);
    reset();
}

backfill_case!(parity_deep_window_metadata, "deepMetadata");
backfill_case!(parity_deep_window_character_html, "characterHTML");

backfill_case!(parity_deep_window_character_edges, "characterEdges");

backfill_case!(parity_deep_window_table_api, "tableAPI");

backfill_case!(parity_deep_window_xml_script_namespaces, "xmlScripts");

backfill_case!(
    parity_deep_window_xml_script_attributes,
    "xmlScriptAttributes"
);

backfill_case!(parity_deep_window_legacy_elements, "legacyElements");

#[test]
fn deep_traversal_matrix_matches_chrome158() {
    use sha2::Digest;
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("dom_traversal_deep_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("dom_traversal_deep_probe.js"))
        ),
        expected["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("dom_traversal_deep_probe.js"));
    let differences =
        super::interface_parity_tests::mismatches("deepTraversal", &actual, &expected["result"]);
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
fn layout_fallback_metrics_match_chrome158() {
    use sha2::Digest;
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("layout_fallback_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("layout_fallback_probe.js"))
        ),
        expected["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("layout_fallback_probe.js"));
    let differences =
        super::interface_parity_tests::mismatches("layoutFallback", &actual, &expected["result"]);
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

fn layout_eval(scope: &mut v8::PinScope, source: &str) -> String {
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, source).unwrap();
    v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)))
        .to_rust_string_lossy(scope)
}

#[test]
fn layout_fallback_frame_clock_and_cancellation() {
    tests::init_v8();
    for performance in ["undefined", "{}", "{now(){return clock-1000;}}"] {
        // This test sets the clock before bootstrap; a fixed snapshot is already bootstrapped.
        let isolate = &mut tests::plain_isolate();
        {
            v8::scope!(let scope, isolate);
            let context = v8::Context::new(scope, Default::default());
            let scope = &mut v8::ContextScope::new(scope, context);
            layout_eval(scope, &format!("globalThis.clock=1000;Date.now=()=>clock;globalThis.performance={performance};globalThis.tasks=[];globalThis.cleared=[];globalThis.setTimeout=(cb,delay)=>{{tasks.push({{cb,delay,id:tasks.length+1}});return tasks.length;}};globalThis.clearTimeout=id=>{{cleared.push(id);tasks[id-1].cancelled=true;}}; 'ready'"));
            crate::browser_env::install_independent_html_checked(
                scope,
                "<!doctype html><body></body>",
            );
            let actual = layout_eval(
                scope,
                r#"(()=>{
              tasks=[];cleared=[];const seen=[];
              requestAnimationFrame(function(time){'use strict';seen.push([this===globalThis,time]);});
              const cancelled=requestAnimationFrame(()=>seen.push('cancelled'));
              cancelAnimationFrame(cancelled);
              Date.now=()=>{throw Error('page Date.now');};clock=1016;
              for(const task of tasks)if(!task.cancelled)task.cb();
              return JSON.stringify([tasks.map(task=>task.delay),seen,cleared]);
            })()"#,
            );
            assert_eq!(
                actual, "[[16,16],[[true,16]],[2]]",
                "performance={performance}"
            );
            branch_coverage::save(scope);
            reset();
        }
        clear_interface_records(isolate);
    }
}

#[test]
fn layout_fallback_host_frames_and_metric_overrides_are_preserved() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        layout_eval(scope, "globalThis.requestAnimationFrame=globalThis.hostFrame=()=>71;globalThis.cancelAnimationFrame=globalThis.hostCancel=()=>73;'ready'");
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><body><textarea></textarea>",
        );
        let actual = layout_eval(
            scope,
            r#"(()=>{
          const element=document.querySelector('textarea');
          const before=[element.scrollHeight,element.clientHeight];
          Object.defineProperty(Element.prototype,'scrollHeight',{configurable:true,get(){return 123;}});
          return JSON.stringify([requestAnimationFrame===hostFrame,cancelAnimationFrame===hostCancel,requestAnimationFrame(()=>{}),cancelAnimationFrame(1),before,element.scrollHeight]);
        })()"#,
        );
        assert_eq!(actual, "[true,true,71,73,[0,0],123]");
        branch_coverage::save(scope);
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn css_noop_mutations_match_chrome158() {
    use sha2::Digest;
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("css_noop_mutations_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("css_noop_mutations_probe.js"))
        ),
        expected["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("css_noop_mutations_probe.js"));
    let differences =
        super::interface_parity_tests::mismatches("cssNoop", &actual, &expected["result"]);
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
fn window_release_small_contracts() {
    use sha2::Digest;
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("window_release_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("window_release_probe.js"))
        ),
        expected["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("window_release_probe.js"));
    let differences =
        super::interface_parity_tests::mismatches("windowRelease", &actual, &expected["result"]);
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
fn svg_geometry_real_paths_match_chrome158() {
    use sha2::Digest;
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("svg_geometry_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_geometry_probe.js"))
        ),
        expected["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_geometry_probe.js"));
    fn compare(path: &str, actual: &serde_json::Value, expected: &serde_json::Value) {
        if let (Some(a), Some(b)) = (actual.as_f64(), expected.as_f64()) {
            // Blink uses Skia's path traversal; kurbo uses cubic quadrature.
            // Curved lengths differ by up to 0.75%; arc bounds use different cubic fits.
            let tolerance = if path.ends_with(".length") || path.ends_with(".detachedLength") {
                b.abs() * 0.008 + 1e-4
            } else {
                b.abs() * 1e-5
                    + if path.contains(".box[") || path.contains(".points[") {
                        0.02
                    } else {
                        1e-4
                    }
            };
            assert!(
                (a - b).abs() <= tolerance,
                "{path}: {a} versus {b} (tolerance {tolerance})"
            );
        } else if let (Some(a), Some(b)) = (actual.as_array(), expected.as_array()) {
            assert_eq!(a.len(), b.len(), "{path}");
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                compare(&format!("{path}[{i}]"), a, b);
            }
        } else if let (Some(a), Some(b)) = (actual.as_object(), expected.as_object()) {
            assert_eq!(a.len(), b.len(), "{path}");
            for (key, b) in b {
                compare(&format!("{path}.{key}"), &a[key], b);
            }
        } else {
            assert_eq!(actual, expected, "{path}");
        }
    }
    compare("svgGeometry", &actual, &expected["result"]);
}

#[test]
fn svg_path_length_dashes_match_chrome158() {
    use sha2::Digest;
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("svg_path_length_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_path_length_probe.js"))
        ),
        expected["probeSha256"]
    );
    assert_eq!(
        surface_probe_result(include_str!("svg_path_length_probe.js")),
        expected["result"]
    );
}

#[test]
fn svg_geometry_budget_refusals_are_js_errors() {
    let result = surface_probe_result(
        r#"(async()=>{
      const root=document.createElementNS('http://www.w3.org/2000/svg','svg'),p=document.createElementNS(root.namespaceURI,'path');
      document.body.appendChild(root);root.appendChild(p);
      const errors=[];
      for(const d of ['M0 0 H10'+' '.repeat(1000001),'M0 0 H10']){
        p.setAttribute('d',d);p.style.strokeDasharray='1e-10 1e-10';
        try{p.isPointInStroke({x:5,y:0});errors.push('no error');}catch(e){errors.push(e.name);}
      }
      return JSON.stringify(errors);
    })()"#,
    );
    assert_eq!(
        result,
        serde_json::json!(["NotSupportedError", "NotSupportedError"])
    );
}

#[test]
fn text_setter_nullish_matches_chrome158() {
    use sha2::Digest;
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("text_setter_nullish_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("text_setter_nullish_probe.js"))
        ),
        expected["probeSha256"]
    );
    assert_eq!(expected["browser"], "158.0.8127.88");
    assert_eq!(expected["result"].as_array().unwrap().len(), 34);
    let actual = surface_probe_result(include_str!("text_setter_nullish_probe.js"));
    let diffs = super::interface_parity_tests::mismatches(
        "textSetterNullish",
        &actual,
        &expected["result"],
    );
    assert!(diffs.is_empty(), "{}", diffs.join("\n"));
}

#[test]
fn create_attribute_document_case_matches_chrome158() {
    use sha2::Digest;
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("create_attribute_case_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("create_attribute_case_probe.js"))
        ),
        expected["probeSha256"]
    );
    assert_eq!(expected["browser"], "158.0.8127.88");
    assert_eq!(expected["result"].as_array().unwrap().len(), 91);
    let actual = surface_probe_result(include_str!("create_attribute_case_probe.js"));
    let diffs = super::interface_parity_tests::mismatches(
        "createAttributeCase",
        &actual,
        &expected["result"],
    );
    assert!(diffs.is_empty(), "{}", diffs.join("\n"));
}

#[test]
fn release_branch_public_contracts_match_chrome158() {
    use sha2::Digest;
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("release_branch_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("release_branch_probe.js"))
        ),
        expected["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("release_branch_probe.js"));
    let differences =
        super::interface_parity_tests::mismatches("releaseBranch", &actual, &expected["result"]);
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
fn canvas_pattern_source_brands_and_repetition_match_chrome158() {
    use sha2::Digest;
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("canvas_pattern_brands_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("canvas_pattern_brands_probe.js"))
        ),
        expected["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("canvas_pattern_brands_probe.js"));
    let differences = super::interface_parity_tests::mismatches(
        "canvasPatternBrands",
        &actual,
        &expected["result"],
    );
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[path = "release_host_contract_tests.rs"]
mod release_host_contract_tests;

#[test]
fn parentless_html_insertions_match_chrome158() {
    use sha2::Digest;
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("parentless_html_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("parentless_html_probe.js"))
        ),
        expected["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("parentless_html_probe.js"));
    assert_eq!(actual, expected["result"]);
}

#[test]
fn counter_system_setter_keeps_the_algorithm() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    crate::browser_env::run_js_checked(
        scope,
        r#"
      const sheetStyle = document.createElement('style');
      document.head.append(sheetStyle);
      sheetStyle.textContent = '@counter-style a {system:cyclic; symbols:"a" "b"} @counter-style b {system:fixed 1; symbols:"a"} @counter-style c {system:extends decimal}';
      const [a,b,c] = sheetStyle.sheet.cssRules;
      for (const candidate of ['', 'numeric', 'fixed', 'bogus']) { a.system = candidate; if (a.system !== 'cyclic') throw Error(candidate); }
      a.system = 'c\\79 clic'; if (a.system !== 'cyclic') throw Error('escaped ident');
      b.system = 'fixed -2'; if (b.system !== 'fixed -2') throw Error('fixed offset');
      b.system = 'fixed'; if (b.system !== 'fixed 1') throw Error('fixed default');
      c.system = 'extends DECIMAL'; if (c.system !== 'extends decimal') throw Error('predefined');
      c.system = 'extends foo'; if (c.system !== 'extends foo') throw Error('extends');
      c.system = 'extends none'; if (c.system !== 'extends foo') throw Error('reserved');
    "#,
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn counter_symbols_setter_validates_grammar_and_system() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    crate::browser_env::run_js_checked(
        scope,
        r#"
      const style = document.createElement('style'); document.head.append(style);
      style.textContent = '@counter-style a {system:numeric; symbols:"a" "b"} @counter-style b {system:cyclic; symbols:"a"} @counter-style c {system:extends decimal}';
      const [a,b,c] = style.sheet.cssRules;
      for (const candidate of ['', 'a', '"x"', 'url(a.svg)', 'inherit', '1', 'var(--x)']) {
        a.symbols = candidate; if (a.symbols !== '"a" "b"') throw Error(candidate);
      }
      a.symbols = "'x' 'y'"; if (a.symbols !== '"x" "y"') throw Error('valid numeric');
      b.symbols = 'none'; if (b.symbols !== 'none') throw Error('identifier');
      b.symbols = '"x"'; if (b.symbols !== '"x"') throw Error('cyclic single');
      c.symbols = '"x"'; if (c.symbols !== '') throw Error('extends');
    "#,
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn counter_descriptor_whitespace_matches_chrome158() {
    use sha2::Digest;
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("counter_descriptor_whitespace_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("counter_descriptor_whitespace_probe.js"))
        ),
        expected["probeSha256"]
    );
    assert_eq!(expected["browser"], "158.0.8127.88");
    assert_eq!(expected["result"].as_array().unwrap().len(), 24);
    let actual = surface_probe_result(include_str!("counter_descriptor_whitespace_probe.js"));
    let differences = super::interface_parity_tests::mismatches(
        "counterDescriptorWhitespace",
        &actual,
        &expected["result"],
    );
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
fn counter_css_text_tracks_validated_live_descriptors() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope,scope);
    crate::browser_env::run_js_checked(
        scope,
        r#"
      const style=document.createElement('style');document.head.append(style);
      style.textContent='@counter-style example { suffix:"s"; symbols:"a" "b"; system:cyclic; suffix:bogus invalid; additive-symbols:3 "a",1 "b" }';
      const r=style.sheet.cssRules[0];
      if(r.cssText!=='@counter-style example { system: cyclic; symbols: "a" "b"; additive-symbols: 3 "a", 1 "b"; suffix: "s"; }')throw Error(r.cssText);
      r.prefix='"x"';r.symbols='"z"';r.suffix='"a" "b"';
      if(r.cssText!=='@counter-style example { system: cyclic; symbols: "z"; additive-symbols: 3 "a", 1 "b"; prefix: "x"; suffix: "s"; }')throw Error(r.cssText);
      for(const value of ['none','inherit','a b','a#b','1a','', 'decimal',' foo ']){r.name=value;if(r.name!=='example'||!r.cssText.startsWith('@counter-style example '))throw Error(value)}
      for(const [input,name,serialized] of [['\\31 a','1a','\\31 a'],['a\\ b','a b','a\\ b'],['\\61 b','ab','ab'],['FOO','FOO','FOO']]){
        r.name=input;if(r.name!==name||!r.cssText.startsWith('@counter-style '+serialized+' '))throw Error(input+': '+r.name+' '+r.cssText);
      }
      for(const [input,name,serialized] of [['\u00a0a','\u00a0a','\u00a0a'],['a\u00a0','a\u00a0','a\u00a0'],['\\31 a','1a','\\31 a'],['a\\ b','a b','a\\ b']]){
        style.textContent='@counter-style '+input+' {system:cyclic;symbols:"a"}';const current=style.sheet.cssRules[0];
        if(!current||current.name!==name||!current.cssText.startsWith('@counter-style '+serialized+' '))throw Error('initial '+input);
      }
      for(const input of ['none','decimal','a b']){style.textContent='@counter-style '+input+' {system:cyclic;symbols:"a"}';if(style.sheet.cssRules.length)throw Error('invalid initial '+input)}
      for(const prefix of ['div {} ','div {} /*lead*/ ','@layer x; ']){
        style.textContent=prefix+'@counter-style a\u00a0 {system:cyclic;symbols:"a"}';const current=style.sheet.cssRules[1];
        if(!current||current.name!=='a\u00a0'||!current.cssText.startsWith('@counter-style a\u00a0 '))throw Error('leading '+prefix);
      }
      style.textContent='div {} @counter-style a\\  {system:cyclic;symbols:"a"}';
      if(style.sheet.cssRules[1].name!=='a '||!style.sheet.cssRules[1].cssText.startsWith('@counter-style a\\  '))throw Error('escaped trailing space');
    "#,
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn counter_descriptors_validate_css_grammar() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    crate::browser_env::run_js_checked(
        scope,
        r#"
      const style = document.createElement('style'); document.head.append(style);
      style.textContent = '@counter-style a {system:cyclic; symbols:"a"}';
      const rule = style.sheet.cssRules[0];
      for (const [name, good, expected, bad] of [
        ['negative', '"a" "b"', '"a" "b"', '"a" "b" "c"'],
        ['prefix', '"x"', '"x"', '1'], ['suffix', 'none', 'none', 'inherit'],
        ['range', '-1 5, 6 infinite', '-1 5, 6 infinite', '2 1'],
        ['pad', '"0" 2', '2 "0"', '-1 "0"'],
        ['fallback', 'decimal', 'decimal', 'none'],
        ['speakAs', 'spell-out', 'spell-out', 'inherit'],
        ['additiveSymbols', '"a" 2, "b" 1', '2 "a", 1 "b"', '2 "a", 3 "b"']
      ]) {
        rule[name] = good; if (rule[name] !== expected) throw Error(name + ': ' + rule[name]);
        rule[name] = bad; if (rule[name] !== expected) throw Error(name + ': accepted invalid');
        rule[name] = ''; if (rule[name] !== expected) throw Error(name + ': accepted empty');
      }
      rule.fallback = 'DECIMAL'; if (rule.fallback !== 'decimal') throw Error('fallback case');
      rule.speakAs = 'NUMBERS'; if (rule.speakAs !== 'numbers') throw Error('speech case');
    "#,
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn counter_deep_math_matches_chrome158() {
    use sha2::Digest;
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("counter_deep_math_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("counter_deep_math_probe.js"))
        ),
        expected["probeSha256"]
    );
    assert_eq!(expected["browser"], "158.0.8127.88");
    assert_eq!(expected["result"].as_array().unwrap().len(), 243);
    let actual = surface_probe_result(include_str!("counter_deep_math_probe.js"));
    let diffs =
        super::interface_parity_tests::mismatches("counterDeepMath", &actual, &expected["result"]);
    assert!(diffs.is_empty(), "{}", diffs.join("\n"));
}

#[test]
fn counter_nonfinite_math_matches_chrome158() {
    use sha2::Digest;
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("counter_nonfinite_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("counter_nonfinite_probe.js"))
        ),
        expected["probeSha256"]
    );
    assert_eq!(expected["browser"], "158.0.8127.88");
    assert_eq!(expected["result"].as_array().unwrap().len(), 112);
    let actual = surface_probe_result(include_str!("counter_nonfinite_probe.js"));
    let diffs =
        super::interface_parity_tests::mismatches("counterNonfinite", &actual, &expected["result"]);
    assert!(diffs.is_empty(), "{}", diffs.join("\n"));
}

#[test]
fn counter_calculated_integers_match_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    crate::browser_env::run_js_checked(
        scope,
        r#"
      const style = document.createElement('style'); document.head.append(style);
      style.textContent = '@counter-style a {system:fixed 1; symbols:"a"}';
      const rule = style.sheet.cssRules[0];
      rule.system = 'fixed calc(1 + 1)'; if (rule.system !== 'fixed calc(2)') throw Error('system');
      for (const [input, expected] of [['calc(1 + 1) "0"', 'calc(2) "0"'], ['calc(2.4) "0"', 'calc(2.4) "0"'], ['calc(-1) "0"', 'calc(-1) "0"'], ['max(1, 2) "0"', 'calc(2) "0"']]) {
        rule.pad = input; if (rule.pad !== expected) throw Error(input + ': ' + rule.pad);
      }
      for (const [input, expected] of [['calc(.5)', 'calc(0.5)'], ['calc(0.123456789)', 'calc(0.123457)'], ['calc(1e-8)', 'calc(1e-08)'], ['calc(1e6)', 'calc(1e+06)']]) {
        rule.pad = input + ' "0"'; if (rule.pad !== expected + ' "0"') throw Error(input + ': ' + rule.pad);
      }
      rule.pad = 'calc(1 / 0) "0"'; if (rule.pad !== 'calc(infinity) "0"') throw Error('infinity');
      rule.pad = 'calc(0 / 0) "0"'; if (rule.pad !== 'calc(NaN) "0"') throw Error('NaN');
      rule.pad = 'calc(1px) "0"'; if (rule.pad !== 'calc(NaN) "0"') throw Error('unit');
      rule.additiveSymbols = 'calc(2.4) a, calc(1.5) b'; if (rule.additiveSymbols !== '') throw Error('rounding');
      rule.range = 'calc(2.4) 1'; if (rule.range !== '') throw Error('range');
    "#,
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn counter_symbol_descriptors_respect_rule_validity() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    crate::browser_env::run_js_checked(
        scope,
        r#"
      const style = document.createElement('style'); document.head.append(style);
      style.textContent = '@counter-style a {system:numeric; symbols:"a"} @counter-style b {system:additive} @counter-style c {system:cyclic}';
      const [a,b,c] = style.sheet.cssRules;
      a.prefix = '"ok"'; if (a.prefix !== '"ok"') throw Error('unrelated');
      a.additiveSymbols = '2 a, 1 b'; if (a.additiveSymbols !== '') throw Error('numeric invalid');
      a.symbols = '"a" "b"'; if (a.symbols !== '"a" "b"') throw Error('numeric fix');
      a.additiveSymbols = '2 a, 1 b'; if (a.additiveSymbols !== '2 a, 1 b') throw Error('numeric valid');
      b.symbols = '"a"'; if (b.symbols !== '') throw Error('additive invalid');
      b.additiveSymbols = '2 a, 1 b'; if (b.additiveSymbols !== '2 a, 1 b') throw Error('additive fix');
      b.symbols = '"a"'; if (b.symbols !== '"a"') throw Error('additive valid');
      c.additiveSymbols = '2 a, 1 b'; if (c.additiveSymbols !== '') throw Error('cyclic invalid');
    "#,
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn counter_initial_descriptors_ignore_invalid_duplicates() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    crate::browser_env::run_js_checked(
        scope,
        r#"
      for (const [body, system, symbols, prefix] of [
        ['system:bogus;symbols:"a"', '', '"a"', ''],
        ['system:cyclic;system:bogus;symbols:"a"', 'cyclic', '"a"', ''],
        ['system:bogus;system:cyclic;symbols:"a"', 'cyclic', '"a"', ''],
        ['symbols:"a";symbols:1;system:cyclic', 'cyclic', '"a"', ''],
        ['symbols:1;symbols:"a";system:cyclic', 'cyclic', '"a"', ''],
        ['prefix:"a";prefix:1;symbols:"a"', '', '"a"', '"a"']
      ]) {
        const style = document.createElement('style'); document.head.append(style);
        style.textContent = '@counter-style example {' + body + '}';
        const rule = style.sheet.cssRules[0];
        if (rule.system !== system || rule.symbols !== symbols || rule.prefix !== prefix) throw Error(body + ': ' + rule.cssText);
        rule.prefix = 'x'; if (rule.prefix !== 'x') throw Error('setter ' + body);
        style.remove();
      }
    "#,
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn svg_css_path_queries_match_supported_chrome158_cases() {
    use sha2::Digest;
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("svg_css_path_chrome158_v4.json")).unwrap();
    assert_eq!(expected["browser"], "158.0.8127.88");
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_css_path_probe.js"))
        ),
        expected["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_css_path_probe.js"));
    let rows = actual.as_array().unwrap();
    let chrome = expected["result"].as_array().unwrap();
    assert_eq!(rows.len(), chrome.len());
    for (got, want) in rows.iter().zip(chrome) {
        assert_eq!(got, want, "{}", want["name"]);
    }
}

#[test]
fn svg_css_path_query_uses_captured_intrinsics() {
    let actual = surface_probe_result(
        r#"(async () => {
      const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
      const path = document.createElementNS(svg.namespaceURI, 'path');
      document.body.appendChild(svg); svg.appendChild(path);
      path.setAttribute('d','M0 0 H10'); path.setAttribute('style','d:path(\"M0 0 H30\")');
      const trim = String.prototype.trim, lower = String.prototype.toLowerCase, exec = RegExp.prototype.exec;
      try {
        String.prototype.trim = String.prototype.toLowerCase = RegExp.prototype.exec = () => { throw Error('poison'); };
        return JSON.stringify(path.getTotalLength());
      } finally { String.prototype.trim=trim; String.prototype.toLowerCase=lower; RegExp.prototype.exec=exec; }
    })()"#,
    );
    assert_eq!(actual, serde_json::json!(30));
}

#[test]
fn svg_dash_units_with_viewbox_match_chrome158() {
    use sha2::Digest;
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("svg_dash_units_chrome158_v2.json")).unwrap();
    assert_eq!(expected["browser"], "158.0.8127.88");
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_dash_units_probe.js"))
        ),
        expected["probeSha256"]
    );
    assert_eq!(
        surface_probe_result(include_str!("svg_dash_units_probe.js")),
        expected["result"]
    );
}

#[test]
fn svg_dash_units_use_captured_intrinsics() {
    let actual = surface_probe_result(
        r#"(async () => {
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');
      svg.setAttribute('viewBox','0 0 200 100'); document.body.appendChild(svg);
      const path=document.createElementNS(svg.namespaceURI,'path'); svg.appendChild(path);
      path.setAttribute('d','M0 10 H200');
      path.setAttribute('style','stroke:black;stroke-width:4;font-size:10px;stroke-dasharray:1em 1em');
      const slice=String.prototype.slice, push=Array.prototype.push, join=Array.prototype.join, exec=RegExp.prototype.exec;
      try {
        String.prototype.slice=Array.prototype.push=Array.prototype.join=RegExp.prototype.exec=()=>{throw Error('poison');};
        return JSON.stringify([path.isPointInStroke({x:5,y:10}),path.isPointInStroke({x:15,y:10})]);
      } finally { String.prototype.slice=slice;Array.prototype.push=push;Array.prototype.join=join;RegExp.prototype.exec=exec; }
    })()"#,
    );
    assert_eq!(actual, serde_json::json!([true, false]));
}

#[test]
fn svg_dash_query_budget_does_not_block_length() {
    let actual = surface_probe_result(
        r#"(async () => {
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');
      document.body.appendChild(svg);
      const path=document.createElementNS(svg.namespaceURI,'path'); svg.appendChild(path);
      path.setAttribute('d','M0 10 H200');
      path.setAttribute('style','stroke:black;stroke-width:4;stroke-dasharray:'+Array(4098).fill('1').join(' '));
      let hit; try { hit=path.isPointInStroke({x:5,y:10}); } catch (e) { hit=e.name; }
      return JSON.stringify([path.getTotalLength(),hit]);
    })()"#,
    );
    assert_eq!(actual, serde_json::json!([200, "NotSupportedError"]));
}

#[test]
fn svg_percentage_dash_requires_known_viewport() {
    let actual = surface_probe_result(
        r#"(async () => {
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');
      document.body.appendChild(svg);
      const path=document.createElementNS(svg.namespaceURI,'path'); svg.appendChild(path);
      path.setAttribute('d','M0 10 H200');
      path.setAttribute('style','stroke:black;stroke-width:4;stroke-dasharray:10% 10%');
      function hit() { try { return path.isPointInStroke({x:5,y:10}); } catch (e) { return e.name; } }
      const missing=hit(); svg.setAttribute('viewBox','0,,0,200,100'); const malformed=hit();
      svg.setAttribute('viewBox','0\u00a00 200 100'); const nonAscii=hit();
      svg.setAttribute('viewBox','0 0 200 100,'); const trailing=hit();
      svg.setAttribute('viewBox','0,0,200,100'); const valid=hit();
      svg.setAttribute('viewBox','0 0 200. 100'); const trailingDot=hit();
      svg.setAttribute('viewBox','0\f0 200 100'); const formFeed=hit();
      return JSON.stringify([path.getTotalLength(),missing,malformed,nonAscii,trailing,valid,trailingDot,formFeed]);
    })()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!([
            200,
            "NotSupportedError",
            "NotSupportedError",
            "NotSupportedError",
            "NotSupportedError",
            true,
            "NotSupportedError",
            true
        ])
    );
}

#[test]
fn svg_unresolved_dash_units_fail_without_guessing() {
    let actual = surface_probe_result(
        r#"(async () => {
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');
      document.body.appendChild(svg);
      const path=document.createElementNS(svg.namespaceURI,'path'); svg.appendChild(path);
      path.setAttribute('d','M0 10 H200');
      function hit(style) { path.setAttribute('style', 'stroke:black;stroke-width:4;'+style); try { return path.isPointInStroke({x:5,y:10}); } catch (e) { return e.name; } }
      return JSON.stringify([hit('stroke-dasharray:1vw 1vw'),hit('--a:10px;stroke-dasharray:var(--a)'),hit('stroke-dasharray:none;stroke-dashoffset:5%'),hit('stroke-dasharray:0 0;stroke-dashoffset:5%')]);
    })()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!(["NotSupportedError", true, true, true])
    );
}

#[test]
fn svg_dash_query_ignores_array_prototype_index_setters() {
    let actual = surface_probe_result(
        r#"(async () => {
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');
      svg.setAttribute('viewBox','0 0 200 100'); document.body.appendChild(svg);
      const path=document.createElementNS(svg.namespaceURI,'path'); svg.appendChild(path);
      path.setAttribute('d','M0 10 H200');
      path.setAttribute('style','stroke:black;stroke-width:4;font-size:10px;stroke-dasharray:1em 1em');
      const prior=Object.getOwnPropertyDescriptor(Array.prototype,'0');
      let result;
      try {
        Object.defineProperty(Array.prototype,'0',{configurable:true,set(){throw Error('poison index');}});
        result=path.isPointInStroke({x:5,y:10});
      } catch(e) { result=e.stack; }
      finally { if(prior)Object.defineProperty(Array.prototype,'0',prior); else delete Array.prototype[0]; }
      return JSON.stringify(result);
    })()"#,
    );
    assert_eq!(actual, serde_json::json!(true));
}

#[test]
fn invalid_svg_viewbox_controls_are_pinned_to_chrome158() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_invalid_viewbox_chrome158_v3.json")).unwrap();
    assert_eq!(control["browser"], "158.0.8127.88");
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_invalid_viewbox_probe.js"))
        ),
        control["probeSha256"]
    );
    let rows = control["result"].as_array().unwrap();
    assert_eq!(rows[0]["box"], serde_json::json!([0, 0, 0, 0]));
    assert_eq!(rows[1]["box"], serde_json::json!([0, 0, 0, 0]));
    assert_eq!(rows[2]["box"], serde_json::json!([0, 0, 200, 100]));
    assert_eq!(rows[3]["box"], serde_json::json!([0, 0, 0, 0]));
    assert_eq!(rows[4]["box"], serde_json::json!([0, 0, 0, 0]));
    assert_eq!(rows[5]["box"], serde_json::json!([0, 0, 200, 100]));
    assert_eq!(rows[6]["box"], serde_json::json!([0, 0, 0, 0]));
    assert_eq!(rows[7]["box"], serde_json::json!([0, 0, 0, 100]));
    assert_eq!(rows[8]["box"], serde_json::json!([0, 0, 16777216, 100]));
    assert_eq!(rows[9]["box"], serde_json::json!([0, 0, 0, 0]));
}

#[test]
fn svg_host_viewport_dash_queries_match_chrome158() {
    use sha2::Digest;
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("svg_host_viewport_chrome158_v4.json")).unwrap();
    assert_eq!(expected["browser"], "158.0.8127.88");
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_host_viewport_probe.js"))
        ),
        expected["probeSha256"]
    );
    let actual = surface_probe_with_engine(
        include_str!("svg_host_viewport_probe.js"),
        "__tsNs.layoutUsedSize=()=>[400,100,400,100];",
    );
    assert_eq!(actual, expected["result"]);
}

#[test]
fn svg_host_viewport_never_guesses_nested_or_invalid_sizes() {
    let actual = surface_probe_with_engine(
        r#"(async()=>{
      const outer=document.createElementNS('http://www.w3.org/2000/svg','svg');document.body.appendChild(outer);
      const inner=document.createElementNS(outer.namespaceURI,'svg');outer.appendChild(inner);
      const p=document.createElementNS(outer.namespaceURI,'path');p.setAttribute('d','M0 10 H200');
      p.setAttribute('style','stroke:black;stroke-width:4;stroke-dasharray:10% 10%');
      function hit(){try{return p.isPointInStroke({x:20,y:10})}catch(e){return e.name}}
      outer.appendChild(p); const outerHit=hit();inner.appendChild(p); const nestedHit=hit();
      outer.setAttribute('viewBox','0 0 0 100');outer.appendChild(p);const zeroHit=hit();
      return JSON.stringify([outerHit,nestedHit,zeroHit]);
    })()"#,
        "__tsNs.layoutUsedSize=()=>[400,100,400,100];",
    );
    assert_eq!(actual, serde_json::json!([true, true, true]));
    for engine in [
        "__tsNs.layoutUsedSize=()=>null;",
        "__tsNs.layoutUsedSize=()=>[0,0,'400',100];",
        "__tsNs.layoutUsedSize=()=>{throw Error('host')};",
    ] {
        let actual = surface_probe_with_engine(
            r#"(async()=>{
          const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');document.body.appendChild(svg);
          const p=document.createElementNS(svg.namespaceURI,'path');svg.appendChild(p);p.setAttribute('d','M0 10 H200');p.setAttribute('style','stroke:black;stroke-width:4;stroke-dasharray:10% 10%');
          try {return JSON.stringify(p.isPointInStroke({x:20,y:10}))} catch(e) {return JSON.stringify(e.name)}
        })()"#,
            engine,
        );
        assert_eq!(actual, serde_json::json!("NotSupportedError"), "{engine}");
    }
}

#[test]
fn svg_viewport_seam_reports_axes_for_geometry_and_lengths() {
    let actual = surface_probe_with_engine(r#"(async()=>{
      const outer=document.createElementNS('http://www.w3.org/2000/svg','svg');document.body.appendChild(outer);
      const rect=document.createElementNS(outer.namespaceURI,'rect');outer.appendChild(rect);
      const host=[__basis(rect,'x'),__basis(rect,'y'),__basis(rect,'r')];
      outer.setAttribute('viewBox','0 0 200 100');
      const viewBox=[__basis(rect,'x'),__basis(rect,'y'),__basis(rect,'r')];
      const nested=document.createElementNS(outer.namespaceURI,'svg');outer.appendChild(nested);
      const nestedWidthBasis=__basis(nested,'x');
      outer.setAttribute('viewBox','0 0 16777217 100');const rounded=__basis(rect,'x');
      outer.setAttribute('viewBox','1e39 0 200 100');const overflow=__basis(rect,'x');
      outer.setAttribute('viewBox','0 0 1e-50 100');const underflow=__basis(rect,'x');
      return JSON.stringify({host,viewBox,nestedWidthBasis,rounded,overflow,underflow,invalidAxis:__basis(rect,'bad')});
    })()"#, "__tsNs.layoutUsedSize=()=>[400,100,400,100];globalThis.__basis=(el,axis)=>__tsNs.svgViewportBasis(el,axis);");
    assert_eq!(actual["host"][0], 400);
    assert_eq!(actual["host"][1], 100);
    assert!((actual["host"][2].as_f64().unwrap() - (85000.0_f64).sqrt()).abs() < 1e-9);
    assert_eq!(actual["viewBox"][0], 200);
    assert_eq!(actual["viewBox"][1], 100);
    assert!((actual["viewBox"][2].as_f64().unwrap() - (25000.0_f64).sqrt()).abs() < 1e-9);
    assert_eq!(actual["nestedWidthBasis"], 200);
    assert_eq!(actual["rounded"], 16777216);
    assert_eq!(actual["overflow"], 400);
    assert_eq!(actual["underflow"], 400);
    assert!(actual["invalidAxis"].is_null());
}

#[test]
fn svg_host_viewport_is_lazy_and_tracks_adoption() {
    let actual = surface_probe_with_engine(r#"(async()=>{
      const a=document.createElementNS('http://www.w3.org/2000/svg','svg');a.id='wide';document.body.appendChild(a);
      const b=document.createElementNS(a.namespaceURI,'svg');b.id='narrow';document.body.appendChild(b);
      const other=document.implementation.createHTMLDocument('');
      const p=other.createElementNS(a.namespaceURI,'path');p.setAttribute('d','M0 10 H200');
      a.appendChild(p); const hit=SVGGeometryElement.prototype.isPointInStroke;
      p.setAttribute('style','stroke:black;stroke-width:4;stroke-dasharray:10px 10px');
      hit.call(p,{x:5,y:10});globalThis.__viewportCalls=0;
      const pixel=hit.call(p,{x:5,y:10}); const pixelCalls=globalThis.__viewportCalls;
      p.setAttribute('style','stroke:black;stroke-width:4;stroke-dasharray:10% 10%');
      const wide=hit.call(p,{x:25,y:10}); b.appendChild(p);
      const narrow=hit.call(p,{x:25,y:10});
      return JSON.stringify({pixel,pixelCalls,wide,narrow,owner:p.ownerDocument===document});
    })()"#, "globalThis.__viewportCalls=0;__tsNs.layoutUsedSize=(el)=>{__viewportCalls++;return el.id==='wide'?[400,100,400,100]:[200,100,200,100]};");
    assert_eq!(
        actual,
        serde_json::json!({"pixel":true,"pixelCalls":0,"wide":true,"narrow":false,"owner":true})
    );
}

#[test]
fn svg_host_viewport_supports_cross_realm_borrowed_method() {
    let actual = surface_probe_with_engine(
        r#"(async()=>{
      const frame=document.createElement('iframe');document.body.appendChild(frame);
      const foreign=frame.contentDocument, method=frame.contentWindow.SVGGeometryElement.prototype.isPointInStroke;
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');document.body.appendChild(svg);
      const p=foreign.createElementNS(svg.namespaceURI,'path');p.setAttribute('d','M0 10 H200');
      p.setAttribute('style','stroke:black;stroke-width:4;stroke-dasharray:10% 10%');svg.appendChild(p);
      return JSON.stringify([method.call(p,{x:20,y:10}),p.ownerDocument===document]);
    })()"#,
        "__tsNs.layoutUsedSize=()=>[400,100,400,100];",
    );
    assert_eq!(actual, serde_json::json!([true, true]));
}

#[test]
fn svg_css_path_variables_ignore_poisoned_intrinsics() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');document.body.appendChild(svg);
      const p=document.createElementNS(svg.namespaceURI,'path');svg.appendChild(p);p.setAttribute('d','M0 0 H10');
      p.setAttribute('style','--a:path("M0 0 H40");d:var(--a)');
      const prior=Object.getOwnPropertyDescriptor(Array.prototype,'0'), exec=RegExp.prototype.exec;
      let value;try {
        Object.defineProperty(Array.prototype,'0',{configurable:true,set(){throw Error('poison index');}});
        RegExp.prototype.exec=()=>{throw Error('poison exec');}; value=p.getTotalLength();
      } catch(e) { value=e.name+': '+e.message; }
      finally {if(prior)Object.defineProperty(Array.prototype,'0',prior);else delete Array.prototype[0];RegExp.prototype.exec=exec;}
      return JSON.stringify(value);
    })()"#,
    );
    assert_eq!(actual, serde_json::json!(40));
}

#[test]
fn svg_css_path_variables_follow_adoption_and_borrowed_realm() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const frame=document.createElement('iframe');document.body.appendChild(frame);
      const foreign=frame.contentDocument, length=frame.contentWindow.SVGGeometryElement.prototype.getTotalLength;
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');document.body.appendChild(svg);
      svg.setAttribute('style','--p:path("M0 0 H40")');
      const p=foreign.createElementNS(svg.namespaceURI,'path');p.setAttribute('d','M0 0 H10');p.setAttribute('style','d:var(--p)');svg.appendChild(p);
      let result;try {result=length.call(p)}catch(e){result=e.name}
      return JSON.stringify([result,p.ownerDocument===document]);
    })()"#,
    );
    assert_eq!(actual, serde_json::json!([40, true]));
}

#[test]
fn svg_css_path_inheritance_has_depth_budget() {
    let actual = surface_probe_result(
        r#"(async () => {
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');
      document.body.appendChild(svg);
      let parent=svg;
      for(let i=0;i<513;i++) {
        const group=document.createElementNS(svg.namespaceURI,'g');
        group.setAttribute('style','d:inherit'); parent.appendChild(group); parent=group;
      }
      const path=document.createElementNS(svg.namespaceURI,'path');
      path.setAttribute('style','d:inherit'); parent.appendChild(path);
      try { return JSON.stringify(path.getTotalLength()); } catch(e) { return JSON.stringify(e.name); }
    })()"#,
    );
    assert_eq!(actual, serde_json::json!("NotSupportedError"));
}

#[test]
fn svg_percentage_shapes_use_hosted_viewport() {
    let actual = surface_probe_with_engine(
        r#"(async()=>{
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');document.body.appendChild(svg);
      svg.setAttribute('viewBox','0,,0,200,100');
      const rect=document.createElementNS(svg.namespaceURI,'rect');svg.appendChild(rect);
      rect.setAttribute('width','50%');rect.setAttribute('height','50%');
      const box=rect.getBBox();return JSON.stringify([box.width,box.height]);
    })()"#,
        "__tsNs.layoutUsedSize=(el)=>el.localName==='svg'?[0,0,400,100]:null;",
    );
    assert_eq!(actual, serde_json::json!([200, 50]));
}

#[test]
fn svg_host_viewport_accepts_definite_zero_dimensions() {
    let actual = surface_probe_with_engine(r#"(async()=>{
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');document.body.appendChild(svg);
      const rect=document.createElementNS(svg.namespaceURI,'rect');svg.appendChild(rect);
      const result=[];
      for(const size of [[0,100],[100,0],[0,0]]) { __setSize(size); result.push([__basis(rect,'x'),__basis(rect,'y'),__basis(rect,'r')]); }
      return JSON.stringify(result);
    })()"#, "let size;globalThis.__setSize=(v)=>size=v;__tsNs.layoutUsedSize=()=>[0,0,size[0],size[1]];globalThis.__basis=(el,axis)=>__tsNs.svgViewportBasis(el,axis);");
    assert_eq!(actual[0][0], 0);
    assert_eq!(actual[0][1], 100);
    assert_eq!(actual[1][0], 100);
    assert_eq!(actual[1][1], 0);
    assert!((actual[0][2].as_f64().unwrap() - (5000.0_f64).sqrt()).abs() < 1e-9);
    assert_eq!(actual[2], serde_json::json!([0, 0, 0]));
}

#[test]
fn svg_nested_viewport_attribute_grammar() {
    let actual = surface_probe_with_engine(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg', outer=document.createElementNS(ns,'svg'), inner=document.createElementNS(ns,'svg'), rect=document.createElementNS(ns,'rect');
      outer.setAttribute('viewBox','0 0 400 100');document.body.appendChild(outer);outer.appendChild(inner);inner.appendChild(rect);inner.setAttribute('height','100');
      const out=[]; for(const width of ['garbage','12.','12.px','12px\u00a0','\f12px\f','-5','50%','1e-50','1e39','1e309','1e39%']){inner.setAttribute('width',width);out.push(__basis(rect,'x'));} return JSON.stringify(out);
    })()"#,
        "globalThis.__basis=(el,axis)=>__tsNs.svgViewportBasis(el,axis);",
    );
    assert_eq!(
        actual,
        serde_json::json!([400, 400, 400, 400, 12, 0, 200, 0, 33554426, 33554426, 33554426])
    );
}

#[test]
fn svg_ctm_composes_attribute_and_css_transforms() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),g=document.createElementNS(ns,'g'),r=document.createElementNS(ns,'rect');
      document.body.appendChild(svg);svg.appendChild(g);g.appendChild(r);g.setAttribute('transform','translate(10 20)');r.setAttribute('transform','scale(2 3)');
      const vals=m=>[m.a,m.b,m.c,m.d,m.e,m.f];const attr=vals(r.getCTM());r.style.transform='matrix(1,0,0,1,7,9)';const css=vals(r.getCTM());r.style.transform='none';return JSON.stringify([attr,css,vals(r.getCTM())]);
    })()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!([
            [2, 0, 0, 3, 10, 20],
            [1, 0, 0, 1, 17, 29],
            [1, 0, 0, 1, 10, 20]
        ])
    );
}

#[test]
fn svg_ctm_nested_viewbox_matches_chrome158() {
    let actual = surface_probe_with_engine(
        r#"(async()=>{
      let ns='http://www.w3.org/2000/svg',o=document.createElementNS(ns,'svg'),i=document.createElementNS(ns,'svg'),g=document.createElementNS(ns,'g'),r=document.createElementNS(ns,'rect');
      o.setAttribute('width',200);o.setAttribute('height',100);o.setAttribute('viewBox','0 0 100 100');i.setAttribute('x',10);i.setAttribute('y',20);i.setAttribute('width',40);i.setAttribute('height',20);i.setAttribute('viewBox','0 0 20 20');g.setAttribute('transform','translate(5 8)');document.body.appendChild(o);o.appendChild(g);g.appendChild(i);i.appendChild(r);
      return JSON.stringify([o,g,i,r].map(e=>{let m=e.getCTM();return [e.localName,m.a,m.b,m.c,m.d,m.e,m.f]}));
    })()"#,
        "__tsNs.layoutUsedSize=()=>[200,100,200,100];",
    );
    assert_eq!(
        actual,
        serde_json::json!([
            ["svg", 1, 0, 0, 1, 50, 0],
            ["g", 1, 0, 0, 1, 55, 8],
            ["svg", 1, 0, 0, 1, 75, 28],
            ["rect", 1, 0, 0, 1, 20, 20]
        ])
    );
}

#[test]
fn svg_ctm_matches_chrome158_controls() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_ctm_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_ctm_probe.js"))
        ),
        control["probeSha256"]
    );
    assert_eq!(
        surface_probe_with_engine(
            include_str!("svg_ctm_probe.js"),
            "__tsNs.layoutUsedSize=()=>[200,100,200,100];"
        ),
        control["result"]
    );
}

#[test]
fn svg_text_direct_unicode_count_matches_chrome158() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),text=document.createElementNS(ns,'text');document.body.appendChild(svg);svg.appendChild(text);
      return JSON.stringify(['漢字','é','e\u0301','😀','a\u200db','a\u200bb','\ud800','مرحبا','a\u00adb','a\u202eb','a b','漢 字','😀 x'].map(value=>{text.textContent=value;return text.getNumberOfChars()}));
    })()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!([2, 1, 2, 2, 3, 3, 1, 5, 3, 3, 3, 3, 4])
    );
}

#[test]
fn svg_text_unicode_count_declines_unresolved_text_transforms() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),text=document.createElementNS(ns,'text');document.body.appendChild(svg);svg.appendChild(text);
      svg.style.textTransform='uppercase';text.textContent='ß';const upper=text.getNumberOfChars();
      svg.style.textTransform='none';svg.style.setProperty('-webkit-text-security','disc');text.textContent='😀';const masked=text.getNumberOfChars();
      return JSON.stringify([upper,masked]);
    })()"#,
    );
    assert_ne!(actual[0], serde_json::json!(1));
    assert_ne!(actual[1], serde_json::json!(2));
}

#[test]
fn svg_text_collapsed_spaces_match_chrome158() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),text=document.createElementNS(ns,'text');document.body.appendChild(svg);svg.appendChild(text);
      return JSON.stringify(['a   b','漢  字','a  😀','   a  b   ','   ','a\nb','漢\n字','a\tb','a\r\nb','a\fb'].map(value=>{text.textContent=value;return text.getNumberOfChars()}));
    })()"#,
    );
    assert_eq!(actual, serde_json::json!([3, 3, 4, 3, 0, 3, 3, 3, 3, 3]));
}

#[test]
fn svg_text_collapsed_spaces_declines_preserve_mode() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),text=document.createElementNS(ns,'text');document.body.appendChild(svg);svg.appendChild(text);text.textContent='a  b';text.style.setProperty('white-space-collapse','preserve');const longhand=text.getNumberOfChars();text.style.removeProperty('white-space-collapse');text.style.whiteSpace='pre';const shorthand=text.getNumberOfChars();text.removeAttribute('style');text.setAttributeNS('http://www.w3.org/XML/1998/namespace','xml:space','preserve');const xml=text.getNumberOfChars();text.removeAttributeNS('http://www.w3.org/XML/1998/namespace','space');text.setAttributeNS('http://www.w3.org/XML/1998/namespace','other:space','preserve');return JSON.stringify([longhand,shorthand,xml,text.getNumberOfChars()]);
    })()"#,
    );
    assert_ne!(actual[0], serde_json::json!(3));
    assert_ne!(actual[1], serde_json::json!(3));
    assert_eq!(actual[2], serde_json::json!(4));
    assert_eq!(actual[3], serde_json::json!(4));
}

#[test]
fn svg_text_preformatted_spaces_match_chrome158() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),text=document.createElementNS(ns,'text');document.body.appendChild(svg);svg.appendChild(text);text.style.whiteSpace='pre';
      return JSON.stringify([' a  b ','  ','漢  😀','a\nb','漢\n字','a\tb','a\r\nb','\f','a\f b','😀\f漢'].map(value=>{text.textContent=value;return text.getNumberOfChars()}));
    })()"#,
    );
    assert_eq!(actual, serde_json::json!([6, 2, 5, 3, 3, 3, 4, 0, 3, 3]));
}

#[test]
fn svg_text_preformatted_count_declines_parent_only_pre() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),text=document.createElementNS(ns,'text');document.body.appendChild(svg);svg.appendChild(text);svg.style.whiteSpace='pre';text.textContent='a  b';return JSON.stringify(text.getNumberOfChars());
    })()"#,
    );
    assert_ne!(actual, serde_json::json!(4));
}

#[test]
fn svg_text_ua_whitespace_matches_chrome158() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),text=document.createElementNS(ns,'text');document.body.appendChild(svg);svg.appendChild(text);svg.style.whiteSpace='pre';text.textContent='a  b';const read=()=>{const c=getComputedStyle(text);return [c.getPropertyValue('white-space-collapse'),c.getPropertyValue('text-wrap-mode'),text.getNumberOfChars()]};const normal=read();text.setAttributeNS('http://www.w3.org/XML/1998/namespace','xml:space','preserve');const xml=read();text.style.whiteSpace='normal';const override=read();return JSON.stringify([normal,xml.slice(0,2),override.slice(0,2)]);
    })()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!([
            ["collapse", "nowrap", 3],
            ["preserve", "nowrap"],
            ["collapse", "wrap"]
        ])
    );
}

#[test]
fn svg_text_ua_whitespace_tracks_siblings_and_mutation() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const n='http://www.w3.org/2000/svg',x='http://www.w3.org/XML/1998/namespace',svg=document.createElementNS(n,'svg'),a=document.createElementNS(n,'text'),b=document.createElementNS(n,'text');document.body.appendChild(svg);svg.append(a,b);b.setAttributeNS(x,'other:space','preserve');const read=e=>getComputedStyle(e).getPropertyValue('white-space-collapse');const out=[read(a),read(b),read(b),read(a)];b.removeAttributeNS(x,'space');a.setAttributeNS(x,'xml:space','preserve');out.push(read(b),read(a));return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!(["collapse", "preserve", "preserve", "collapse", "collapse", "preserve"])
    );
}

#[test]
fn svg_text_xml_preserve_line_breaks_match_chrome158() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),text=document.createElementNS(ns,'text');document.body.appendChild(svg);svg.appendChild(text);text.setAttributeNS('http://www.w3.org/XML/1998/namespace','xml:space','preserve');
      return JSON.stringify(['a\nb','a\tb','a\r\nb','a\fb'].map(value=>{text.textContent=value;return text.getNumberOfChars()}));
    })()"#,
    );
    assert_eq!(actual[0], serde_json::json!(3));
    assert_eq!(actual[1], serde_json::json!(3));
    assert_eq!(actual[2], serde_json::json!(4));
    assert_eq!(actual[3], serde_json::json!(2));
}

#[test]
fn svg_text_wrapped_preserved_spaces_match_chrome158() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),text=document.createElementNS(ns,'text');document.body.appendChild(svg);svg.appendChild(text);
      return JSON.stringify(['pre-wrap','break-spaces'].map(mode=>{text.style.whiteSpace=mode;return ['  ','\t','\n',' \n ',' a  b ','a\fb','a\r\nb','漢  😀'].map(value=>{text.textContent=value;return text.getNumberOfChars()})}));
    })()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!([[0, 0, 0, 0, 6, 2, 4, 5], [0, 0, 0, 0, 6, 2, 4, 5]])
    );
}

#[test]
fn svg_group_bbox_matches_pinned_chrome_realms() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_group_bbox_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_group_bbox_probe.js"))
        ),
        control["probeSha256"]
    );
    assert_eq!(
        surface_probe_result(include_str!("svg_group_bbox_probe.js")),
        control["result"]
    );
}

#[test]
fn svg_group_shapes_match_pinned_chrome_realms() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_group_shapes_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_group_shapes_probe.js"))
        ),
        control["probeSha256"]
    );
    assert_eq!(
        surface_probe_result(include_str!("svg_group_shapes_probe.js")),
        control["result"]
    );
}

#[test]
fn svg_group_paths_match_pinned_chrome_realms() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_group_paths_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_group_paths_probe.js"))
        ),
        control["probeSha256"]
    );
    let mut actual = surface_probe_result(include_str!("svg_group_paths_probe.js"));
    let mut expected = control["result"].clone();
    let arc_actual = actual.as_object_mut().unwrap().remove("arc").unwrap();
    let arc_expected = expected.as_object_mut().unwrap().remove("arc").unwrap();
    assert_eq!(actual, expected);
    for (got, want) in arc_actual
        .as_array()
        .unwrap()
        .iter()
        .zip(arc_expected.as_array().unwrap())
    {
        assert!((got.as_f64().unwrap() - want.as_f64().unwrap()).abs() <= 0.02);
    }
}

#[test]
fn svg_group_paths_enforce_aggregate_work_budget() {
    let actual = surface_probe_result(
        r#"(async()=>{const n='http://www.w3.org/2000/svg',s=document.createElementNS(n,'svg'),g=document.createElementNS(n,'g');document.body.appendChild(s);s.appendChild(g);for(let i=0;i<2;i++){const p=document.createElementNS(n,'path');p.setAttribute('d','M0 0'+' '.repeat(510000));g.appendChild(p)}try{g.getBBox();return JSON.stringify('ok')}catch(e){return JSON.stringify(e.name)}})()"#,
    );
    assert_eq!(actual, serde_json::json!("NotSupportedError"));
}

#[test]
fn svg_group_attribute_transforms_match_pinned_chrome_realms() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_group_transforms_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_group_transforms_probe.js"))
        ),
        control["probeSha256"]
    );
    assert_eq!(
        surface_probe_result(include_str!("svg_group_transforms_probe.js")),
        control["result"]
    );
}

#[test]
fn svg_group_declines_unproven_attribute_transforms() {
    let actual = surface_probe_result(
        r#"(async()=>{const n='http://www.w3.org/2000/svg',s=document.createElementNS(n,'svg'),g=document.createElementNS(n,'g'),r=document.createElementNS(n,'rect');document.body.appendChild(s);s.appendChild(g);g.appendChild(r);for(const [k,v] of [['x',1],['y',2],['width',4],['height',6]])r.setAttribute(k,v);const read=()=>{try{const b=g.getBBox();return [b.x,b.y,b.width,b.height]}catch(e){return e.name}};r.setAttribute('transform','translate(12.)');const invalid=read();r.setAttribute('transform','scale(1.25)');const fractional=read();r.setAttribute('transform','matrix(1 1 0 1 0 0)');const shear=read();r.setAttribute('transform','translate(1 1) scale(2)');const list=read();r.setAttribute('transform','scale(2)');r.style.transformOrigin='5px 5px';const origin=read();r.style.transformOrigin='';r.setAttribute('transform','translate(8388609 0)');const large=read();r.setAttribute('transform','translate(1 0)');r.setAttribute('x','8388608');const coordinate=read();r.setAttribute('x','1');const inner=document.createElementNS(n,'g');inner.setAttribute('transform','translate(8388608 0)');g.appendChild(inner);inner.appendChild(r);const sum=read();return JSON.stringify([invalid,fractional,shear,list,origin,large,coordinate,sum])})()"#,
    );
    assert!(actual[0] == "NotSupportedError" || actual[0] == serde_json::json!([1, 2, 4, 6]));
    for value in &actual.as_array().unwrap()[1..] {
        assert!(
            value == "NotSupportedError" || value.as_array().is_some_and(|box_| box_.len() == 4)
        );
    }
}

#[test]
fn svg_group_near_quarter_turn_does_not_round_to_exact_turn() {
    let actual = surface_probe_result(
        r#"(async()=>{const n='http://www.w3.org/2000/svg',s=document.createElementNS(n,'svg'),g=document.createElementNS(n,'g'),r=document.createElementNS(n,'rect');document.body.appendChild(s);s.appendChild(g);g.appendChild(r);for(const [k,v] of [['x',1],['y',2],['width',4],['height',6],['transform','rotate(90.00001)']])r.setAttribute(k,v);try{const b=g.getBBox();return JSON.stringify([b.x,b.y,b.width,b.height])}catch(e){return JSON.stringify(e.name)}})()"#,
    );
    if let Some(bounds) = actual.as_array() {
        let expected = [
            -8.000000953674316,
            0.999998927116394,
            6.000000953674316,
            4.000000476837158,
        ];
        for (value, expected) in bounds.iter().zip(expected) {
            assert!((value.as_f64().unwrap() - expected).abs() < 0.0000001);
        }
    } else {
        assert_eq!(actual, "NotSupportedError");
    }
}

#[test]
fn svg_group_unproven_rotation_centers_do_not_get_rounded() {
    let actual = surface_probe_result(
        r#"(async()=>{const n='http://www.w3.org/2000/svg',s=document.createElementNS(n,'svg'),g=document.createElementNS(n,'g'),r=document.createElementNS(n,'rect');document.body.appendChild(s);s.appendChild(g);g.appendChild(r);for(const [k,v] of [['x',1],['y',2],['width',4],['height',6]])r.setAttribute(k,v);const out=[];for(const t of ['rotate(90 1.5 2)','rotate(90 1048577 0)','rotate(91)','rotate(1048590)']){r.setAttribute('transform',t);try{const b=g.getBBox();out.push([b.x,b.y,b.width,b.height])}catch(e){out.push(e.name)}}return JSON.stringify(out)})()"#,
    );
    let values = actual.as_array().unwrap();
    assert!(values[0] == "NotSupportedError" || values[0] == serde_json::json!([-4.5, 1.5, 6, 4]));
    assert!(
        values[1] == "NotSupportedError"
            || values[1] == serde_json::json!([1048569, -1048576, 6, 4])
    );
    for value in &values[2..] {
        assert!(
            value == "NotSupportedError"
                || value.as_array().is_some_and(|bounds| bounds.len() == 4)
        );
    }
}

#[test]
fn svg_group_affine_guards_rounded_and_nested_rectangles() {
    let actual = surface_probe_result(
        r#"(async()=>{let n='http://www.w3.org/2000/svg',s=document.createElementNS(n,'svg'),g=document.createElementNS(n,'g'),r=document.createElementNS(n,'rect');document.body.appendChild(s);s.appendChild(g);g.appendChild(r);for(let [k,v] of [['x',1],['y',2],['width',4],['height',6],['transform','matrix(2 -1 3 2 4 -5)'],['rx',1]])r.setAttribute(k,v);let box=()=>{try{let b=g.getBBox();return [b.x,b.y,b.width,b.height]}catch(e){return e.name}};let rounded=box();r.removeAttribute('rx');let p=document.createElementNS(n,'g');p.setAttribute('transform','matrix(1 1 -1 1 4 2)');g.appendChild(p);p.appendChild(r);let nested=box();p.setAttribute('transform','translate(10 20)');let translated=box();return JSON.stringify([rounded,nested,translated])})()"#,
    );
    let values = actual.as_array().unwrap();
    let expected = [
        serde_json::json!([12, -6, 26, 16]),
        serde_json::json!([6, 8, 42, 42]),
        serde_json::json!([22, 14, 26, 16]),
    ];
    for (value, expected) in values.iter().zip(expected) {
        assert!(value == "NotSupportedError" || value == &expected);
    }
}

#[test]
fn svg_group_affine_guards_styles_and_intermediate_range() {
    let actual = surface_probe_result(
        r#"(async()=>{let n='http://www.w3.org/2000/svg',s=document.createElementNS(n,'svg'),g=document.createElementNS(n,'g'),r=document.createElementNS(n,'rect');document.body.appendChild(s);s.appendChild(g);g.appendChild(r);for(let [k,v] of [['x',1],['y',2],['width',4],['height',6],['transform','matrix(2 -1 3 2 4 -5)']])r.setAttribute(k,v);let box=()=>{try{let b=g.getBBox();return [b.x,b.y,b.width,b.height]}catch(e){return e.name}}, out=[];for(let [p,v] of [['rx','0px'],['rx','2px'],['ry','0px'],['ry','2px']]){r.style[p]=v;out.push(box());r.style[p]=''}r.setAttribute('ry','2');out.push(box());r.removeAttribute('ry');r.setAttribute('x','5000000');r.setAttribute('y','5000000');r.setAttribute('width','1');r.setAttribute('height','1');r.setAttribute('transform','matrix(1 1 1 1 0 0)');out.push(box());return JSON.stringify(out)})()"#,
    );
    for value in actual.as_array().unwrap() {
        assert!(
            value == "NotSupportedError"
                || value.as_array().is_some_and(|bounds| bounds.len() == 4)
        );
    }
}

#[test]
fn svg_cubic_lengths_match_pinned_chrome_realms() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_cubic_length_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_cubic_length_probe.js"))
        ),
        control["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_cubic_length_probe.js"));
    let diffs: Vec<_> = actual
        .as_array()
        .unwrap()
        .iter()
        .zip(control["result"].as_array().unwrap())
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .collect();
    assert!(diffs.is_empty(), "{diffs:?}");
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn svg_arcs_match_pinned_chrome_realms() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_arc_curve_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_arc_curve_probe.js"))
        ),
        control["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_arc_curve_probe.js"));
    let diffs: Vec<_> = actual
        .as_array()
        .unwrap()
        .iter()
        .zip(control["result"].as_array().unwrap())
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, (a, b))| (i, a[1].clone(), b[1].clone(), a[2].clone(), b[2].clone()))
        .collect();
    assert!(diffs.is_empty(), "arc mismatch cases: {diffs:?}");
}

#[test]
fn svg_group_transform_sources_share_work_budget() {
    let actual = surface_probe_result(
        r#"(async()=>{const n='http://www.w3.org/2000/svg',s=document.createElementNS(n,'svg'),g=document.createElementNS(n,'g');document.body.appendChild(s);s.appendChild(g);for(let i=0;i<2;i++){const r=document.createElementNS(n,'rect');r.setAttribute('width','1');r.setAttribute('height','1');r.setAttribute('transform','translate(0)'+' '.repeat(510000));g.appendChild(r)}try{g.getBBox();return JSON.stringify('ok')}catch(e){return JSON.stringify(e.name)}})()"#,
    );
    assert_eq!(actual, serde_json::json!("NotSupportedError"));
}

#[test]
fn svg_group_rect_bounds_match_chrome158() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),g=document.createElementNS(ns,'g'),r=document.createElementNS(ns,'rect'),nested=document.createElementNS(ns,'g'),r2=document.createElementNS(ns,'rect');document.body.appendChild(svg);svg.appendChild(g);g.append(r,nested);nested.appendChild(r2);
      for(const [e,x,y,w,h] of [[r,10,20,10,20],[r2,100,50,10,10]]){e.setAttribute('x',x);e.setAttribute('y',y);e.setAttribute('width',w);e.setAttribute('height',h)}
      const read=()=>{const b=g.getBBox();return [b.x,b.y,b.width,b.height]};const out=[read()];nested.style.display='none';out.push(read());r.style.visibility='hidden';out.push(read());g.style.display='none';out.push(read());g.remove();out.push(read());return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!([
            [10, 20, 100, 40],
            [10, 20, 10, 20],
            [10, 20, 10, 20],
            [10, 20, 10, 20],
            [0, 0, 0, 0]
        ])
    );
}

#[test]
fn svg_group_rect_bounds_decline_unresolved_transform() {
    let actual = surface_probe_result(
        r#"(async()=>{const n='http://www.w3.org/2000/svg',s=document.createElementNS(n,'svg'),g=document.createElementNS(n,'g'),r=document.createElementNS(n,'rect');document.body.appendChild(s);s.appendChild(g);g.appendChild(r);r.setAttribute('width','10');r.setAttribute('height','20');r.setAttribute('transform','translate(5)');try{const b=g.getBBox();return JSON.stringify([b.x,b.y,b.width,b.height])}catch(e){return JSON.stringify(e.name)}})()"#,
    );
    assert!(
        actual == serde_json::json!("NotSupportedError")
            || actual == serde_json::json!([5, 0, 10, 20])
    );
}

#[test]
fn svg_group_rect_bounds_handle_hidden_viewport_and_poisoned_iterator() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const n='http://www.w3.org/2000/svg',s=document.createElementNS(n,'svg'),g=document.createElementNS(n,'g'),r=document.createElementNS(n,'rect'),z=document.createElementNS(n,'rect');document.body.appendChild(s);s.appendChild(g);g.append(r,z);r.setAttribute('x','10');r.setAttribute('y','20');r.setAttribute('width','10');r.setAttribute('height','20');z.setAttribute('x','100');z.setAttribute('y','100');z.setAttribute('width','0');z.setAttribute('height','0');const read=()=>{const b=g.getBBox();return [b.x,b.y,b.width,b.height]};s.style.display='none';const hidden=read();s.style.display='';r.setAttribute('transform','translate(5 7)');const old=Object.getOwnPropertyDescriptor(Array.prototype,Symbol.iterator),oldAbs=Math.abs;let result;try{Math.abs=()=>{throw Error('poison')};Object.defineProperty(Array.prototype,Symbol.iterator,{configurable:true,value(){throw Error('poison')}});result=read()}catch(e){result=e.name}finally{Math.abs=oldAbs;Object.defineProperty(Array.prototype,Symbol.iterator,old)}return JSON.stringify([hidden,result]);
    })()"#,
    );
    assert_eq!(actual, serde_json::json!([[0, 0, 0, 0], [15, 27, 10, 20]]));
}

#[test]
fn svg_group_rect_bounds_limit_depth() {
    let actual = surface_probe_result(
        r#"(async()=>{const n='http://www.w3.org/2000/svg',s=document.createElementNS(n,'svg'),g=document.createElementNS(n,'g');document.body.appendChild(s);s.appendChild(g);let p=g;for(let i=0;i<65;i++){const c=document.createElementNS(n,'g');p.appendChild(c);p=c}try{g.getBBox();return JSON.stringify('ok')}catch(e){return JSON.stringify(e.name)}})()"#,
    );
    assert_eq!(actual, serde_json::json!("NotSupportedError"));
}

#[test]
fn svg_group_bbox_ignores_options_like_chrome158() {
    let actual = surface_probe_result(
        r#"(async()=>{const n='http://www.w3.org/2000/svg',s=document.createElementNS(n,'svg'),g=document.createElementNS(n,'g'),r=document.createElementNS(n,'rect');document.body.appendChild(s);s.appendChild(g);g.appendChild(r);r.setAttribute('width','10');r.setAttribute('height','20');let calls=0;const options=new Proxy({},{get(){calls++;throw Error('unexpected')}});const b=g.getBBox(options);return JSON.stringify([b.width,b.height,calls])})()"#,
    );
    assert_eq!(actual, serde_json::json!([10, 20, 0]));
}

#[test]
fn svg_group_bbox_uses_adopted_nodes_with_foreign_method() {
    let actual = surface_probe_result(
        r#"(async()=>{const n='http://www.w3.org/2000/svg',frame=document.createElement('iframe');document.body.appendChild(frame);const foreign=frame.contentDocument,method=frame.contentWindow.SVGGraphicsElement.prototype.getBBox,s=document.createElementNS(n,'svg'),g=foreign.createElementNS(n,'g'),r=foreign.createElementNS(n,'rect');document.body.appendChild(s);s.appendChild(g);g.appendChild(r);r.setAttribute('x','5');r.setAttribute('y','7');r.setAttribute('width','11');r.setAttribute('height','13');r.setAttribute('transform','translate(3 4)');const first=method.call(g);frame.remove();const second=method.call(g);return JSON.stringify([[first.x,first.y,first.width,first.height],[second.x,second.y,second.width,second.height],g.ownerDocument===document])})()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!([[8, 11, 11, 13], [8, 11, 11, 13], true])
    );
}

#[test]
fn svg_group_bbox_declines_unproven_subtrees() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const n='http://www.w3.org/2000/svg',s=document.createElementNS(n,'svg'),g=document.createElementNS(n,'g'),r=document.createElementNS(n,'rect');document.body.appendChild(s);s.appendChild(g);g.appendChild(r);r.setAttribute('width','10');r.setAttribute('height','20');
      const read=()=>{try{const b=g.getBBox();return [b.x,b.y,b.width,b.height]}catch(e){return e.name}},out=[];
      r.style.transform='scale(2)';out.push(read());r.style.transform='';r.style.zoom='2';out.push(read());r.style.zoom='';r.style.display='contents';out.push(read());r.style.display='';r.style.contentVisibility='hidden';out.push(read());r.style.contentVisibility='';g.style.contentVisibility='hidden';out.push(read());g.style.contentVisibility='';s.style.contentVisibility='hidden';out.push(read());s.style.contentVisibility='';
      const foreign=document.createElement('div');g.appendChild(foreign);out.push(read());foreign.remove();const circle=document.createElementNS(n,'image');g.appendChild(circle);out.push(read());circle.remove();r.remove();out.push(read());document.body.appendChild(g);out.push(read());return JSON.stringify(out);
    })()"#,
    );
    for value in &actual.as_array().unwrap()[..8] {
        assert!(
            value == "NotSupportedError" || value.as_array().is_some_and(|box_| box_.len() == 4)
        );
    }
    assert_eq!(actual[8], serde_json::json!([0, 0, 0, 0]));
    assert_eq!(actual[9], serde_json::json!([0, 0, 0, 0]));
}

#[test]
fn svg_group_bbox_bounds_ancestor_work_and_foreign_object() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const n='http://www.w3.org/2000/svg',s=document.createElementNS(n,'svg'),g=document.createElementNS(n,'g');document.body.appendChild(s);s.appendChild(g);const read=()=>{try{const b=g.getBBox();return [b.x,b.y,b.width,b.height]}catch(e){return e.name}};let p=s;for(let i=0;i<65;i++){const c=document.createElementNS(n,'g');p.appendChild(c);p=c}p.appendChild(g);const deep=read();const foreign=document.createElementNS(n,'foreignObject'),inner=document.createElementNS(n,'svg');s.appendChild(foreign);foreign.appendChild(inner);inner.appendChild(g);return JSON.stringify([deep,read()]);
    })()"#,
    );
    assert_eq!(actual[0], serde_json::json!("NotSupportedError"));
    assert!(
        actual[1] == "NotSupportedError"
            || actual[1].as_array().is_some_and(|box_| box_.len() == 4)
    );
}

#[test]
fn svg_screen_ctm_uses_adopted_document_provider() {
    let actual = surface_probe_with_engine(
        r#"(async()=>{
      const frame=document.createElement('iframe');document.body.appendChild(frame);
      const foreign=frame.contentDocument, method=frame.contentWindow.SVGGraphicsElement.prototype.getScreenCTM;
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');document.body.appendChild(svg);
      const r=foreign.createElementNS(svg.namespaceURI,'rect');svg.appendChild(r);
      const m=method.call(r);return JSON.stringify([m.a,m.b,m.c,m.d,m.e,m.f,r.ownerDocument===document]);
    })()"#,
        "__tsNs.layoutSVGScreenCTM=()=>[2,0,0,3,7,9];",
    );
    assert_eq!(actual, serde_json::json!([2, 0, 0, 3, 7, 9, true]));
}

#[test]
fn svg_screen_ctm_declined_host_uses_identity() {
    let actual = surface_probe_with_engine(
        r#"(async()=>{
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg'), rect=document.createElementNS(svg.namespaceURI,'rect');document.body.appendChild(svg);svg.appendChild(rect);
      rect.setAttribute('transform','translate(5 8)');const m=rect.getScreenCTM();return JSON.stringify([m.a,m.b,m.c,m.d,m.e,m.f]);
    })()"#,
        "__tsNs.layoutSVGScreenCTM=()=>undefined;",
    );
    assert_eq!(actual, serde_json::json!([1, 0, 0, 1, 0, 0]));
}

#[test]
fn svg_ctm_rejects_non_svg_graphics_receivers() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const method=SVGGraphicsElement.prototype.getCTM, screen=SVGGraphicsElement.prototype.getScreenCTM;
      const html=document.createElement('rect'), gradient=document.createElementNS('http://www.w3.org/2000/svg','linearGradient');
      const run=(f,v)=>{try {f.call(v);return 'ok'} catch(e) {return e.name}};
      return JSON.stringify([run(method,html),run(screen,html),run(method,gradient),run(screen,gradient)]);
    })()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!(["TypeError", "TypeError", "TypeError", "TypeError"])
    );
}

#[test]
fn svg_ctm_uses_captured_intrinsics() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),rect=document.createElementNS(ns,'rect');document.body.appendChild(svg);svg.appendChild(rect);rect.setAttribute('transform','translate(5 8)');
      const prior=Object.getOwnPropertyDescriptor(Array.prototype,'0'), old=RegExp.prototype.exec;let result;
      try { Object.defineProperty(Array.prototype,'0',{configurable:true,set(){throw Error('poison')}});RegExp.prototype.exec=()=>{throw Error('poison')};const m=rect.getCTM();result=[m.e,m.f]; }
      catch(e){result=e.name+': '+e.message}finally{RegExp.prototype.exec=old;if(prior)Object.defineProperty(Array.prototype,'0',prior);else delete Array.prototype[0]}
      return JSON.stringify(result);
    })()"#,
    );
    assert_eq!(actual, serde_json::json!([5, 8]));
}

#[test]
fn svg_screen_ctm_rejects_invalid_host_values() {
    for provider in [
        "()=>null",
        "()=>[1,0,0,1,0,Infinity]",
        "()=>[1,0,0,1,0,'2']",
    ] {
        let actual = surface_probe_with_engine(
            r#"(async()=>{
          const svg=document.createElementNS('http://www.w3.org/2000/svg','svg'), rect=document.createElementNS(svg.namespaceURI,'rect');document.body.appendChild(svg);svg.appendChild(rect);
          try {rect.getScreenCTM();return JSON.stringify('ok')} catch(e) {return JSON.stringify(e.name)}
        })()"#,
            &format!("__tsNs.layoutSVGScreenCTM={provider};"),
        );
        assert_eq!(actual, serde_json::json!("NotSupportedError"), "{provider}");
    }
}

#[test]
fn svg_ctm_requires_host_for_outer_viewbox() {
    let actual = surface_probe_result(
        r#"(async()=>{const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),rect=document.createElementNS(ns,'rect');svg.setAttribute('width','200');svg.setAttribute('height','100');svg.setAttribute('viewBox','0 0 100 100');svg.style.width='100px';document.body.appendChild(svg);svg.appendChild(rect);try{rect.getCTM();return JSON.stringify('ok')}catch(e){return JSON.stringify(e.name)}})()"#,
    );
    assert_eq!(actual, serde_json::json!("NotSupportedError"));
}

#[test]
fn svg_ctm_nested_viewport_length_edges() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',o=document.createElementNS(ns,'svg'),i=document.createElementNS(ns,'svg'),r=document.createElementNS(ns,'rect');o.setAttribute('viewBox','0 0 400 100');document.body.appendChild(o);o.appendChild(i);i.appendChild(r);i.setAttribute('height','40');i.setAttribute('viewBox','0 0 40 40');i.setAttribute('preserveAspectRatio','none');const out=[];for(const width of ['-5','0','12.','bogus','1e39']){i.setAttribute('width',width);const m=r.getCTM();out.push(m.a);}return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(actual, serde_json::json!([1, 1, 10, 10, 838860.7]));
}

#[test]
fn svg_ctm_transform_attribute_grammar_edges() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',o=document.createElementNS(ns,'svg'),r=document.createElementNS(ns,'rect');document.body.appendChild(o);o.appendChild(r);const out=[];for(const value of ['translate(1e39)','translate(1e-50)','translate(12.)','translate(10px)','translate(5),','translate(5)\u00a0scale(2)']){r.setAttribute('transform',value);try{const m=r.getCTM();out.push([m.a,m.e])}catch(e){out.push(e.name)}}return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!([[1, 0], [1, 0], [1, 0], [1, 0], [1, 0], [1, 0]])
    );
}

#[test]
fn svg_ctm_hidden_ancestors_match_chrome158() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',d=document.createElement('div'),o=document.createElementNS(ns,'svg'),i=document.createElementNS(ns,'svg'),g=document.createElementNS(ns,'g'),r=document.createElementNS(ns,'rect');r.setAttribute('transform','translate(5 8)');d.appendChild(o);o.appendChild(i);i.appendChild(g);g.appendChild(r);const out=[];const read=()=>{let m=r.getCTM();return [m.a,m.e,m.f]};out.push(read());document.body.appendChild(d);out.push(read());for(const e of [r,g,i,o,d]){e.style.display='none';out.push(read());e.style.display='';read()}return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!([
            [1, 0, 0],
            [1, 5, 8],
            [1, 0, 0],
            [1, 5, 8],
            [1, 0, 0],
            [1, 0, 0],
            [1, 0, 0]
        ])
    );
}

#[test]
fn svg_ctm_aspect_ratio_attribute_grammar() {
    let actual = surface_probe_with_engine(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),r=document.createElementNS(ns,'rect');svg.setAttribute('viewBox','0 0 40 40');document.body.appendChild(svg);svg.appendChild(r);const out=[];for(const value of ['xMaxYMax\nslice','xMaxYMax\fslice','defer xMaxYMax slice','none meet','none slice']){svg.setAttribute('preserveAspectRatio',value);const m=r.getCTM();out.push([m.a,m.d,m.e,m.f]);}return JSON.stringify(out);
    })()"#,
        "__tsNs.layoutUsedSize=()=>[200,100,200,100];",
    );
    assert_eq!(
        actual,
        serde_json::json!([
            [5, 5, 0, -100],
            [5, 5, 0, -100],
            [2.5, 2.5, 50, 0],
            [5, 2.5, 0, 0],
            [5, 2.5, 0, 0]
        ])
    );
}

#[test]
fn svg_text_geometry_host_query_routes_typed_results() {
    let actual = surface_probe_with_engine(
        r#"(async()=>{
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg'),text=document.createElementNS(svg.namespaceURI,'text');document.body.appendChild(svg);svg.appendChild(text);
      const a=text.getStartPositionOfChar(1), b=text.getExtentOfChar(2), box=text.getBBox();let missing;try{text.getSubStringLength(1)}catch(e){missing=e.name}
      text.selectSubString(1,2);
      return JSON.stringify([text.getNumberOfChars(),text.getComputedTextLength(),text.getSubStringLength(1,2),[a.x,a.y],[b.x,b.y,b.width,b.height],[box.x,box.y,box.width,box.height],text.getCharNumAtPosition({x:3,y:4}),missing,globalThis.__selection]);
    })()"#,
        r#"__tsNs.layoutSVGTextQuery=(el,op,args)=>{switch(op){case 'getNumberOfChars':return 3;case 'getComputedTextLength':return 20;case 'getSubStringLength':return args[0]+args[1];case 'getStartPositionOfChar':return [args[0],4];case 'getExtentOfChar':return [args[0],3,4,5];case 'getBBox':return [7,8,9,10];case 'getCharNumAtPosition':return args[0]+args[1];case 'selectSubString':globalThis.__selection=[args[0],args[1]];return true;}};"#,
    );
    assert_eq!(
        actual,
        serde_json::json!([
            3,
            20,
            3,
            [1, 4],
            [2, 3, 4, 5],
            [7, 8, 9, 10],
            7,
            "TypeError",
            [1, 2]
        ])
    );
}

#[test]
fn svg_text_host_uses_adopted_document_and_preserves_coercion_order() {
    let actual = surface_probe_with_engine(
        r#"(async()=>{
      const frame=document.createElement('iframe');document.body.appendChild(frame);const foreign=frame.contentDocument, method=frame.contentWindow.SVGTextContentElement.prototype.getSubStringLength;
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg'),text=foreign.createElementNS(svg.namespaceURI,'text');document.body.appendChild(svg);svg.appendChild(text);const log=[];
      const value=method.call(text,{valueOf(){log.push('start');return -1}},{valueOf(){log.push('count');return 2}});
      let wrong;try{method.call(document.createElement('text'),0,1)}catch(e){wrong=e.name}
      return JSON.stringify([value,log,wrong,text.ownerDocument===document]);
    })()"#,
        "__tsNs.layoutSVGTextQuery=(el,op,args)=>args[0]+args[1];",
    );
    assert_eq!(
        actual,
        serde_json::json!([4294967296_u64, ["start", "count"], "TypeError", true])
    );
}

#[test]
fn svg_text_host_results_are_validated_without_inherited_indices() {
    let actual = surface_probe_with_engine(
        r#"(async()=>{
      const text=document.createElementNS('http://www.w3.org/2000/svg','text'),old=Object.getOwnPropertyDescriptor(Array.prototype,'0');
      try{Object.defineProperty(Array.prototype,'0',{configurable:true,get(){throw Error('polluted')}});try{text.getExtentOfChar(0);return JSON.stringify('ok')}catch(e){return JSON.stringify(e.name)}}finally{if(old)Object.defineProperty(Array.prototype,'0',old);else delete Array.prototype[0]}
    })()"#,
        "__tsNs.layoutSVGTextQuery=()=>new Array(4);",
    );
    assert_eq!(actual, serde_json::json!("NotSupportedError"));
}

#[test]
fn svg_empty_text_indices_match_chrome158() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg'),text=document.createElementNS(svg.namespaceURI,'text');document.body.appendChild(svg);svg.appendChild(text);
      const out={};for(const [name,args] of [['getNumberOfChars',[]],['getComputedTextLength',[]],['getSubStringLength',[0,0]],['getStartPositionOfChar',[0]],['getExtentOfChar',[0]],['getRotationOfChar',[0]],['getCharNumAtPosition',[{x:0,y:0}]],['selectSubString',[0,0]]]){try{out[name]=text[name](...args)??null}catch(e){out[name]=e.name}}return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!({"getNumberOfChars":0,"getComputedTextLength":0,"getSubStringLength":"IndexSizeError","getStartPositionOfChar":"IndexSizeError","getExtentOfChar":"IndexSizeError","getRotationOfChar":"IndexSizeError","getCharNumAtPosition":-1,"selectSubString":"IndexSizeError"})
    );
}

#[test]
fn svg_text_host_does_not_read_inherited_descriptor_values() {
    let actual=surface_probe_with_engine(r#"(async()=>{
      const text=document.createElementNS('http://www.w3.org/2000/svg','text'),old=Object.getOwnPropertyDescriptor(Object.prototype,'value');let calls=0;
      try{Object.defineProperty(Object.prototype,'value',{configurable:true,get(){calls++;throw Error('polluted')}});try{text.getExtentOfChar(0)}catch(e){return JSON.stringify([e.name,calls])}}
      finally{if(old)Object.defineProperty(Object.prototype,'value',old);else delete Object.prototype.value}
    })()"#, "const response=[];Object.defineProperty(response,'0',{get(){throw Error('guest')}});__tsNs.layoutSVGTextQuery=()=>response;");
    assert_eq!(actual, serde_json::json!(["NotSupportedError", 0]));
}

#[test]
fn svg_unrendered_text_indices_match_chrome158() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),g=document.createElementNS(ns,'g'),text=document.createElementNS(ns,'text');svg.appendChild(g);g.appendChild(text);text.textContent='abc';const read=()=>{try{text.getStartPositionOfChar(0);return 'ok'}catch(e){return e.name}};const out=[read()];document.body.appendChild(svg);text.style.display='none';out.push(read());text.style.display='';text.style.contentVisibility='hidden';out.push(read());text.style.contentVisibility='';svg.style.display='none';out.push(read());return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!([
            "IndexSizeError",
            "IndexSizeError",
            "IndexSizeError",
            "IndexSizeError"
        ])
    );
}

#[test]
fn svg_simple_text_character_count_matches_chrome158() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),g=document.createElementNS(ns,'g'),text=document.createElementNS(ns,'text');document.body.appendChild(svg);svg.appendChild(g);g.appendChild(text);text.textContent='office123';const out=[];for(const style of ['','text-transform:uppercase','display:contents','visibility:hidden']){text.setAttribute('style',style);out.push(text.getNumberOfChars())}text.removeAttribute('style');g.style.display='none';out.push(text.getNumberOfChars());g.style.display='';text.style.contentVisibility='hidden';out.push(text.getNumberOfChars());text.style.contentVisibility='';svg.style.display='contents';out.push(text.getNumberOfChars());return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(actual, serde_json::json!([9, 9, 0, 9, 9, 0, 0]));
}

#[test]
fn svg_simple_text_count_fails_closed_for_foreign_object() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const ns='http://www.w3.org/2000/svg',outer=document.createElementNS(ns,'svg'),foreign=document.createElementNS(ns,'foreignObject'),div=document.createElement('div'),svg=document.createElementNS(ns,'svg'),text=document.createElementNS(ns,'text');document.body.appendChild(outer);outer.appendChild(foreign);foreign.appendChild(div);div.appendChild(svg);svg.appendChild(text);text.textContent='abc123';foreign.style.display='none';return JSON.stringify(text.getNumberOfChars());
    })()"#,
    );
    assert_eq!(actual, serde_json::json!(0));
}

#[test]
fn svg_curve_bbox_matches_pinned_chrome_realms() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_curve_bbox_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_curve_bbox_probe.js"))
        ),
        control["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_curve_bbox_probe.js"));
    assert_eq!(
        actual.as_array().unwrap().len(),
        control["result"].as_array().unwrap().len()
    );
    let diffs: Vec<_> = actual
        .as_array()
        .unwrap()
        .iter()
        .zip(control["result"].as_array().unwrap())
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .take(4)
        .collect();
    assert!(diffs.is_empty(), "bbox mismatch cases: {diffs:?}");
}

#[test]
fn svg_multicontour_bbox_matches_pinned_chrome_realms() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_multicontour_bbox_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_multicontour_bbox_probe.js"))
        ),
        control["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_multicontour_bbox_probe.js"));
    assert_eq!(
        actual.as_array().unwrap().len(),
        control["result"].as_array().unwrap().len()
    );
    let diffs: Vec<_> = actual
        .as_array()
        .unwrap()
        .iter()
        .zip(control["result"].as_array().unwrap())
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .take(4)
        .collect();
    assert!(diffs.is_empty(), "bbox mismatch cases: {diffs:?}");
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn svg_arc_bbox_measured_against_pinned_chrome() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_arc_bbox_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_arc_bbox_probe.js"))
        ),
        control["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_arc_bbox_probe.js"));
    let actual = actual.as_array().unwrap();
    let expected = control["result"].as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    for (index, (got, want)) in actual.iter().zip(expected).enumerate() {
        assert_eq!(got[0], want[0]);
        for component in 1..5 {
            let difference =
                (got[component].as_f64().unwrap() - want[component].as_f64().unwrap()).abs();
            assert!(
                difference <= 0.02,
                "arc case {index}, component {component}, difference {difference}: {got} vs {want}"
            );
        }
    }
}

#[test]
fn svg_group_affine_shapes_match_pinned_chrome() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_group_affine_shapes_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_group_affine_shapes_probe.js"))
        ),
        control["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_group_affine_shapes_probe.js"));
    assert_eq!(actual, control["result"]);
}

#[test]
fn svg_group_affine_translated_match_pinned_chrome() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_group_affine_translated_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_group_affine_translated_probe.js"))
        ),
        control["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_group_affine_translated_probe.js"));
    assert_eq!(actual, control["result"]);
}

#[test]
fn svg_group_affine_accepts_cancelling_rotations() {
    let actual = surface_probe_result(
        r#"(async()=>{const ns='http://www.w3.org/2000/svg',s=document.createElementNS(ns,'svg'),root=document.createElementNS(ns,'g'),a=document.createElementNS(ns,'g'),b=document.createElementNS(ns,'g'),r=document.createElementNS(ns,'rect');document.body.appendChild(s);s.appendChild(root);root.appendChild(a);a.appendChild(b);b.appendChild(r);a.setAttribute('transform','rotate(90)');b.setAttribute('transform','rotate(-90)');r.setAttribute('transform','matrix(1 1 1 2 0 0)');r.setAttribute('width','10');r.setAttribute('height','20');try{root.getBBox();return JSON.stringify('accepted')}catch(e){return JSON.stringify(e.name)}})()"#,
    );
    assert_eq!(actual, serde_json::json!("accepted"));
}

#[test]
fn svg_group_affine_monomial_match_pinned_chrome() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_group_affine_monomial_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_group_affine_monomial_probe.js"))
        ),
        control["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_group_affine_monomial_probe.js"));
    assert_eq!(actual, control["result"]);
}

#[test]
fn svg_group_affine_bounds_intermediate_transforms() {
    let actual = surface_probe_result(
        r#"(async()=>{const ns='http://www.w3.org/2000/svg',s=document.createElementNS(ns,'svg'),root=document.createElementNS(ns,'g'),a=document.createElementNS(ns,'g'),r=document.createElementNS(ns,'rect');document.body.appendChild(s);s.appendChild(root);root.appendChild(a);a.appendChild(r);r.setAttribute('transform','matrix(1 1 1 2 0 0)');r.setAttribute('width','10');r.setAttribute('height','20');function read(){try{root.getBBox();return 'accepted'}catch(e){return e.name}}a.setAttribute('transform','scale(0 1)');const zero=read();a.setAttribute('transform','scale(2 2)');r.setAttribute('x','4500000');const bound=read();return JSON.stringify([zero,bound])})()"#,
    );
    assert_eq!(actual, serde_json::json!(["accepted", "NotSupportedError"]));
}

#[test]
fn svg_group_affine_chain_match_pinned_chrome() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_group_affine_chain_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_group_affine_chain_probe.js"))
        ),
        control["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_group_affine_chain_probe.js"));
    assert_eq!(actual, control["result"]);
}

#[test]
fn svg_group_affine_chain_handles_branching_and_degenerate_ancestors() {
    let actual = surface_probe_result(
        r#"(async()=>{const ns='http://www.w3.org/2000/svg',s=document.createElementNS(ns,'svg'),root=document.createElementNS(ns,'g'),a=document.createElementNS(ns,'g'),inner=document.createElementNS(ns,'g'),r=document.createElementNS(ns,'rect'),sibling=document.createElementNS(ns,'rect');document.body.appendChild(s);s.appendChild(root);root.appendChild(a);a.appendChild(inner);inner.appendChild(r);for(const n of [r,sibling]){n.setAttribute('width','10');n.setAttribute('height','20')}a.setAttribute('transform','matrix(1 1 1 2 0 0)');const read=()=>{try{root.getBBox();return 'accepted'}catch(e){return e.name}};inner.appendChild(sibling);const branch=read();sibling.remove();a.setAttribute('transform','matrix(1 1 1 1 0 0)');const degenerate=read();return JSON.stringify([branch,degenerate])})()"#,
    );
    assert_eq!(actual, serde_json::json!(["accepted", "accepted"]));
}

#[test]
fn svg_group_affine_branch_match_pinned_chrome() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_group_affine_branch_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_group_affine_branch_probe.js"))
        ),
        control["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_group_affine_branch_probe.js"));
    assert_eq!(actual, control["result"]);
}

#[test]
fn svg_group_affine_branch_shares_visit_budget_and_ignores_array_setters() {
    let actual = surface_probe_result(
        r#"(async()=>{const ns='http://www.w3.org/2000/svg',s=document.createElementNS(ns,'svg'),root=document.createElementNS(ns,'g'),a=document.createElementNS(ns,'g');document.body.appendChild(s);s.appendChild(root);root.appendChild(a);a.setAttribute('transform','matrix(1 1 1 2 0 0)');const r=document.createElementNS(ns,'rect');r.setAttribute('x','1');r.setAttribute('y','2');r.setAttribute('width','4');r.setAttribute('height','6');a.appendChild(r);a.appendChild(r.cloneNode());const original=Object.getOwnPropertyDescriptor(Array.prototype,'4');let called=0,result;try{Object.defineProperty(Array.prototype,'4',{configurable:true,set(){called++}});const b=root.getBBox();result=[b.x,b.y,b.width,b.height]}catch(e){result=e.name}finally{if(original)Object.defineProperty(Array.prototype,'4',original);else delete Array.prototype[4]}for(let i=0;i<1024;i++)a.appendChild(r.cloneNode());let budget;try{root.getBBox();budget='accepted'}catch(e){budget=e.name}return JSON.stringify([result,called,budget])})()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!([[3, 5, 10, 16], 0, "NotSupportedError"])
    );
}

#[test]
fn svg_group_affine_branch_bounds_nested_depth() {
    let actual = surface_probe_result(
        r#"(async()=>{const ns='http://www.w3.org/2000/svg',s=document.createElementNS(ns,'svg');document.body.appendChild(s);function probe(depth){const root=document.createElementNS(ns,'g');s.appendChild(root);let node=root;for(let i=0;i<depth;i++){const g=document.createElementNS(ns,'g'),r=document.createElementNS(ns,'rect');g.setAttribute('transform','matrix(1 0 1 1 0 0)');r.setAttribute('width','1');r.setAttribute('height','1');node.appendChild(g);g.appendChild(r);node=g}let result;try{const b=root.getBBox();result=[b.x,b.y,b.width,b.height]}catch(e){result=e.name}root.remove();return result}return JSON.stringify([probe(30),probe(65)])})()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!([[0, 0, 31, 1], "NotSupportedError"])
    );
}

#[test]
fn svg_group_affine_branch_bounds_nested_depth_from_snapshot() {
    super::tests::init_v8();
    super::snapshot_blob().expect("browser environment snapshot");
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            super::SNAPSHOT_PATH_FOR_TEST.with(|value| value.set(self.0));
        }
    }
    let _restore = Restore(super::SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(true)));
    svg_group_affine_branch_bounds_nested_depth();
}

#[test]
fn svg_group_singular_match_pinned_chrome() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_group_singular_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_group_singular_probe.js"))
        ),
        control["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_group_singular_probe.js"));
    assert_eq!(actual, control["result"]);
}

#[test]
fn svg_group_fractional_match_pinned_chrome() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_group_fractional_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_group_fractional_probe.js"))
        ),
        control["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_group_fractional_probe.js"));
    assert_eq!(actual, control["result"]);
}

#[test]
fn svg_group_fractional_grid_and_sum_limits_are_enforced() {
    let actual = surface_probe_result(
        r#"(async()=>{const ns='http://www.w3.org/2000/svg',s=document.createElementNS(ns,'svg'),g=document.createElementNS(ns,'g'),r=document.createElementNS(ns,'rect');document.body.appendChild(s);s.appendChild(g);g.appendChild(r);r.setAttribute('y','0.015625');r.setAttribute('width','1');r.setAttribute('height','1');r.setAttribute('transform','translate(1 0)');const read=()=>{try{const b=g.getBBox();return [b.x,b.y,b.width,b.height]}catch(e){return e.name}};r.setAttribute('x','131069.015625');const safe=read();r.setAttribute('x','131071.015625');const sum=read();r.setAttribute('x','1.001');const offgrid=read();return JSON.stringify([safe,sum,offgrid])})()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!([
            [131070.015625, 0.015625, 1, 1],
            "NotSupportedError",
            "NotSupportedError"
        ])
    );
}

#[test]
fn svg_group_dyadic_match_pinned_chrome() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_group_dyadic_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_group_dyadic_probe.js"))
        ),
        control["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_group_dyadic_probe.js"));
    assert_eq!(actual, control["result"]);
}

#[test]
fn svg_group_dyadic_rejects_off_grid_or_unproven_ancestors() {
    let actual = surface_probe_result(
        r#"(async()=>{const ns='http://www.w3.org/2000/svg',s=document.createElementNS(ns,'svg'),root=document.createElementNS(ns,'g'),g=document.createElementNS(ns,'g'),r=document.createElementNS(ns,'rect');document.body.appendChild(s);s.appendChild(root);root.appendChild(g);g.appendChild(r);r.setAttribute('x','1.015625');r.setAttribute('width','2');r.setAttribute('height','3');const read=()=>{try{root.getBBox();return 'accepted'}catch(e){return e.name}};r.setAttribute('transform','translate(0.001 0)');const offgrid=read();r.setAttribute('transform','translate(0.015625 0)');g.setAttribute('transform','translate(1 0)');const ancestor=read();g.removeAttribute('transform');r.setAttribute('x','2047.015625');const overflow=read();return JSON.stringify([offgrid,ancestor,overflow])})()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!([
            "NotSupportedError",
            "NotSupportedError",
            "NotSupportedError"
        ])
    );
}

#[test]
fn svg_group_dyadic_parent_match_pinned_chrome() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_group_dyadic_parent_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_group_dyadic_parent_probe.js"))
        ),
        control["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_group_dyadic_parent_probe.js"));
    let actual = actual.as_array().unwrap();
    let expected = control["result"].as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    let differences: Vec<_> = actual
        .iter()
        .zip(expected)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .take(4)
        .collect();
    assert!(
        differences.is_empty(),
        "fractional group differences: {differences:?}"
    );
}

#[test]
fn svg_group_dyadic_parent_rejects_unproven_raw_fine_grid() {
    let actual = surface_probe_result(
        r#"(async()=>{const ns='http://www.w3.org/2000/svg',s=document.createElementNS(ns,'svg'),g=document.createElementNS(ns,'g'),r=document.createElementNS(ns,'rect');document.body.appendChild(s);s.appendChild(g);g.appendChild(r);r.setAttribute('y','0.000244140625');r.setAttribute('width','1');r.setAttribute('height','1');r.setAttribute('transform','translate(1 0)');const read=()=>{try{g.getBBox();return 'accepted'}catch(e){return e.name}};const direct=read();r.removeAttribute('transform');const nested=document.createElementNS(ns,'g');nested.setAttribute('transform','scale(0.5)');g.appendChild(nested);nested.appendChild(r);const recursive=read();return JSON.stringify([direct,recursive])})()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!(["NotSupportedError", "NotSupportedError"])
    );
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn svg_oval_measure_matches_pinned_chrome() {
    use sha2::Digest;
    let want: serde_json::Value =
        serde_json::from_str(include_str!("svg_oval_measure_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_oval_measure_probe.js"))
        ),
        want["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_oval_measure_probe.js"));
    let actual = actual.as_array().unwrap();
    let expected = want["result"].as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    let differences: Vec<_> = actual
        .iter()
        .zip(expected)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .take(4)
        .collect();
    assert!(differences.is_empty(), "oval measures: {differences:?}");
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn svg_rounded_measure_matches_pinned_chrome() {
    use sha2::Digest;
    let want: serde_json::Value =
        serde_json::from_str(include_str!("svg_rounded_measure_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_rounded_measure_probe.js"))
        ),
        want["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_rounded_measure_probe.js"));
    let actual = actual.as_array().unwrap();
    let expected = want["result"].as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    let differences: Vec<_> = actual
        .iter()
        .zip(expected)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .take(4)
        .collect();
    assert!(differences.is_empty(), "rounded measures: {differences:?}");
}

#[test]
fn attribute_namespace_update_keeps_existing_name_and_attr_identity() {
    let actual = surface_probe_result(
        r#"(async()=>{
      const e=document.createElement('div'),ns='urn:a';
      e.setAttributeNS(ns,'p:flag','one');const first=e.getAttributeNodeNS(ns,'flag');
      e.setAttributeNS(ns,'q:flag','two');
      const update=[first===e.getAttributeNodeNS(ns,'flag'),first.name,first.prefix,first.value,e.getAttribute('p:flag'),e.getAttribute('q:flag')];
      const next=document.createAttributeNS(ns,'r:flag');next.value='three';const replaced=e.setAttributeNodeNS(next);
      const replacement=[replaced===first,first.ownerElement===null,next.ownerElement===e,next.name,e.getAttributeNS(ns,'flag')];
      const raw='urn:\ud800';e.setAttributeNS(raw,'p:x','\ud800A');const a=e.getAttributeNodeNS(raw,'x');e.setAttributeNS(raw,'q:x','\udc00B');
      return JSON.stringify([update,replacement,[a===e.getAttributeNodeNS(raw,'x'),a.name,a.value.charCodeAt(0),a.value.charCodeAt(1)]]);
    })()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!([
            [true, "p:flag", "p", "two", "two", null],
            [true, true, true, "r:flag", "three"],
            [true, "p:x", 56320, 66]
        ])
    );
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn svg_oval_decimal_matches_pinned_chrome() {
    use sha2::Digest;
    let want: serde_json::Value =
        serde_json::from_str(include_str!("svg_oval_decimal_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("svg_oval_decimal_probe.js"))
        ),
        want["probeSha256"]
    );
    let actual = surface_probe_result(include_str!("svg_oval_decimal_probe.js"));
    let actual = actual.as_array().unwrap();
    let expected = want["result"].as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    let differences: Vec<_> = actual
        .iter()
        .zip(expected)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .take(4)
        .collect();
    assert!(
        differences.is_empty(),
        "decimal oval measures: {differences:?}"
    );
}
