//! Chrome 158 observer DOM interfaces (the observers gap): ResizeObserver, IntersectionObserver
//! and their ResizeObserverEntry / ResizeObserverSize / IntersectionObserverEntry companions.
//! Before this, `new ResizeObserver(cb)` threw a ReferenceError and frameworks died at import.
//! The binding has no layout engine, so this is an HONEST FIRE-ONCE STUB (src/observers.js),
//! mirroring the JS runtime's `src/runtime/stubs.mjs`: the INTERFACE SHAPE matches Chrome 158
//! exactly, while the geometry is stubbed zeros (the embedder supplies real rects) and the
//! callback fires once on a microtask.
//!
//! Two checks:
//!   * [`observers_shape_matches_chrome158`] pins the surface (member names, lengths, descriptors,
//!     constructor arity, prototype chains) to `observers_chrome158.json`, captured from branded
//!     Chrome 158.0.8127.108 by `scripts/observers-chrome-control.mjs`, via the committed probe
//!     (`observers_probe.js`, SHA-256 pinned in the control).
//!   * [`observers_fire_once_contract`] asserts turbo-dom's own documented fire-once behaviour
//!     (one async callback, one entry, honest zero geometry) — NOT compared against Chrome, whose
//!     timing depends on a layout/compositor the binding does not have.

use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;

/// The whole interface surface the probe captures agrees with Chrome 158, field for field.
#[test]
fn observers_shape_matches_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, include_str!("observers_probe.js")).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let actual: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("observers_chrome158.json")).unwrap();
    use sha2::Digest;
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("observers_probe.js"))
        ),
        expected["probeSha256"].as_str().unwrap(),
        "the committed probe is the one Chrome ran"
    );
    assert_eq!(expected["browser"].as_str().unwrap(), "158.0.8127.108");
    // Compare field by field so a divergence names the exact member.
    let actual_map = actual.as_object().unwrap();
    let expected_map = expected["result"].as_object().unwrap();
    for (section, value) in expected_map {
        assert_eq!(actual_map.get(section), Some(value), "section {section}");
    }
    assert_eq!(&actual, &expected["result"]);
    branch_coverage::save(scope);
    reset();
}

/// turbo-dom's honest-stub contract: `observe()` schedules the callback ONCE, async, with a single
/// initial entry and never loops; `disconnect` / `unobserve` / `takeRecords` are honest no-ops;
/// every rect is zero geometry and every box size is zero (the embedder supplies real geometry).
#[test]
fn observers_fire_once_contract() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><body><div id=t></div></body>",
    );
    v8::tc_scope!(let scope, scope);
    // Set up both observers and record what the callback receives. No layout runs, so the
    // geometry is honest zeros; the callback must fire exactly once per observe.
    crate::browser_env::run_js_checked(
        scope,
        r#"
        globalThis.__obs = { ro: 0, io: 0, roSame: false, ioSame: false,
          roRect: null, roBox: null, roTag: null, ioEntry: null, ioTag: null,
          takeRecords: null };
        const el = document.getElementById('t');
        const ro = new ResizeObserver((entries, self) => {
          globalThis.__obs.ro++;
          globalThis.__obs.roSame = self === ro && entries.length === 1 && entries[0].target === el;
          const e = entries[0];
          globalThis.__obs.roRect = { ...e.contentRect, is: Object.prototype.toString.call(e.contentRect) };
          globalThis.__obs.roBox = { n: e.borderBoxSize.length, inline: e.borderBoxSize[0].inlineSize, block: e.borderBoxSize[0].blockSize,
            cb: e.contentBoxSize[0].blockSize, dp: e.devicePixelContentBoxSize[0].inlineSize };
          globalThis.__obs.roTag = e.constructor.name + '/' + e.borderBoxSize[0].constructor.name;
        });
        ro.observe(el);
        const io = new IntersectionObserver((entries, self) => {
          globalThis.__obs.io++;
          globalThis.__obs.ioSame = self === io && entries.length === 1;
          const e = entries[0];
          globalThis.__obs.ioEntry = { target: e.target === el, isIntersecting: e.isIntersecting,
            isVisible: e.isVisible, ratio: e.intersectionRatio, rootBounds: e.rootBounds, time: e.time,
            rectEmpty: e.boundingClientRect.width === 0 && e.boundingClientRect.height === 0 };
          globalThis.__obs.ioTag = e.constructor.name;
        });
        io.observe(el);
        globalThis.__obs.takeRecords = io.takeRecords();
        globalThis.__ro = ro; globalThis.__io = io; globalThis.__el = el;
        "#,
    );
    scope.perform_microtask_checkpoint();
    // Post-delivery disconnect / unobserve are honest no-ops that must not throw.
    crate::browser_env::run_js_checked(
        scope,
        r#"globalThis.__ro.unobserve(globalThis.__el); globalThis.__ro.disconnect();
           globalThis.__io.unobserve(globalThis.__el); globalThis.__io.disconnect();"#,
    );
    let read = v8::String::new(scope, "JSON.stringify(globalThis.__obs)").unwrap();
    let value = v8::Script::compile(scope, read, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let obs: serde_json::Value = serde_json::from_str(&value.to_rust_string_lossy(scope)).unwrap();

    // Fire exactly once, each.
    assert_eq!(obs["ro"], serde_json::json!(1), "ResizeObserver fires once");
    assert_eq!(
        obs["io"],
        serde_json::json!(1),
        "IntersectionObserver fires once"
    );
    assert_eq!(
        obs["roSame"],
        serde_json::json!(true),
        "RO: [entry], observer, entry.target"
    );
    assert_eq!(
        obs["ioSame"],
        serde_json::json!(true),
        "IO: [entry], observer"
    );
    // Honest zero geometry.
    assert_eq!(obs["roRect"]["width"], serde_json::json!(0));
    assert_eq!(obs["roRect"]["height"], serde_json::json!(0));
    assert_eq!(obs["roBox"]["n"], serde_json::json!(1));
    assert_eq!(obs["roBox"]["inline"], serde_json::json!(0));
    assert_eq!(obs["roBox"]["block"], serde_json::json!(0));
    assert_eq!(obs["roBox"]["dp"], serde_json::json!(0));
    assert_eq!(
        obs["roTag"],
        serde_json::json!("ResizeObserverEntry/ResizeObserverSize")
    );
    assert_eq!(obs["ioEntry"]["target"], serde_json::json!(true));
    assert_eq!(obs["ioEntry"]["isIntersecting"], serde_json::json!(true));
    assert_eq!(obs["ioEntry"]["isVisible"], serde_json::json!(false));
    assert_eq!(obs["ioEntry"]["ratio"], serde_json::json!(1));
    assert_eq!(obs["ioEntry"]["rootBounds"], serde_json::Value::Null);
    assert_eq!(obs["ioEntry"]["time"], serde_json::json!(0));
    assert_eq!(obs["ioEntry"]["rectEmpty"], serde_json::json!(true));
    assert_eq!(obs["ioTag"], serde_json::json!("IntersectionObserverEntry"));
    // takeRecords is an honest empty list (records arrive through the callback).
    assert_eq!(obs["takeRecords"], serde_json::json!([]));
    branch_coverage::save(scope);
    reset();
}

/// B3: the pending fire-once delivery is cancellable. disconnect() before the microtask runs
/// drops every pending callback, and unobserve(target) drops that target's — so a component that
/// observes then synchronously disconnects (or unobserves) gets NO callback, like Chrome.
#[test]
fn observers_disconnect_cancels_pending_callback() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><body><div id=a></div><div id=b></div></body>",
    );
    v8::tc_scope!(let scope, scope);
    crate::browser_env::run_js_checked(
        scope,
        r#"
        globalThis.__c = { roDisc: 0, ioDisc: 0, roUnobs: 0, ioReobserved: 0 };
        const a = document.getElementById('a'), b = document.getElementById('b');
        // observe then disconnect synchronously → no delivery.
        const ro = new ResizeObserver(() => { globalThis.__c.roDisc++; });
        ro.observe(a); ro.disconnect();
        const io = new IntersectionObserver(() => { globalThis.__c.ioDisc++; });
        io.observe(a); io.disconnect();
        // observe two, unobserve one synchronously → only the other fires.
        const ro2 = new ResizeObserver((entries) => { if (entries[0].target === a) globalThis.__c.roUnobs++; });
        ro2.observe(a); ro2.observe(b); ro2.unobserve(a);
        // re-observing after disconnect still schedules a fresh delivery.
        const io2 = new IntersectionObserver(() => { globalThis.__c.ioReobserved++; });
        io2.observe(a); io2.disconnect(); io2.observe(b);
        "#,
    );
    scope.perform_microtask_checkpoint();
    let read = v8::String::new(scope, "JSON.stringify(globalThis.__c)").unwrap();
    let value = v8::Script::compile(scope, read, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let c: serde_json::Value = serde_json::from_str(&value.to_rust_string_lossy(scope)).unwrap();
    assert_eq!(
        c["roDisc"],
        serde_json::json!(0),
        "disconnect cancels the RO callback"
    );
    assert_eq!(
        c["ioDisc"],
        serde_json::json!(0),
        "disconnect cancels the IO callback"
    );
    assert_eq!(
        c["roUnobs"],
        serde_json::json!(0),
        "unobserve(a) drops a's pending callback"
    );
    assert_eq!(
        c["ioReobserved"],
        serde_json::json!(1),
        "re-observe after disconnect schedules a fresh delivery"
    );
    branch_coverage::save(scope);
    reset();
}

/// B1: option parsing captures its intrinsics at install, so a page that replaces
/// String.prototype.split, Array.prototype.slice or Array.isArray BEFORE constructing an
/// IntersectionObserver with options cannot corrupt rootMargin / thresholds, nor observe the
/// parse (the margin is hand-parsed, the thresholds iterate by index).
#[test]
fn intersection_observer_options_survive_patched_builtins() {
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
        globalThis.__hits = [];
        const record = (n) => () => { globalThis.__hits.push(n); throw new Error('patched ' + n); };
        String.prototype.split = record('String.split');
        String.prototype.trim = record('String.trim');
        Array.prototype.slice = record('Array.slice');
        Array.isArray = record('Array.isArray');
        // RegExp @@split (reached by a `str.split(/\s+/)`) would also be a patchable path.
        RegExp.prototype[Symbol.split] = record('RegExp.@@split');
        const io = new IntersectionObserver(() => {}, { rootMargin: '10px 5px', threshold: [1, 0, 0.5] });
        // Read thresholds without the patched slice (a plain index loop).
        const t = io.thresholds, arr = [];
        for (let i = 0; i < t.length; i++) arr[i] = t[i];
        globalThis.__opts = { rootMargin: io.rootMargin, thresholds: arr };
        "#,
    );
    let read = v8::String::new(
        scope,
        "JSON.stringify({ opts: globalThis.__opts, hits: globalThis.__hits })",
    )
    .unwrap();
    let value = v8::Script::compile(scope, read, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let out: serde_json::Value = serde_json::from_str(&value.to_rust_string_lossy(scope)).unwrap();
    // The option parse neither used nor was corrupted by any patched builtin.
    assert_eq!(
        out["hits"],
        serde_json::json!([]),
        "no patched builtin was reached"
    );
    assert_eq!(
        out["opts"]["rootMargin"],
        serde_json::json!("10px 5px 10px 5px"),
        "rootMargin expanded correctly under patched builtins"
    );
    assert_eq!(
        out["opts"]["thresholds"],
        serde_json::json!([0, 0.5, 1]),
        "thresholds parsed and sorted under patched builtins"
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn intersection_observer_margin_saturates_like_chrome158() {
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
      const pairs = [
        ['1e999px', '2147483647px'], ['-1e999px', '-2147483648px'],
        ['1e999in', '2147483647px'], ['1e-999px', '0px'],
        ['16777217px', '16777216px'], ['2147483600px', '2147483647px'],
        ['1e999%', '3.40282e+38%'], ['-1e999%', '-3.40282e+38%'],
        ['1.123456789%', '1.12346%'], ['1e-7%', '1.00000e-7%'],
        ['0.000001%', '0.000001%'], ['1e2px', '100px']
      ];
      for (const [input, expected] of pairs) {
        const io = new IntersectionObserver(() => {}, {rootMargin: input, scrollMargin: input});
        const four = [expected, expected, expected, expected].join(' ');
        if (io.rootMargin !== four || io.scrollMargin !== four) throw new Error(input);
      }
      for (const input of ['1.px', '1.%', '1e+px']) {
        let error;
        try { new IntersectionObserver(() => {}, {rootMargin: input}); } catch (e) { error = e; }
        if (!error || error.name !== 'SyntaxError') throw new Error(input);
      }
    "#,
    );
    branch_coverage::save(scope);
    reset();
}
