use super::*;
use sha2::{Digest, Sha256};

fn matches_chrome(probe: &str, control: &str) {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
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
fn svg_matrix_arithmetic_matches_chrome158() {
    matches_chrome(
        include_str!("svg_matrix_core_probe.js"),
        include_str!("svg_matrix_core_chrome158.json"),
    );
}
#[test]
fn svg_matrix_brands_and_errors_match_chrome158() {
    matches_chrome(
        include_str!("svg_matrix_edges_probe.js"),
        include_str!("svg_matrix_edges_chrome158.json"),
    );
}
#[test]
fn svg_matrix_numeric_conversions_match_chrome158() {
    matches_chrome(
        include_str!("svg_matrix_numeric_probe.js"),
        include_str!("svg_matrix_numeric_chrome158.json"),
    );
}
#[test]
fn svg_matrix_cross_realm_matches_chrome158() {
    matches_chrome(
        include_str!("svg_matrix_realms_probe.js"),
        include_str!("svg_matrix_realms_chrome158.json"),
    );
}
#[test]
fn svg_matrix_ignores_poisoned_builtins() {
    matches_chrome(
        include_str!("svg_matrix_poison_probe.js"),
        include_str!("svg_matrix_poison_chrome158.json"),
    );
}

#[test]
fn svg_matrix_factory_fails_closed_without_owner_service() {
    tests::init_v8();
    crate_surface::EXPOSE_TEST_NAMESPACE.with(|flag| flag.set(true));
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    let code = r#"(() => {const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');const desc=Object.getOwnPropertyDescriptor(__testNs,'svgLengthFactory');delete __testNs.svgLengthFactory;let name;try{svg.createSVGMatrix()}catch(e){name=e.name}finally{Object.defineProperty(__testNs,'svgLengthFactory',desc)}return name==='TypeError'})()"#;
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
fn recovered_install_keeps_svg_matrix_and_media_constants() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
    crate::browser_env::run_js_checked(scope, "globalThis.savedMatrix=document.createElementNS('http://www.w3.org/2000/svg','svg').createSVGMatrix();");
    let foreign = v8::Context::new(scope, Default::default());
    foreign.set_security_token(context.get_security_token(scope));
    {
        let scope = &mut v8::ContextScope::new(scope, foreign);
        crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
        crate::browser_env::run_js_checked(scope, "globalThis.foreignMatrix=document.createElementNS('http://www.w3.org/2000/svg','svg').createSVGMatrix();");
    }
    let key = v8::String::new(scope, "foreign").unwrap();
    context
        .global(scope)
        .set(scope, key.into(), foreign.global(scope).into());
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
    crate::browser_env::run_js_checked(
        scope,
        r#"(() => {
      const fresh=document.createElementNS('http://www.w3.org/2000/svg','svg').createSVGMatrix();
      if (!(fresh instanceof SVGMatrix) || fresh.multiply(savedMatrix).a !== 1 || savedMatrix.multiply(fresh).a !== 1 || fresh.multiply(foreign.foreignMatrix).a !== 1 || foreign.foreignMatrix.multiply(fresh).a !== 1) throw Error('matrix recovery');
      for (const object of [HTMLMediaElement, HTMLMediaElement.prototype]) {
        const descriptor=Object.getOwnPropertyDescriptor(object,'NETWORK_EMPTY');
        if (!descriptor || descriptor.value !== 0 || descriptor.writable || descriptor.configurable || !descriptor.enumerable) throw Error('media recovery');
      }
    })();"#,
    );
    reset();
}
