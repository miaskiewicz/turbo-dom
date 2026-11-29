//! Independent Stable Chrome receiver/Symbol control, including negative cases.
//! Scratch test: place under browser-env/src and register as a test module to run.
use super::*;
use sha2::{Digest, Sha256};

const PROBE: &str = include_str!("../../../scripts/selector-receivers-probe.js");
const COLLECTOR: &str = include_str!("../../../scripts/selector-receivers-chrome-control.mjs");
const CONTROL: &str = include_str!("selector_receivers_chrome158.json");
const CONTROL_SHA256: &str = "c720d51c9742315f89fbd74f827eaa2cf033f26b973716fe4ed69fa903dec8e0";

fn differences(
    path: &str,
    actual: &serde_json::Value,
    expected: &serde_json::Value,
    out: &mut Vec<String>,
) {
    use serde_json::Value;
    match (actual, expected) {
        (Value::Object(actual), Value::Object(expected)) => {
            for (key, expected) in expected {
                let next = format!("{path}.{key}");
                match actual.get(key) {
                    Some(actual) => differences(&next, actual, expected, out),
                    None => out.push(format!("{next}: missing in engine")),
                }
            }
            for key in actual.keys().filter(|key| !expected.contains_key(*key)) {
                out.push(format!("{path}.{key}: extra in engine"));
            }
        }
        (Value::Array(actual), Value::Array(expected)) => {
            if actual.len() != expected.len() {
                out.push(format!(
                    "{path}: engine length {}, Chrome length {}",
                    actual.len(),
                    expected.len()
                ));
            }
            for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
                differences(&format!("{path}[{index}]"), actual, expected, out);
            }
        }
        _ if actual != expected => {
            out.push(format!("{path}\n  engine: {actual}\n  Chrome: {expected}"))
        }
        _ => {}
    }
}

#[test]
fn selector_receivers_and_symbol_conversion_match_actual_stable_chrome() {
    let control: serde_json::Value = serde_json::from_str(CONTROL).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(CONTROL.as_bytes())),
        CONTROL_SHA256
    );
    assert_eq!(control["channel"], "Stable");
    assert_eq!(control["platform"], "darwin-arm64");
    assert_eq!(control["browser"], "158.0.8127.88");
    assert_eq!(control["v8"], "15.8.62.31");
    assert_eq!(control["product"], "Chrome/158.0.8127.88");
    assert_eq!(control["playwrightCore"], "1.65.1");
    assert_eq!(control["headless"], true);
    assert_eq!(
        control["launchArgs"],
        serde_json::json!(["--use-mock-keychain", "--password-store=basic"])
    );
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", Sha256::digest(PROBE.as_bytes()))
    );
    assert_eq!(
        control["collectorSha256"],
        format!("{:x}", Sha256::digest(COLLECTOR.as_bytes()))
    );
    let expected = &control["result"];
    for (group, count) in [
        ("symbol", 8),
        ("compatibleBorrowed", 5),
        ("incompatibleBorrowed", 10),
        ("receiverBeforeConversion", 4),
    ] {
        assert_eq!(
            expected[group].as_object().unwrap().len(),
            count,
            "{group} case floor"
        );
    }

    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_with_html(
            scope,
            "<!doctype html><html><head></head><body></body></html>",
        );
        let source = format!("JSON.stringify({})", PROBE.trim().trim_end_matches(';'));
        let source = v8::String::new(scope, &source).unwrap();
        let observed = {
            v8::tc_scope!(let scope, scope);
            v8::Script::compile(scope, source, None)
                .and_then(|script| script.run(scope))
                .unwrap_or_else(|| {
                    panic!(
                        "probe threw: {}",
                        scope.exception().unwrap().to_rust_string_lossy(scope)
                    )
                })
                .to_rust_string_lossy(scope)
        };
        let observed: serde_json::Value = serde_json::from_str(&observed).unwrap();
        let mut mismatches = Vec::new();
        differences("result", &observed, expected, &mut mismatches);
        assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
        reset();
    }
    clear_interface_records(isolate);
}
