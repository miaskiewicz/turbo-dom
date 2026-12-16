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
        "../tests/fixtures/published-controls/event-target-order-chrome-158.json"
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

fn probe_records(scope: &mut v8::PinScope) -> serde_json::Value {
    evaluate_json(
        scope,
        &format!(
            "({})(globalThis)",
            include_str!("../tests/fixtures/published-controls/dom-conformance-records.js")
        ),
    )
}
fn evaluate_json(scope: &mut v8::PinScope, expression: &str) -> serde_json::Value {
    let source = v8::String::new(scope, &format!("JSON.stringify({expression})")).unwrap();
    let caught = std::pin::pin!(v8::TryCatch::new(scope));
    let scope = &mut caught.init();
    let value = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
    let value = value
        .unwrap_or_else(|| panic!("{}", scope.exception().unwrap().to_rust_string_lossy(scope)));
    serde_json::from_str(&value.to_rust_string_lossy(scope)).unwrap()
}

#[test]
fn dom_conformance_all_registered_record_families_use_pinned_results() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    for mode in [DomConformance::Chrome158, DomConformance::Spec] {
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        set_dom_conformance(scope, mode);
        install_independent_html_checked(scope, "<body>");
        let actual = probe_records(scope);
        let spec = mode == DomConformance::Spec;
        let expected = if spec {
            "standardExpected"
        } else {
            "chromeObserved"
        };
        let fixtures: [(serde_json::Value, &str, Option<&str>); 6] = [
            (
                serde_json::from_str(include_str!(
                    "../tests/fixtures/published-controls/htmlcollection-priority-chrome-158.json"
                ))
                .unwrap(),
                "collection",
                Some("namedItem"),
            ),
            (
                serde_json::from_str(include_str!(
                    "../tests/fixtures/published-controls/event-target-order-chrome-158.json"
                ))
                .unwrap(),
                "events",
                Some("order"),
            ),
            (
                serde_json::from_str(include_str!(
                    "../tests/fixtures/published-controls/pi-toggle-chrome-158.json"
                ))
                .unwrap(),
                "toggle",
                None,
            ),
            (
                serde_json::from_str(include_str!(
                    "../tests/fixtures/published-controls/pi-attribute-range-chrome-158.json"
                ))
                .unwrap(),
                "range",
                None,
            ),
            (
                serde_json::from_str(include_str!(
                    "../tests/fixtures/published-controls/pi-attribute-terminator-chrome-158.json"
                ))
                .unwrap(),
                "trailing",
                None,
            ),
            (
                serde_json::from_str(include_str!(
                    "../tests/fixtures/published-controls/pi-attribute-reparse-order-chrome-158.json"
                ))
                .unwrap(),
                "reparse",
                None,
            ),
        ];
        for (fixture, result, field) in fixtures {
            assert_eq!(fixture["chromeVersion"], "158.0.8127.88");
            let mut value = &fixture["controls"][0][expected];
            if let Some(field) = field {
                value = &value[field];
            }
            let observed = if matches!(result, "collection" | "toggle" | "range" | "trailing") {
                &actual[result][0]
            } else {
                &actual[result]
            };
            assert_eq!(observed, value, "{mode:?} {result}");
        }
        assert_eq!(actual["reparseAgain"], actual["reparse"]);
        assert_eq!(
            actual["targets"],
            serde_json::Value::Array(
                (0..14)
                    .map(|index| serde_json::Value::Bool(if index < 10 { spec } else { !spec }))
                    .collect()
            )
        );
        assert_eq!(
            actual["toggle"],
            if spec {
                serde_json::json!(["true", "true", "false", "false"])
            } else {
                serde_json::json!(["undefined", "undefined", "undefined", "undefined"])
            }
        );
        assert_eq!(actual["domError"], !spec);
        assert_eq!(actual["foreign"], serde_json::json!([!spec, true, !spec]));
        for row in actual["prefix"].as_array().unwrap() {
            assert_eq!(
                row[0],
                if spec {
                    serde_json::Value::Null
                } else {
                    serde_json::json!("replacement")
                }
            );
            assert_eq!(row[1], "id");
            assert_eq!(row[2], "p:id");
            assert_eq!(row[3], true);
            assert_eq!(row[4], true);
        }
        assert_eq!(
            actual["priority"],
            if spec {
                serde_json::json!([
                    ["read", "namespaced", 2],
                    ["set", "changed", 2],
                    ["remove", "plain", 1],
                    ["node", "urn:test", 2],
                    ["has", true, 2]
                ])
            } else {
                serde_json::json!([
                    ["read", "plain", 2],
                    ["set", "namespaced", 2],
                    ["remove", "namespaced", 1],
                    ["node", null, 2],
                    ["has", true, 2]
                ])
            }
        );
        evaluate_json(
            scope,
            r#"(() => {
          const doc = document.implementation.createDocument(null, 'root');
          globalThis.__modePI = doc.createProcessingInstruction('x', 'a="1" x="2" c="3"');
          __modePI.getAttributeNames();
          globalThis.__modeSVG = document.createElementNS('http://www.w3.org/2000/svg','svg');
          __modeSVG.setAttribute('viewBox','x'); document.body.append(__modeSVG);
          document.querySelectorAll('[viewbox]');
          return true;
        })()"#,
        );
        // Update existing cached child Trees and connected selectors as well as globals.
        set_dom_conformance(
            scope,
            if spec {
                DomConformance::Chrome158
            } else {
                DomConformance::Spec
            },
        );
        let changed = probe_records(scope);
        assert_eq!(changed["domError"], spec);
        assert_eq!(changed["foreign"], serde_json::json!([spec, true, spec]));
        let retained = evaluate_json(
            scope,
            r#"[__modePI.getAttributeNames(), __modeSVG.matches('[viewbox]'), document.querySelectorAll('[viewbox]').length]"#,
        );
        assert_eq!(
            retained,
            if spec {
                serde_json::json!([["c", "a", "x"], true, 1])
            } else {
                serde_json::json!([["a", "x", "c"], false, 0])
            }
        );
    }
    reset();
}

#[test]
fn dom_conformance_scope_includes_window_signals_ports_and_template_adoption() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/fixtures/published-controls/dom-conformance-scope-chrome158.json"
    ))
    .unwrap();
    let source =
        include_str!("../tests/fixtures/published-controls/dom-conformance-scope-probe.js")
            .trim()
            .trim_end_matches(';');
    for mode in [DomConformance::Chrome158, DomConformance::Spec] {
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        set_dom_conformance(scope, mode);
        install_independent_html_checked(scope, "<body>");
        // Supply the embedder scheduler; this probe dispatches before timers run.
        evaluate_json(scope, "(() => { globalThis.__modeTasks=[];globalThis.setTimeout=callback=>__modeTasks.push(callback);return true; })()");
        let actual = evaluate_json(scope, &format!("({source})(globalThis)"));
        assert_eq!(actual["template"], oracle["surface"]["template"]);
        for (index, row) in actual["orders"].as_array().unwrap().iter().enumerate() {
            assert_eq!(row[0], oracle["surface"]["orders"][index][0]);
            assert_eq!(
                row[1],
                if mode == DomConformance::Spec {
                    serde_json::json!(["capturing", "bubbling"])
                } else {
                    oracle["surface"]["orders"][index][1].clone()
                },
                "{mode:?} {}",
                row[0]
            );
        }
    }
    reset();
}

#[test]
fn pi_current_standard_whitespace_and_serialization_are_mode_local() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    for mode in [DomConformance::Chrome158, DomConformance::Spec] {
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        set_dom_conformance(scope, mode);
        install_independent_html_checked(scope, "<body>");
        let spec = mode == DomConformance::Spec;
        let actual = evaluate_json(
            scope,
            &format!(
                "({})(globalThis,{spec})",
                include_str!("../tests/fixtures/published-controls/pi-current-standard.js")
            ),
        );
        assert_eq!(actual, serde_json::json!(if spec { 24 } else { 20 }));
    }
}

#[test]
fn pi_cross_mode_adoption_cache_uses_target_owner() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let chrome = v8::Context::new(scope, Default::default());
    let spec = v8::Context::new(scope, Default::default());
    let spec_document = {
        let scope = &mut v8::ContextScope::new(scope, spec);
        set_dom_conformance(scope, DomConformance::Spec);
        install_independent_html_checked(scope, "<body>");
        let key = v8::String::new(scope, "document").unwrap();
        let doc = spec.global(scope).get(scope, key.into()).unwrap();
        v8::Global::new(scope, doc)
    };
    let chrome_document = {
        let scope = &mut v8::ContextScope::new(scope, chrome);
        install_independent_html_checked(scope, "<body>");
        let key = v8::String::new(scope, "document").unwrap();
        let doc = chrome.global(scope).get(scope, key.into()).unwrap();
        v8::Global::new(scope, doc)
    };
    for (context, target, label) in [
        (chrome, &spec_document, "chrome-to-spec"),
        (spec, &chrome_document, "spec-to-chrome"),
    ] {
        let scope = &mut v8::ContextScope::new(scope, context);
        let key = v8::String::new(scope, "targetDocument").unwrap();
        let value = v8::Local::new(scope, target);
        context.global(scope).set(scope, key.into(), value).unwrap();
        let actual = evaluate_json(
            scope,
            r#"(() => {
          const acceptsReplacement = doc => {try {doc.createProcessingInstruction('\ufffd','');return true;}catch(error){if(error.name!=='InvalidCharacterError')throw error;return false;}};
          const modes={source:acceptsReplacement(document),target:acceptsReplacement(targetDocument)};
          const rows=[];
          for (const op of ['adoptNode','importNode']) for(const warm of [false,true]) {
            const pi=document.createProcessingInstruction('x','a="x\ty"');
            const before=warm?pi.getAttribute('a'):null;
            const result=targetDocument[op](pi);
            rows.push({op,warm,before,data:result.data,value:result.getAttribute('a'),sourceValue:pi.getAttribute('a'),same:result===pi,owner:result.ownerDocument===targetDocument});
          }
          return {modes,rows};
        })()"#,
        );
        eprintln!("PI-CROSS-MODE {label} {actual}");
        assert_eq!(
            actual["modes"],
            serde_json::json!({"source": label == "spec-to-chrome", "target": label == "chrome-to-spec"})
        );
        let target_value = if label == "chrome-to-spec" {
            "x\ty"
        } else {
            "x y"
        };
        let source_value = if label == "spec-to-chrome" {
            "x\ty"
        } else {
            "x y"
        };
        let rows = actual["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 4);
        for row in rows {
            assert_eq!(row["value"], target_value);
            assert_eq!(row["data"], "a=\"x\ty\"");
            assert_eq!(row["owner"], true);
            let adopted = row["op"] == "adoptNode";
            assert_eq!(row["same"], adopted);
            assert_eq!(
                row["sourceValue"],
                if adopted { target_value } else { source_value }
            );
        }
        let retained = evaluate_json(
            scope,
            r#"(() => {
          const target=document.implementation.createHTMLDocument('');
          const pi=document.createProcessingInstruction('x','a="x\ty"');
          pi.setAttribute('raw','\0');
          target.adoptNode(pi);
          return {raw:pi.getAttribute('raw'),a:pi.getAttribute('a'),owner:pi.ownerDocument===target};
        })()"#,
        );
        assert_eq!(
            retained,
            serde_json::json!({"raw":"\0","a":source_value,"owner":true})
        );
    }
    reset();
}

#[test]
fn recorded_chrome_profiles_are_context_local_and_reach_real_frames() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let contexts = [
        v8::Context::new(scope, Default::default()),
        v8::Context::new(scope, Default::default()),
    ];
    for (context, mode) in [
        (contexts[0], DomConformance::Spec),
        (
            contexts[1],
            DomConformance::chrome(ChromeProfile::for_version(158).unwrap()),
        ),
    ] {
        let scope = &mut v8::ContextScope::new(scope, context);
        set_dom_conformance(scope, mode);
        install_independent_html_checked(scope, "<!doctype html><body>");
        assert_eq!(dom_conformance(scope), mode);
        assert_eq!(
            dom_conformance(scope).id(),
            if mode == DomConformance::Spec {
                "spec"
            } else {
                "chrome-158"
            }
        );
        let expected = probe(scope);
        let source=v8::String::new(scope,"(()=>{const frame=document.createElement('iframe');document.body.append(frame);return frame.contentWindow})()").unwrap();
        let child = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let child = child.get_creation_context(scope).unwrap();
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            assert_eq!(dom_conformance(scope), mode);
            assert_eq!(probe(scope), expected);
        }
        assert!(ChromeProfile::for_version(159)
            .map(|profile| set_dom_conformance(scope, DomConformance::chrome(profile)))
            .is_err());
        assert_eq!(dom_conformance(scope), mode);
        install_independent_html_checked(scope, "<body>reset");
        assert_eq!(probe(scope), expected);
        let unrelated = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, unrelated);
        assert_eq!(dom_conformance(scope), DomConformance::chrome_latest());
        install_independent_html_checked(scope, "<body>");
        assert_eq!(
            dom_conformance(scope).chrome_profile().unwrap().version(),
            LATEST_SUPPORTED_CHROME_VERSION
        );
    }
    reset();
}

#[test]
fn recorded_chrome_profiles_survive_startup_snapshots() {
    tests::init_v8();
    snapshot_blob().unwrap();
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            SNAPSHOT_PATH_FOR_TEST.with(|value| value.set(self.0));
        }
    }
    let previous = SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(true));
    let _restore = Restore(previous);
    recorded_chrome_profiles_are_context_local_and_reach_real_frames();
}

#[test]
fn create_document_name_modes_and_xml_clone_base() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    for mode in [DomConformance::Chrome158, DomConformance::Spec] {
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        set_dom_conformance(scope, mode);
        install_independent_html_checked(scope, "<!doctype html><body>");
        let source = format!(
            "JSON.stringify({})",
            include_str!("../tests/fixtures/published-controls/rust-document-strict-probe.js")
                .trim()
                .trim_end_matches(';')
        );
        let source = v8::String::new(scope, &source).unwrap();
        let result = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_rust_string_lossy(scope);
        let result: serde_json::Value = serde_json::from_str(&result).unwrap();
        let oracle: serde_json::Value = serde_json::from_str(include_str!(
            "../tests/fixtures/published-controls/rust-document-strict-chrome158.json"
        ))
        .unwrap();
        let mut expected = oracle["result"].clone();
        if mode == DomConformance::Spec {
            expected[0] = serde_json::json!([null, "f::oo", "NamespaceError", 14]);
            expected[1] = serde_json::json!(["urn:x", "f::oo", "urn:x", "f", ":oo", "f::oo"]);
            expected[2] = serde_json::json!(["urn:x", "f:o:o", "urn:x", "f", "o:o", "f:o:o"]);
            expected[3] = serde_json::json!([
                "urn:x",
                "prefix::local",
                "urn:x",
                "prefix",
                ":local",
                "prefix::local"
            ]);
            expected[8] = serde_json::json!([
                "http://www.w3.org/XML/1998/namespace",
                "xml:a:b",
                "http://www.w3.org/XML/1998/namespace",
                "xml",
                "a:b",
                "xml:a:b"
            ]);
            expected[14][2] = serde_json::json!(true);
            expected[16][2] = serde_json::json!(true);
        }
        assert_eq!(result, expected);
    }
    reset();
}

#[test]
fn legacy_xml_fields_and_sensitive_selectors_follow_private_context_policy() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let source = format!(
        "JSON.stringify({})",
        include_str!("../tests/fixtures/published-controls/rust-legacy-selector-probe.js")
            .trim()
            .trim_end_matches(';')
    );
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/fixtures/published-controls/rust-legacy-selector-chrome158.json"
    ))
    .unwrap();
    let chrome = v8::Context::new(scope, Default::default());
    let spec = v8::Context::new(scope, Default::default());
    for (context, mode) in [
        (chrome, DomConformance::Chrome158),
        (spec, DomConformance::Spec),
    ] {
        let scope = &mut v8::ContextScope::new(scope, context);
        set_dom_conformance(scope, mode);
        install_independent_html_checked(scope, "<!doctype html><body>");
    }
    for (context, mode) in [
        (chrome, DomConformance::Chrome158),
        (spec, DomConformance::Spec),
        (chrome, DomConformance::Spec),
        (spec, DomConformance::Chrome158),
    ] {
        let scope = &mut v8::ContextScope::new(scope, context);
        set_dom_conformance(scope, mode);
        let script = v8::String::new(scope, &source).unwrap();
        let text = v8::Script::compile(scope, script, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_rust_string_lossy(scope);
        let actual: serde_json::Value = serde_json::from_str(&text).unwrap();
        let mut expected = oracle["result"].clone();
        if mode == DomConformance::Spec {
            for row in [0usize, 1] {
                for field in 0..3 {
                    expected[row]["legacy"][field][1] = serde_json::json!(false);
                    expected[row]["legacy"][field][2] = serde_json::json!(false);
                    expected[row]["legacy"][field][3] = serde_json::Value::Null;
                }
            }
            for (row, matches) in [
                (5usize, true),
                (6, false),
                (7, true),
                (9, true),
                (10, false),
                (11, true),
                (12, true),
            ] {
                let selector = expected[row][0].clone();
                expected[row] =
                    serde_json::json!([selector, matches, if matches { 1 } else { 0 }, matches]);
            }
        }
        assert_eq!(actual, expected);
    }
    reset();
}

#[test]
fn legacy_xml_policy_sync_ignores_guest_constructor_and_descriptor_getters() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    let setup = v8::String::new(scope, r#"globalThis.__legacyHits=0;
      globalThis.__legacyDocumentDescriptor=Object.getOwnPropertyDescriptor(globalThis,'Document');
      Object.setPrototypeOf(__legacyDocumentDescriptor,null);
      Object.defineProperty(globalThis,'Document',{__proto__:null,configurable:true,get(){__legacyHits++;throw Error('guest Document')}});
      for(const name of ['get','set','value','writable'])Object.defineProperty(Object.prototype,name,{__proto__:null,configurable:true,get(){__legacyHits++;throw Error('guest descriptor')}});"#).unwrap();
    v8::Script::compile(scope, setup, None)
        .unwrap()
        .run(scope)
        .unwrap();
    set_dom_conformance(scope, DomConformance::Spec);
    set_dom_conformance(scope, DomConformance::Chrome158);
    let cleanup = v8::String::new(scope, r#"(()=>{
      const hits=__legacyHits,found=['xmlEncoding','xmlStandalone','xmlVersion'].every(name=>name in document);
      for(const name of ['get','set','value','writable'])Reflect.deleteProperty(Object.prototype,name);
      Object.defineProperty(globalThis,'Document',__legacyDocumentDescriptor);
      return JSON.stringify([hits,found]);
    })()"#).unwrap();
    let actual = v8::Script::compile(scope, cleanup, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(actual, "[0,true]");
    reset();
}

#[test]
fn noncallable_listener_operation_follows_private_policy() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let source = format!(
        "JSON.stringify({})",
        include_str!("../tests/fixtures/published-controls/rust-listener-errors-probe.js")
            .trim()
            .trim_end_matches(';')
    );
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/fixtures/published-controls/rust-listener-errors-chrome158.json"
    ))
    .unwrap();
    for mode in [DomConformance::Chrome158, DomConformance::Spec] {
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        set_dom_conformance(scope, mode);
        install_independent_html_checked(scope, "<!doctype html><body>");
        let script = v8::String::new(scope, &source).unwrap();
        let text = v8::Script::compile(scope, script, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_rust_string_lossy(scope);
        let actual: serde_json::Value = serde_json::from_str(&text).unwrap();
        let mut expected = oracle["result"].clone();
        if mode == DomConformance::Spec {
            for index in [0usize, 1, 2, 3, 6] {
                expected[index]["errors"] = serde_json::json!([["TypeError", true, false, true]]);
            }
        }
        assert_eq!(actual, expected);
    }
    reset();
}

#[test]
fn noncallable_listener_error_uses_callback_realm_intrinsic() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let callback_context = v8::Context::new(scope, Default::default());
    let target_context = v8::Context::new(scope, Default::default());
    let callback = {
        let scope = &mut v8::ContextScope::new(scope, callback_context);
        install_independent_html_checked(scope, "<!doctype html><body>");
        let source = v8::String::new(scope, r#"globalThis.__listenerResults=[];globalThis.__aliasCalls=0;
          const errorPrototype=TypeError.prototype;
          window.addEventListener('error',event=>{__listenerResults.push([Object.getPrototypeOf(event.error)===errorPrototype,event.error.name,event.isTrusted]);event.preventDefault()});
          globalThis.TypeError=function(){__aliasCalls++};
          ({handleEvent:null})"#).unwrap();
        v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
    };
    {
        let scope = &mut v8::ContextScope::new(scope, target_context);
        set_dom_conformance(scope, DomConformance::Spec);
        install_independent_html_checked(scope, "<!doctype html><body>");
        let key = v8::String::new(scope, "foreignListener").unwrap();
        target_context
            .global(scope)
            .set(scope, key.into(), callback);
        let source = v8::String::new(scope, r#"const target=new EventTarget();target.addEventListener('test',foreignListener);if(!target.dispatchEvent(new Event('test')))throw Error('dispatch failed');"#).unwrap();
        assert!(v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .is_some());
    }
    {
        let scope = &mut v8::ContextScope::new(scope, callback_context);
        let source = v8::String::new(
            scope,
            "JSON.stringify([__listenerResults,__aliasCalls,window.event===undefined])",
        )
        .unwrap();
        let actual = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_rust_string_lossy(scope);
        assert_eq!(actual, r#"[[[true,"TypeError",true]],0,true]"#);
    }
    reset();
}
