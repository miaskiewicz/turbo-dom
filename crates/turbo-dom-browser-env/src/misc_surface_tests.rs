//! Chrome 158 miscellaneous DOM surface (gap/misc): the VisualViewport interface and the
//! window's `visualViewport` (an honest stub — no layout engine, so `width` / `height` are the
//! window inner size, `scale` is 1 and every offset is 0), HTMLModElement (the `<ins>` / `<del>`
//! interface with the `cite` URL and `dateTime` string reflections) and HTMLFrameElement /
//! HTMLFrameSetElement (the legacy `<frame>` / `<frameset>`; a `<frame>` is an HTMLFrameElement,
//! NOT an HTMLIFrameElement). The committed probe (`misc_surface_probe.js`) exercises every
//! member; the control (`misc_surface_chrome158.json`) is its result in branded Chrome
//! 158.0.8127.108 (V8 15.8.62.84), captured on about:blank, a data: document and a localhost
//! HTTP document (all three realms byte-identical). Modeled on `install_element_tests.rs`.

use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;

/// The whole surface the probe captures agrees with Chrome 158, field for field.
#[test]
fn misc_surface_matches_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, include_str!("misc_surface_probe.js")).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let actual: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("misc_surface_chrome158.json")).unwrap();
    use sha2::Digest;
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("misc_surface_probe.js"))
        ),
        expected["probeSha256"].as_str().unwrap(),
        "the committed probe is the one Chrome ran"
    );
    assert_eq!(
        expected["browser"].as_str().unwrap(),
        "Chrome/158.0.8127.108"
    );
    // Compare section by section so a divergence names the exact member.
    let actual_map = actual.as_object().unwrap();
    let expected_map = expected["result"].as_object().unwrap();
    for (section, value) in expected_map {
        assert_eq!(actual_map.get(section), Some(value), "section {section}");
    }
    assert_eq!(&actual, &expected["result"]);
    branch_coverage::save(scope);
    reset();
}

/// The honest-stub contract Chrome's layout-driven visual viewport can't be pinned to: `width` /
/// `height` track the window's inner size live, `scale` stays 1 and the offsets stay 0. (In
/// Chrome `visualViewport.width` is the real viewport and `innerWidth` is [Replaceable], so they
/// are not tied; in the headless binding, with no layout engine, the viewport is the window.)
#[test]
fn visual_viewport_tracks_the_window_inner_size() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(
        scope,
        "globalThis.innerWidth = 1234; globalThis.innerHeight = 777;
         const a = [visualViewport.width, visualViewport.height, visualViewport.scale, visualViewport.offsetLeft, visualViewport.pageTop];
         globalThis.innerWidth = 320; globalThis.innerHeight = 480;
         const b = [visualViewport.width, visualViewport.height];
         JSON.stringify([a, b])",
    )
    .unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    assert_eq!(
        result.to_rust_string_lossy(scope),
        "[[1234,777,1,0,0],[320,480]]"
    );
    branch_coverage::save(scope);
    reset();
}
