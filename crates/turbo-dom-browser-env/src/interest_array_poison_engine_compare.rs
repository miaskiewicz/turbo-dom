//! Compare the exact Stable Chrome interest/Array poison receipt with the offline virtual-clock engine.
//! Scratch test: place beside interest_invokers_tests.rs and register as a test module.
use super::*;
use sha2::{Digest, Sha256};

const PROBE: &str = include_str!("../../../scripts/interest_array_poison_probe.js");
const COLLECTOR: &str = include_str!("../../../scripts/interest_array_poison_chrome_control.mjs");
const CONTROL: &str = include_str!("interest_array_poison_chrome158.json");
const CONTROL_SHA256: &str = "83c060eb75ec65357c5fc22b8b2056caa7a58052d05a408146086021fe79d80b";

#[test]
fn interest_array_poison_matches_stable_chrome() {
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
    assert_eq!(expected["featureObserved"], true, "positive feature floor");
    assert_eq!(
        expected["baseline"],
        serde_json::json!({"source":true,"destination":true,"other":false})
    );
    assert_eq!(expected["poisoned"], expected["baseline"]);
    assert_eq!(
        expected["setterControl"], true,
        "poison setter positive control"
    );
    assert_eq!(
        expected["ownControl"], true,
        "own-data-property negative control"
    );
    assert_eq!(expected["selectorError"], serde_json::Value::Null);
    assert_eq!(expected["setterCalls"], 0);
    assert_eq!(expected["pushCalls"], 0);
    assert_eq!(expected.as_object().unwrap().len(), 8, "case floor");

    // `run` installs the existing host driver and bounded virtual timer loop (100,000 steps).
    // Its Promise-state assertion fails if the probe cannot settle, so no live wait is needed.
    let actual = super::reference_target::probe_harness::run(PROBE);
    let mut differences = Vec::new();
    super::reference_target::probe_harness::differences(
        "result",
        &actual,
        expected,
        &mut differences,
    );
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
