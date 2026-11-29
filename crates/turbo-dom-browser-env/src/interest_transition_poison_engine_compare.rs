//! Exact Stable Chrome interest transition and projection poison comparison.
//! Scratch module: include from interest_invokers.rs as #[path = "interest_transition_poison_engine_compare.rs"] mod interest_transition_poison_engine_compare;
use super::*;
use sha2::{Digest, Sha256};

const PROBE: &str = include_str!("../../../scripts/interest_transition_poison_probe.js");
const COLLECTOR: &str =
    include_str!("../../../scripts/interest_transition_poison_chrome_control.mjs");
const CONTROL: &str = include_str!("interest_transition_poison_chrome158.json");
const CONTROL_SHA256: &str = "b252a71a81e29adb78d0413b8d8cc99e61457e86c02f802ef06a9fd17737fc4a";

#[test]
fn interest_transition_poison_matches_stable_chrome() {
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
    assert_eq!(expected.as_object().unwrap().len(), 5, "scenario floor");
    assert_eq!(
        expected["featureObserved"], true,
        "feature positive control"
    );
    assert_eq!(expected["baseline"]["kind"], "return");
    assert_eq!(
        expected["baseline"]["value"],
        serde_json::json!({
            "source":true,"target":true,"other":false,"querySource":true,"queryTarget":true
        })
    );
    assert_eq!(expected["beforeFocus"]["setterControl"], true);
    assert_eq!(expected["beforeFocus"]["setterCalls"], 0);
    assert_eq!(expected["beforeFocus"]["afterTimer"], expected["baseline"]);
    for control in [
        "getterControl",
        "pushControl",
        "iteratorControl",
        "defineControl",
    ] {
        assert_eq!(
            expected["afterShown"][control], true,
            "{control} positive poison control"
        );
    }
    assert_eq!(expected["afterShown"]["baseline"], expected["baseline"]);
    assert_eq!(expected["afterShown"]["projected"], expected["baseline"]);
    for count in ["getterCalls", "pushCalls", "iteratorCalls", "defineCalls"] {
        assert_eq!(expected["afterShown"][count], 0, "{count} negative control");
    }
    assert_eq!(expected["reentry"]["eventCount"], 1, "event reentry floor");
    assert_eq!(expected["reentry"]["invConnected"], false);
    assert_eq!(expected["reentry"]["interestFor"], "other");
    assert_eq!(expected["reentry"]["during"]["kind"], "return");
    assert_eq!(expected["reentry"]["after"]["kind"], "return");

    // Existing harness resolves the async probe using a virtual clock, checking Promise
    // settlement after at most 100,000 timer steps. No live browser or network is used.
    let actual = super::reference_target::probe_harness::run(PROBE);
    let mut mismatches = Vec::new();
    super::reference_target::probe_harness::differences(
        "result",
        &actual,
        expected,
        &mut mismatches,
    );
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}
