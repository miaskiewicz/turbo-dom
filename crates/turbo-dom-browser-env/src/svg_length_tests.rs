use super::*;
use sha2::{Digest, Sha256};

fn matches_chrome(probe: &str, control: &str) {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, probe).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| {
            panic!(
                "{}",
                crate::browser_env::crate_surface::harness_tests::thrown(scope.exception(), scope)
            )
        });
    let actual: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    let control: serde_json::Value = serde_json::from_str(control).unwrap();
    assert_eq!(control["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(control["realmsVerified"].as_array().unwrap().len(), 3);
    assert_eq!(actual, control["result"]);
    branch_coverage::save(scope);
    reset();
}

#[test]
fn reflected_physical_lengths_match_chrome158() {
    matches_chrome(
        include_str!("svg_length_probe.js"),
        include_str!("svg_length_chrome158.json"),
    );
}

#[test]
fn animated_length_brands_adoption_and_poison_match_chrome158() {
    matches_chrome(
        include_str!("svg_length_edges_probe.js"),
        include_str!("svg_length_edges_chrome158.json"),
    );
}

#[test]
fn invalid_relative_and_readonly_lengths_match_chrome158() {
    matches_chrome(
        include_str!("svg_length_extra_probe.js"),
        include_str!("svg_length_extra_chrome158.json"),
    );
}

#[test]
fn borrowed_cross_realm_length_members_match_chrome158() {
    matches_chrome(
        include_str!("svg_length_realms_probe.js"),
        include_str!("svg_length_realms_chrome158.json"),
    );
}

#[test]
fn private_creation_factory_keeps_identity_and_fails_closed_when_missing() {
    tests::init_v8();
    crate_surface::EXPOSE_TEST_NAMESPACE.with(|flag| flag.set(true));
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html(scope, "<!doctype html><body></body>");
    let code = r#"(() => {
      const factory = __testNs.svgLengthFactory;
      const first = document.createElementNS('http://www.w3.org/2000/svg', 'rect');
      if (factory(first, 'width') !== factory(first, 'width')) throw new Error('factory identity');
      const descriptor = Object.getOwnPropertyDescriptor(__testNs, 'svgLengthFactory');
      delete __testNs.svgLengthFactory;
      let error;
      try { document.createElementNS('http://www.w3.org/2000/svg', 'rect').width; }
      catch (e) { error = e.name; }
      finally { Object.defineProperty(__testNs, 'svgLengthFactory', descriptor); }
      return error === 'TypeError';
    })()"#;
    let source = v8::String::new(scope, code).unwrap();
    assert!(v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    branch_coverage::save(scope);
    reset();
}

#[test]
fn svg_length_grammar_matches_chrome158() {
    matches_chrome(
        include_str!("svg_length_grammar_probe.js"),
        include_str!("svg_length_grammar_chrome158.json"),
    );
}
