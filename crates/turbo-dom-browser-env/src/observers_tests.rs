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
    install_independent_html(scope, "<!doctype html><body></body>");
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
    install_independent_html(scope, "<!doctype html><body><div id=t></div></body>");
    v8::tc_scope!(let scope, scope);
    // Set up both observers and record what the callback receives. No layout runs, so the
    // geometry is honest zeros; the callback must fire exactly once per observe.
    run_js(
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
        // no-ops must not throw
        ro.unobserve(el); ro.disconnect(); io.unobserve(el); io.disconnect();
        "#,
    );
    scope.perform_microtask_checkpoint();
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
    reset();
}
