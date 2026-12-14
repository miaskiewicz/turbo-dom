//! Chrome 158 install-element DOM interfaces (miaskiewicz/turbo-dom#600): HTMLInstallElement
//! (the `<install>` element), InstallResultEvent and the window/element `oninstallresult` and
//! install-element `onvalidationstatuschange` handlers. The committed probe
//! (`install_element_probe.js`) exercises every branch of the implementation; the control
//! (`install_element_chrome158.json`) is its result in branded Chrome 158.0.8127.107 (V8
//! 15.8.62.84), captured on about:blank (`isSecureContext` false) — the binding's default
//! document context.

use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;

/// The whole surface the probe captures agrees with Chrome 158, field for field.
#[test]
fn install_element_matches_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, include_str!("install_element_probe.js")).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let actual: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("install_element_chrome158.json")).unwrap();
    use sha2::Digest;
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("install_element_probe.js"))
        ),
        expected["probeSha256"].as_str().unwrap(),
        "the committed probe is the one Chrome ran"
    );
    assert_eq!(expected["browser"].as_str().unwrap(), "158.0.8127.107");
    // Compare field by field so a divergence names the exact member.
    let actual_map = actual.as_object().unwrap();
    let expected_map = expected["result"].as_object().unwrap();
    for (section, value) in expected_map {
        assert_eq!(actual_map.get(section), Some(value), "section {section}");
    }
    assert_eq!(&actual, &expected["result"]);
    reset();
}
