use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;
use sha2::{Digest, Sha256};

fn probe_result(scope: &mut v8::PinScope) -> serde_json::Value {
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, include_str!("key_order_probe.js")).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap()
}

fn listed(value: &serde_json::Value) -> Vec<&str> {
    value
        .as_array()
        .map(|items| items.iter().filter_map(|item| item.as_str()).collect())
        .unwrap_or_default()
}

/// Every interface present in both realms lists its shared keys in Chrome's order, on the
/// interface object and the prototype, with Chrome's non-configurable constants.
fn mismatches(actual: &serde_json::Value, chrome: &serde_json::Value) -> (usize, Vec<String>) {
    let mut compared = 0;
    let mut failures = Vec::new();
    for (name, ours) in actual.as_object().unwrap() {
        let Some(theirs) = chrome.get(name) else {
            continue;
        };
        compared += 1;
        for part in ["interface", "prototype"] {
            let mine = listed(&ours[part]["keys"]);
            let expected = listed(&theirs[part]["keys"]);
            let shared: Vec<&str> = mine
                .iter()
                .copied()
                .filter(|key| expected.contains(key))
                .collect();
            let ordered: Vec<&str> = expected
                .iter()
                .copied()
                .filter(|key| mine.contains(key))
                .collect();
            if shared != ordered {
                failures.push(format!(
                    "{name}.{part} order\n  binding: {shared:?}\n  chrome:  {ordered:?}"
                ));
            }
            let fixed = |entry: &serde_json::Value| -> Vec<String> {
                listed(&entry[part]["fixed"])
                    .into_iter()
                    .filter(|key| mine.contains(key) && expected.contains(key))
                    .map(str::to_owned)
                    .collect()
            };
            if fixed(ours) != fixed(theirs) {
                failures.push(format!(
                    "{name}.{part} non-configurable\n  binding: {:?}\n  chrome:  {:?}",
                    fixed(ours),
                    fixed(theirs)
                ));
            }
        }
    }
    (compared, failures)
}

#[test]
fn mismatches_report_order_and_constant_differences_of_shared_interfaces() {
    let chrome = serde_json::json!({
        "A": {"interface": {"keys": ["x", "y"], "fixed": ["x"]}, "prototype": {"keys": ["p", "q"]}},
        "B": {"interface": {"keys": []}, "prototype": {"keys": []}},
    });
    let actual = serde_json::json!({
        "A": {"interface": {"keys": ["y", "x", "only"], "fixed": []}, "prototype": {"keys": ["p", "q"]}},
        "Missing": {"interface": {"keys": ["z"]}, "prototype": {"keys": []}},
    });
    assert_eq!(
        mismatches(&actual, &chrome),
        (
            1,
            vec![
                "A.interface order\n  binding: [\"y\", \"x\"]\n  chrome:  [\"x\", \"y\"]"
                    .to_owned(),
                "A.interface non-configurable\n  binding: []\n  chrome:  [\"x\"]".to_owned(),
            ]
        )
    );
    assert_eq!(mismatches(&chrome, &chrome), (2, Vec::new()));
}

#[test]
fn interface_key_order_matches_chrome156_control() {
    super::tests::init_v8();
    let control: serde_json::Value =
        serde_json::from_str(include_str!("key_order_chrome156.json")).unwrap();
    assert_eq!(control["browser"], "Chrome/156.0.8078.47");
    assert_eq!(control["v8"], "15.6.75.19");
    assert_eq!(control["errors"], serde_json::json!([]));
    assert_eq!(
        control["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_str!("key_order_probe.js").as_bytes())
        )
    );
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
    );
    let actual = probe_result(scope);
    let (compared, failures) = mismatches(&actual, &control["result"]);
    assert!(compared >= 130, "only {compared} shared interfaces");
    // Blink: attributes, constants, operations, then `constructor` and the symbols.
    let node = listed(&actual["Node"]["prototype"]["keys"]);
    assert_eq!(
        (node[0], node[node.len() - 2], node[node.len() - 1]),
        ("nodeType", "constructor", "Symbol(Symbol.toStringTag)")
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    reset();
}

/// A deferred install keeps definition order (constants configurable) until the embedder
/// finishes it; finishing arranges and freezes exactly as an undeferred install.
#[test]
fn deferred_key_order_finishes_like_an_install() {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    key_order::defer(scope);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
    );
    let before = probe_result(scope);
    assert_eq!(before["Node"]["prototype"]["keys"][0], "constructor");
    assert!(before["Node"]["prototype"].get("fixed").is_none());
    key_order::finish(scope);
    let after = probe_result(scope);
    let control: serde_json::Value =
        serde_json::from_str(include_str!("key_order_chrome156.json")).unwrap();
    let (_, failures) = mismatches(&after, &control["result"]);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    reset();
}

/// Keys Chrome lacks travel with the key they follow; an in-order prefix stays put and a
/// constant to freeze always moves; symbols are planned after strings.
#[test]
fn plan_moves_only_the_out_of_order_suffix() {
    let labels = |names: &[&str]| -> Vec<(String, bool)> {
        names
            .iter()
            .map(|name| (name.to_string(), name.starts_with("Symbol(")))
            .collect()
    };
    let strings = |names: &[&str]| -> Vec<String> { names.iter().map(|n| n.to_string()).collect() };
    let order = strings(&["a", "b", "C", "c", "Symbol(Symbol.toStringTag)"]);
    // current: c x a b Symbol(...) → final a b c x Symbol(...)
    let current = labels(&["c", "x", "a", "b", "Symbol(Symbol.toStringTag)"]);
    assert_eq!(key_order::plan(&current, &order, &[]), vec![0, 1]);
    // An extra before every known key stays first.
    let current = labels(&["x", "a", "b", "c"]);
    assert_eq!(key_order::plan(&current, &order, &[]), Vec::<usize>::new());
    // The constant C must be re-added frozen, so it and everything after it move.
    let current = labels(&["a", "b", "C", "c"]);
    assert_eq!(
        key_order::plan(&current, &order, &strings(&["C"])),
        vec![2, 3]
    );
}

/// A termination requested while the step runs reaches the guest code that follows.
#[test]
fn termination_during_key_order_is_not_lost() {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    key_order::defer(scope);
    install_independent_html(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
    );
    scope.terminate_execution();
    key_order::finish(scope);
    v8::tc_scope!(let scope, scope);
    let code = v8::String::new(scope, "'guest ran'").unwrap();
    let ran = v8::Script::compile(scope, code, None).and_then(|script| script.run(scope));
    assert!(ran.is_none() && scope.has_terminated());
    scope.cancel_terminate_execution();
    reset();
}

/// turbo-dom#99: Web IDL constants installed after their interface's attributes still move
/// into Chrome's order: `HTMLTrackElement`'s NONE / LOADING / LOADED / ERROR are created
/// configurable, so a realm whose attributes land after them (turbo-surf's child frames) is
/// arranged like Chrome 156 and the constants end frozen.
#[test]
fn deferred_key_order_moves_track_constants_like_chrome156() {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    key_order::defer(scope);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
    );
    // Re-add the attributes after the constants, as a later install step would.
    let configurable = eval(
        scope,
        "(() => { const P = HTMLTrackElement.prototype, out = [];
          for (const owner of [HTMLTrackElement, P]) out.push(['NONE','LOADING','LOADED','ERROR'].every(name => Object.getOwnPropertyDescriptor(owner, name).configurable));
          for (const key of ['kind','src','srclang','label','default','readyState','track']) { const d = Object.getOwnPropertyDescriptor(P, key); delete P[key]; Object.defineProperty(P, key, d); }
          return JSON.stringify(out); })()",
    );
    assert_eq!(configurable, "[true,true]");
    key_order::finish(scope);
    let after = probe_result(scope);
    let control: serde_json::Value =
        serde_json::from_str(include_str!("key_order_chrome156.json")).unwrap();
    let chrome = &control["result"]["HTMLTrackElement"];
    for part in ["interface", "prototype"] {
        let mine = listed(&after["HTMLTrackElement"][part]["keys"]);
        let shared: Vec<&str> = mine
            .iter()
            .copied()
            .filter(|key| listed(&chrome[part]["keys"]).contains(key))
            .collect();
        assert_eq!(shared, listed(&chrome[part]["keys"]), "{part}");
        assert_eq!(
            after["HTMLTrackElement"][part]["fixed"], chrome[part]["fixed"],
            "{part}"
        );
    }
    reset();
}

/// turbo-dom#99: a second install into an already arranged realm (turbo-surf's initial
/// about:blank child frame installs its document twice) keeps Chrome's order. html_track.js
/// re-ran over the frozen constants: it moved `src` to the end and then threw on them, and the
/// next key order could not move `src` back in front of the non-configurable constants.
#[test]
fn reinstall_into_an_arranged_realm_keeps_track_key_order_like_chrome156() {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    let control: serde_json::Value =
        serde_json::from_str(include_str!("key_order_chrome156.json")).unwrap();
    for pass in ["first install", "second install"] {
        key_order::defer(scope);
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><html><head></head><body></body></html>",
        );
        key_order::finish(scope);
        let after = probe_result(scope);
        let (compared, failures) = mismatches(&after, &control["result"]);
        assert!(compared >= 200, "{pass}: only {compared} shared interfaces");
        assert!(failures.is_empty(), "{pass}: {}", failures.join("\n"));
    }
    // The re-run kept every member working: the constants and the reflected `src`.
    assert_eq!(
        eval(
            scope,
            "(() => { const t = document.createElement('track'); t.src = 'https://x.test/a.vtt'; t.kind = 'CHAPTERS';
              return [HTMLTrackElement.LOADED, t.ERROR, t.src, t.kind, t.track.kind].join(); })()",
        ),
        "2,3,https://x.test/a.vtt,chapters,chapters"
    );
    reset();
}

fn eval(scope: &mut v8::PinScope, source: &str) -> String {
    v8::tc_scope!(let scope, scope);
    let code = v8::String::new(scope, source).unwrap();
    v8::Script::compile(scope, code, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", scope.exception().unwrap().to_rust_string_lossy(scope)))
        .to_rust_string_lossy(scope)
}

/// Page script reaches no engine shims Chrome 156 lacks (`Reflect.ownKeys` over the global, its
/// interface prototypes and common instances): `document` has no own members but
/// `location`, window functions are not constructors, and `Worker` is a plain
/// `EventTarget` subclass with no own instance state.
#[test]
fn page_reaches_no_engine_shims_chrome_lacks() {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
    );
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(
        scope,
        "JSON.stringify({
          document: Reflect.ownKeys(document).filter(k => k !== 'location').map(String),
          constructible: ['getComputedStyle', 'requestAnimationFrame', 'cancelAnimationFrame', 'matchMedia', 'scrollTo']
            .filter(n => Object.hasOwn(globalThis[n], 'prototype')),
          worker: [Reflect.ownKeys(Worker.prototype).filter(k => /EventListener|dispatchEvent/.test(String(k))).map(String),
            Object.getPrototypeOf(Worker.prototype) === EventTarget.prototype, Reflect.ownKeys(new Worker('w.js')).map(String)],
          dunder: Reflect.ownKeys(globalThis).filter(k => typeof k === 'string' && k.startsWith('__')),
        })",
    )
    .unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    assert_eq!(
        result.to_rust_string_lossy(scope),
        r#"{"document":[],"constructible":[],"worker":[[],true,[]],"dunder":[]}"#
    );
    reset();
}

/// The arrange guards skip a tampered realm without panicking, covering the defensive branches in
/// `arrange_in`/`label` that a well-formed realm never hits: a table interface global that is not a
/// function (the function-cast `continue`), a constructor with no `.prototype` (the prototype-cast
/// `continue`), and a description-less `Symbol()` own key on a processed prototype (`label`'s
/// undefined-description branch). Each is reachable only when a realm's interface globals are
/// tampered, which this test does before `finish` arranges.
#[test]
fn key_order_arrange_skips_tampered_interface_globals() {
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    key_order::defer(scope);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    // Node -> a non-function value (function-cast guard); Document -> an arrow function, which has no
    // `.prototype` (prototype-cast guard); a description-less Symbol own key on Element.prototype
    // (label's undefined-description branch).
    let tamper = v8::String::new(
        scope,
        "globalThis.Node = 5; globalThis.Document = () => {}; globalThis.Element.prototype[Symbol()] = 1;",
    )
    .unwrap();
    v8::Script::compile(scope, tamper, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    key_order::finish(scope);
    // The guards skipped the tampered interfaces without panicking; the realm survived and the
    // untampered Element constructor is intact.
    let check = v8::String::new(scope, "typeof globalThis.Element").unwrap();
    let result = v8::Script::compile(scope, check, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    assert_eq!(result.to_rust_string_lossy(scope), "function");
    reset();
}
