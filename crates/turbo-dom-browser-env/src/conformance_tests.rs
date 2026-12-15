use super::*;

fn probe(scope: &mut v8::PinScope) -> String {
    let source = v8::String::new(scope, r#"(() => { try {
      const accepted = [], rejected = [];
      for (const target of ['\ufffd','😀','\u{effff}','A‿','ʳA','֑A.B','िA','⃣A','AⅦ','豈','ª','Aª','º','Aº']) {
        try { document.createProcessingInstruction(target, 'x'); accepted.push(target); }
        catch (error) { if (error.name !== 'InvalidCharacterError') throw error; rejected.push(target); }
      }
      const target = new EventTarget(), order = [];
      target.addEventListener('x', () => order.push('bubbling'));
      target.addEventListener('x', () => order.push('capturing'), true);
      target.dispatchEvent(new Event('x'));
      return JSON.stringify([accepted, rejected, order]);
    } catch (error) { return error.stack; }
    })()"#).unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope)
}

#[test]
fn dom_conformance_modes_are_context_local_and_survive_reinstall() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../../harness/dom-wpt/oracles/event-target-order-chrome-158.json"
    ))
    .unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    assert_eq!(
        oracle["controls"][0]["chromeObserved"]["order"],
        serde_json::json!(["bubbling", "capturing"])
    );
    assert_eq!(
        oracle["controls"][0]["standardExpected"]["order"],
        serde_json::json!(["capturing", "bubbling"])
    );
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let chrome = v8::Context::new(scope, Default::default());
    let spec = v8::Context::new(scope, Default::default());
    let chrome_expected = r#"[["ª","Aª","º","Aº"],["�","😀","󯿿","A‿","ʳA","֑A.B","िA","⃣A","AⅦ","豈"],["bubbling","capturing"]]"#;
    let spec_expected = r#"[["�","😀","󯿿","A‿","ʳA","֑A.B","िA","⃣A","AⅦ","豈"],["ª","Aª","º","Aº"],["capturing","bubbling"]]"#;
    {
        let scope = &mut v8::ContextScope::new(scope, spec);
        set_dom_conformance(scope, DomConformance::Spec);
        install_independent_html_checked(scope, "<body>");
        assert_eq!(probe(scope), spec_expected);
        install_independent_html_checked(scope, "<body>reset</body>");
        assert_eq!(probe(scope), spec_expected);
    }
    {
        let scope = &mut v8::ContextScope::new(scope, chrome);
        install_independent_html_checked(scope, "<body>");
        assert_eq!(probe(scope), chrome_expected);
    }
    {
        let scope = &mut v8::ContextScope::new(scope, spec);
        assert_eq!(probe(scope), spec_expected);
        set_dom_conformance(scope, DomConformance::Chrome158);
        assert_eq!(probe(scope), chrome_expected);
    }
    reset();
}
