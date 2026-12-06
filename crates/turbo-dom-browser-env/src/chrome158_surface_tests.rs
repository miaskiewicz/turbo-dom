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

#[test]
fn chrome158_surface_matches_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html(scope, "<!doctype html><body></body>");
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
    reset();
}
