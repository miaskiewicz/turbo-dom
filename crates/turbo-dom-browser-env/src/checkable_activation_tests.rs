use super::*;

fn matches_chrome(probe: &str, oracle: &str) {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, probe).unwrap();
    let value = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| {
            panic!(
                "{}",
                crate::browser_env::crate_surface::harness_tests::thrown(scope.exception(), scope)
            )
        });
    let actual: serde_json::Value =
        serde_json::from_str(&value.to_rust_string_lossy(scope)).unwrap();
    let oracle: serde_json::Value = serde_json::from_str(oracle).unwrap();
    assert_eq!(oracle["version"], "158.0.8127.88");
    assert_eq!(actual, oracle["result"]);
    reset();
}

#[test]
fn checkable_detached_and_shadow_activation_matches_chrome() {
    matches_chrome(
        include_str!("detached-checkable-probe.js"),
        include_str!("detached-checkable-chrome.json"),
    );
}

#[test]
fn checkable_mutation_timing_matches_chrome() {
    matches_chrome(
        include_str!("detached-checkable-edges-probe.js"),
        include_str!("detached-checkable-edges-chrome.json"),
    );
}

#[test]
fn checkable_cross_document_adoption_matches_chrome() {
    matches_chrome(
        include_str!("checkable-adoption-probe.js"),
        include_str!("checkable-adoption-chrome.json"),
    );
}

#[test]
fn checkable_type_and_checked_transitions_match_chrome() {
    matches_chrome(
        include_str!("checkable-transition-probe.js"),
        include_str!("checkable-transition-chrome.json"),
    );
}

#[test]
fn checkable_adoption_during_input_matches_chrome() {
    matches_chrome(
        include_str!("checkable-input-adoption-probe.js"),
        include_str!("checkable-input-adoption-chrome.json"),
    );
}

#[test]
fn checkable_canceled_adoption_matches_chrome() {
    matches_chrome(
        include_str!("checkable-cancel-adoption-probe.js"),
        include_str!("checkable-cancel-adoption-chrome.json"),
    );
}

#[test]
fn checkable_morphed_cancel_matches_chrome() {
    use sha2::{Digest, Sha256};
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("checkable-morphed-cancel-chrome.json")).unwrap();
    assert_eq!(
        oracle["chromeSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!("checkable-morphed-cancel-probe.js"))
        )
    );
    matches_chrome(
        include_str!("checkable-morphed-cancel-probe.js"),
        include_str!("checkable-morphed-cancel-chrome.json"),
    );
}

#[test]
fn radio_indeterminate_survives_adoption() {
    matches_chrome(
        r#"JSON.stringify((()=>{const e=document.createElement('input');e.type='radio';e.indeterminate=true;document.body.append(e);document.implementation.createHTMLDocument('').body.append(e);return e.indeterminate})())"#,
        r#"{"version":"158.0.8127.88","result":true}"#,
    );
}

#[test]
fn checkable_reentry_replacement_and_foreign_events_match_chrome() {
    matches_chrome(
        include_str!("checkable-reentry-probe.js"),
        include_str!("checkable-reentry-chrome.json"),
    );
}

#[test]
fn checkable_canceled_radio_peer_moves_match_chrome() {
    matches_chrome(
        include_str!("checkable-radio-peer-cancel-probe.js"),
        include_str!("checkable-radio-peer-cancel-chrome.json"),
    );
}

fn terminate_input(
    scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    scope.terminate_execution();
}

#[test]
#[ignore = "pre-existing deferred V8 termination visibility gap; turbo-dom#680"]
fn checkable_input_termination_stops_change_and_recovers() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let callback = v8::Function::new(scope, terminate_input).unwrap();
    let key = v8::String::new(scope, "terminateInput").unwrap();
    context
        .global(scope)
        .set(scope, key.into(), callback.into());
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, "globalThis.events=[];globalThis.e=document.createElement('input');e.type='checkbox';document.body.append(e);e.addEventListener('input',terminateInput);e.addEventListener('change',()=>events.push('change'));e.click()").unwrap();
    assert!(v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .is_none());
    assert!(scope.has_terminated());
    scope.cancel_terminate_execution();
    scope.reset();
    let source = v8::String::new(scope, "JSON.stringify(events)").unwrap();
    let value = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert_eq!(
        value.to_rust_string_lossy(scope),
        "[]",
        "terminated click emitted change"
    );
    let source = v8::String::new(
        scope,
        "e.removeEventListener('input',terminateInput);e.click();JSON.stringify(events)",
    )
    .unwrap();
    let value = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert_eq!(value.to_rust_string_lossy(scope), r#"["change"]"#);
    reset();
}

#[test]
fn input_adoption_0812_flags_match_chrome_in_both_profiles_and_snapshots() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("input_adoption_0812_probe.js");
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../../harness/dom-wpt/oracles/input-adoption-0812-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    assert_eq!(
        format!("{:x}", Sha256::digest(probe.as_bytes())),
        oracle["results"][0]["sha256"]
    );
    tests::init_v8();
    snapshot_blob().expect("browser snapshot");
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            SNAPSHOT_PATH_FOR_TEST.with(|flag| flag.set(self.0));
        }
    }
    for snapshot in [false, true] {
        let _restore = Restore(SNAPSHOT_PATH_FOR_TEST.with(|flag| flag.replace(snapshot)));
        for mode in [DomConformance::Chrome158, DomConformance::Spec] {
            let isolate = &mut tests::new_isolate();
            v8::scope!(let scope,isolate);
            let context = v8::Context::new(scope, Default::default());
            let scope = &mut v8::ContextScope::new(scope, context);
            set_dom_conformance(scope, mode);
            install_independent_html_checked(scope, "<!doctype html><body>");
            v8::tc_scope!(let scope,scope);
            let source = v8::String::new(scope, probe).unwrap();
            let value = v8::Script::compile(scope, source, None)
                .and_then(|script| script.run(scope))
                .unwrap_or_else(|| panic!("probe failed: {:?}", scope.exception()));
            let actual: serde_json::Value =
                serde_json::from_str(&value.to_rust_string_lossy(scope)).unwrap();
            assert_eq!(
                actual, oracle["results"][0]["result"],
                "{mode:?},snapshot={snapshot}"
            );
            reset();
        }
    }
}
