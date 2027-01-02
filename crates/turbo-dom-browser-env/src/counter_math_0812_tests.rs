//! Real CSSOM owner-context controls for counter descriptor math.
use super::*;

fn run(scope: &mut v8::PinScope, source: &str) -> String {
    let source = v8::String::new(scope, source).unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope)
}

fn install(scope: &mut v8::PinScope) {
    install_independent_html_checked(
        scope,
        "<!doctype html><style id=s>@counter-style x {system:fixed 1;symbols: a}</style>",
    );
    install_chrome158_surface(scope);
}

#[test]
fn counter_math_setters_match_original_chrome_probes_in_both_modes() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope,isolate);
    for mode in [DomConformance::Chrome158, DomConformance::Spec] {
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        set_dom_conformance(scope, mode);
        install(scope);
        for (probe, control) in [
            (
                include_str!("counter_math_0812_probe.js"),
                include_str!("../../../harness/dom-wpt/oracles/counter-math-0812-chrome158.json"),
            ),
            (
                include_str!("counter_math_context_0812_probe.js"),
                include_str!(
                    "../../../harness/dom-wpt/oracles/counter-math-context-0812-chrome158.json"
                ),
            ),
            (
                include_str!("counter_math_guards_0812_probe.js"),
                include_str!(
                    "../../../harness/dom-wpt/oracles/counter-math-guards-0812-chrome158.json"
                ),
            ),
            (
                include_str!("counter_math_descriptor_0812_probe.js"),
                include_str!(
                    "../../../harness/dom-wpt/oracles/counter-math-descriptor-0812-chrome158.json"
                ),
            ),
        ] {
            let actual: serde_json::Value = serde_json::from_str(&run(scope, probe)).unwrap();
            let control: serde_json::Value = serde_json::from_str(control).unwrap();
            let admitted = |row: &&serde_json::Value| row["depth"].as_u64().unwrap_or(0) <= 60;
            let actual = actual
                .as_array()
                .unwrap()
                .iter()
                .filter(admitted)
                .collect::<Vec<_>>();
            let expected = control["results"][0]["result"]
                .as_array()
                .unwrap()
                .iter()
                .filter(admitted)
                .collect::<Vec<_>>();
            assert!(!expected.is_empty());
            assert_eq!(actual, expected, "{mode:?}");
        }
        branch_coverage::save(scope);
    }
}

#[test]
fn counter_order_reads_native_initial_font_and_rule_creation_context() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope,isolate);
    let parent = v8::Context::new(scope, Default::default());
    {
        let scope = &mut v8::ContextScope::new(scope, parent);
        install(scope);
        assert_eq!(
            run(
                scope,
                r#"(()=>{const r=document.styleSheets[0].cssRules[0];r.range='calc(1em / 1px) 20';return r.range})()"#
            ),
            "calc(1em / 1px) 20"
        );
        assert!(set_computed_font_defaults(parent, "serif", 12.0));
    }
    let child = v8::Context::new(scope, Default::default());
    child.set_security_token(parent.get_security_token(scope));
    {
        let scope = &mut v8::ContextScope::new(scope, child);
        assert!(set_computed_font_defaults(child, "serif", 24.0));
        install(scope);
        assert_eq!(
            run(
                scope,
                r#"(()=>{const r=document.styleSheets[0].cssRules[0];r.range='calc(1em / 1px) 20';return r.range})()"#
            ),
            ""
        );
    }
    let scope = &mut v8::ContextScope::new(scope, parent);
    let key = v8::String::new(scope, "foreignWindow").unwrap();
    let foreign = child.global(scope);
    parent.global(scope).set(scope, key.into(), foreign.into());
    let value = run(
        scope,
        r#"(()=>{
      const own=document.styleSheets[0].cssRules[0],other=foreignWindow.document.styleSheets[0].cssRules[0];
      const set=Object.getOwnPropertyDescriptor(CSSCounterStyleRule.prototype,'range').set;
      if(Object.hasOwn(other,'descriptors'))throw Error('private parser leaked');
      let calls=0;globalThis.getComputedStyle=()=>{calls++;throw Error('guest style')};
      other.descriptors={set:()=>{calls++;throw Error('guest parser')}};
      set.call(own,'calc(1em / 1px) 20');
      set.call(other,'calc(1em / 1px) 20');
      return JSON.stringify([own.range,other.range,calls]);
    })()"#,
    );
    assert_eq!(value, r#"["calc(1em / 1px) 20","",0]"#);
    branch_coverage::save(scope);
    let scope = &mut v8::ContextScope::new(scope, child);
    branch_coverage::save(scope);
}
