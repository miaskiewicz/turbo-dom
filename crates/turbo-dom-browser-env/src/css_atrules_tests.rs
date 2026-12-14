//! CSS at-rule CSSOM interfaces (gap/cssom-atrules): CSSKeyframesRule (+ CSSKeyframeRule),
//! CSSFontFaceRule, CSSPageRule (+ CSSMarginRule), CSSCounterStyleRule, CSSPropertyRule and
//! CSSNamespaceRule. The committed probe (`css_atrules_probe.js`) parses a stylesheet holding
//! every at-rule and reads each rule's constructor, prototype chain, type, cssText, attributes,
//! the CSSKeyframesRule child list and its appendRule / deleteRule / findRule methods. The control
//! (`css_atrules_chrome158.json`) is its result in branded Chrome 158.0.8127.108, captured on the
//! binding's default empty document (`scripts/css-atrules-chrome-control.mjs`).

use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;

fn evaluate(probe: &str) -> serde_json::Value {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
    );
    let source = format!("JSON.stringify({})", probe.trim().trim_end_matches(';'));
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, &source).unwrap();
    let actual = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("at-rule probe failed: {}", thrown(scope.exception(), scope)));
    let actual = actual.to_rust_string_lossy(scope);
    branch_coverage::save(scope);
    reset();
    serde_json::from_str(&actual).unwrap()
}

fn fixture(json: &str, probe: &str) -> serde_json::Value {
    use sha2::{Digest, Sha256};
    let expected: serde_json::Value = serde_json::from_str(json).unwrap();
    assert_eq!(expected["browser"], "Chrome/158.0.8127.108");
    assert_eq!(
        expected["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes())),
        "the committed probe is the one Chrome ran"
    );
    expected["result"].clone()
}

#[test]
fn at_rule_interfaces_match_chrome158_cssom() {
    let probe = include_str!("css_atrules_probe.js");
    let expected = fixture(include_str!("css_atrules_chrome158.json"), probe);
    let actual = evaluate(probe);
    for key in ["rules", "marginRules", "interfaces", "constants"] {
        let (expected, actual) = (
            expected[key].as_array().unwrap(),
            actual[key].as_array().unwrap(),
        );
        assert_eq!(expected.len(), actual.len(), "{key} length");
        let diverged: Vec<_> = expected
            .iter()
            .zip(actual)
            .filter(|(expected, actual)| expected != actual)
            .map(|(expected, actual)| format!("chrome {expected}\n  ours {actual}"))
            .collect();
        assert!(diverged.is_empty(), "{key}:\n{}", diverged.join("\n"));
    }
    assert_eq!(actual["keyframes"], expected["keyframes"], "keyframes");
    assert_eq!(&actual, &expected);
}

#[test]
fn style_forwarding_shadow_targets_match_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("css_style_forwarding_shadow_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("css_style_forwarding_shadow_chrome158.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}

#[test]
fn atrule_forwarding_matches_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("atrule_forwarding_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("atrule_forwarding_chrome158.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}
