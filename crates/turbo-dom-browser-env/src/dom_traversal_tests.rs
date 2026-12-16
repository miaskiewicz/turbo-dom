//! Chrome 158 DOM traversal surface (gap/traversal): NodeIterator, TreeWalker, NodeFilter and
//! the document.createNodeIterator / createTreeWalker factories. The committed probe
//! (`dom_traversal_probe.js`) exercises presence, descriptors, the NodeFilter constants, the
//! whatToShow / acceptNode filtering, the TreeWalker FILTER_REJECT subtree pruning vs the
//! NodeIterator REJECT==SKIP rule, the filter active flag and the NodeIterator pre-removing
//! "adjust" liveness step (both pointer-before-reference branches). The control
//! (`dom_traversal_chrome158.json`) is its result in branded Chrome 158.0.8127.108, captured on
//! about:blank with three realms agreeing.

use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;

/// The whole traversal surface the probe captures agrees with Chrome 158, field for field.
#[test]
fn dom_traversal_matches_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, include_str!("dom_traversal_probe.js")).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let actual: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("dom_traversal_chrome158.json")).unwrap();
    use sha2::Digest;
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("dom_traversal_probe.js"))
        ),
        expected["probeSha256"].as_str().unwrap(),
        "the committed probe is the one Chrome ran"
    );
    assert_eq!(expected["browser"].as_str().unwrap(), "158.0.8127.108");
    // Chrome's own cross-realm assurance (main document vs a child iframe). The binding's
    // isolated test context has no nested browsing context, so this field is not part of the
    // field-by-field comparison below; assert Chrome recorded agreement.
    assert_eq!(expected["result"]["realmsAgree"], serde_json::json!(true));
    // Compare section by section so a divergence names the exact member.
    let actual_map = actual.as_object().unwrap();
    let expected_map = expected["result"].as_object().unwrap();
    for (section, value) in expected_map {
        if section == "realmsAgree" {
            continue;
        }
        assert_eq!(actual_map.get(section), Some(value), "section {section}");
    }
    branch_coverage::save(scope);
    reset();
}

#[test]
fn treewalker_nonstandard_filter_values_match_chrome158() {
    use sha2::Digest;
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    let probe = include_str!("treewalker_filter_values_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("treewalker_filter_values_chrome158.json")).unwrap();
    assert_eq!(control["version"], "158.0.8127.88");
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes()))
    );
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, probe).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let actual = v8::json::stringify(scope, result)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&actual).unwrap(),
        control["result"]
    );
    reset();
}
