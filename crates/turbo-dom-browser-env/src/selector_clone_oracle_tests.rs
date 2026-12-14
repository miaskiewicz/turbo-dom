//! Exact Stable Chrome control for selector argument ownership and observability.
use super::*;
use sha2::{Digest, Sha256};

const PROBE: &str = include_str!("selector_clone_probe.js");
const COLLECTOR: &str = include_str!("selector_clone_collector.mjs");
const CONTROL: &str = include_str!("selector_clone_chrome158.json");

#[test]
fn selector_argument_clone_avoidance_preserves_all_six_chrome_contracts() {
    let control: serde_json::Value = serde_json::from_str(CONTROL).unwrap();
    assert_eq!(control["channel"], "Stable");
    assert_eq!(control["platform"], "darwin-arm64");
    assert_eq!(control["browser"], "158.0.8127.88");
    assert_eq!(control["product"], "Chrome/158.0.8127.88");
    assert_eq!(control["v8"], "15.8.62.31");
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
    let names = [
        "matches",
        "closest",
        "element.querySelector",
        "element.querySelectorAll",
        "document.querySelector",
        "document.querySelectorAll",
    ];
    for group in [
        "literal",
        "throwing",
        "symbol",
        "null",
        "undefined",
        "requiredOn",
        "requiredOff",
        "checkedOn",
        "checkedOff",
        "invalid:",
        "invalid:a..b",
        "invalid::nope",
    ] {
        for name in names {
            assert!(expected[group][name].is_object(), "missing {group}/{name}");
        }
    }
    for group in ["converted", "escaped", "loneSurrogate"] {
        for name in names {
            assert!(
                expected[group]["results"][name].is_object(),
                "missing {group}/{name}"
            );
        }
    }

    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body></body>");
        let code = format!("JSON.stringify({})", PROBE.trim().trim_end_matches(';'));
        let code = v8::String::new(scope, &code).unwrap();
        let text = {
            v8::tc_scope!(let scope, scope);
            v8::Script::compile(scope, code, None)
                .and_then(|script| script.run(scope))
                .unwrap_or_else(|| {
                    panic!("{}", scope.exception().unwrap().to_rust_string_lossy(scope))
                })
                .to_rust_string_lossy(scope)
        };
        let actual: serde_json::Value = serde_json::from_str(&text).unwrap();
        let mut differences = Vec::new();
        crate::browser_env::reference_target::probe_harness::differences(
            "result",
            &actual,
            expected,
            &mut differences,
        );
        assert!(
            differences.is_empty(),
            "selector argument differs from Stable Chrome:\n{}",
            differences.join("\n")
        );
        reset();
    }
    clear_interface_records(isolate);
}
