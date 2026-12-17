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

#[test]
fn counter_cssom_math_preserves_special_values_and_rejects_bad_tokens() {
    let actual = evaluate(
        r#"(() => {
      const sheet = new CSSStyleSheet();
      sheet.replaceSync('@counter-style tally { system: fixed; symbols: "x"; }');
      const rule = sheet.cssRules[0], out = [];
      for (const [source, expected] of [
        ['sign(0)', 'calc(0)'], ['sign(2)', 'calc(1)'],
        ['sign(NaN)', 'calc(NaN)'], ['abs(-3)', 'calc(3)'],
        ['clamp(NaN, 1, 2)', 'calc(NaN)'],
        ['min(1, NaN)', 'calc(NaN)'], ['max(NaN, 1)', 'calc(NaN)'],
        ['calc(12345)', 'calc(12345)']
      ]) {
        rule.pad = source + ' "x"';
        out.push([rule.pad, expected + ' "x"']);
      }
      rule.pad = '3 "x"';
      for (const source of ['calc([1])', 'calc({1})', 'calc(mystery(1))', 'calc(1e)', 'calc(1 + /*x*/)', 'calc(1 2)']) {
        rule.pad = source + ' "y"';
        out.push([rule.pad, '3 "x"']);
      }
      rule.pad = '4 "z"';
      out.push([rule.pad, '4 "z"']);
      return out;
    })()"#,
    );
    for pair in actual.as_array().unwrap() {
        assert_eq!(pair[0], pair[1], "{pair}");
    }
}

#[test]
fn counter_cssom_invalid_ranges_leave_last_valid_descriptor_live() {
    let actual = evaluate(
        r#"(() => {
      const sheet = new CSSStyleSheet();
      sheet.replaceSync('@counter-style tally { system: cyclic; symbols: "x"; }');
      const rule = sheet.cssRules[0], out = [];
      rule.range = 'AUTO'; out.push(rule.range);
      rule.range = '-2 5, 8 infinite'; out.push(rule.range);
      for (const input of ['bogus', '1 "x"', '"x" 2', '1 2 3', '5 2']) {
        rule.range = input; out.push(rule.range);
      }
      rule.range = 'infinite infinite'; out.push(rule.range);
      rule.prefix = '"ok"';
      for (const input of ['3', 'var(--x)', '"a" "b"', 'inherit']) rule.prefix = input;
      out.push(rule.prefix);
      return out;
    })()"#,
    );
    assert_eq!(
        actual,
        serde_json::json!([
            "auto",
            "-2 5, 8 infinite",
            "-2 5, 8 infinite",
            "-2 5, 8 infinite",
            "-2 5, 8 infinite",
            "-2 5, 8 infinite",
            "-2 5, 8 infinite",
            "infinite infinite",
            "\"ok\""
        ])
    );
}

#[test]
fn stylesheet_tree_functions_reject_lookalikes_without_losing_valid_rules() {
    let actual = evaluate(
        r#"(() => {
      const sheet = new CSSStyleSheet();
      sheet.replaceSync('a { opacity: calc(sibling-index() + sibling-other()); z-index: calc(sibling-count() + sibling-index(1)); order: calc(sibling-count() + sibling-foo); color: red } b { color: blue }');
      const [a, b] = sheet.cssRules;
      return [a.style.opacity, a.style.zIndex, a.style.order, a.style.color, b.style.color];
    })()"#,
    );
    assert_eq!(actual, serde_json::json!(["", "", "", "red", "blue"]));
}
