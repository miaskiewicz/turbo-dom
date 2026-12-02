//! Full immutable Chrome interest-show reentry comparison with virtual timers.
use super::*;
use sha2::{Digest, Sha256};

#[test]
fn interest_show_reentry_matches_chrome158_stable() {
    // Copy exact recorded inputs to these crate-local names before integrating this module.
    let probe = include_str!("interest_show_reentry_probe.js");
    let collector = include_str!("interest_show_reentry_chrome_control.mjs");
    let bytes = include_str!("interest_show_reentry_chrome158.json");
    assert_eq!(
        format!("{:x}", Sha256::digest(probe.as_bytes())),
        "c9cd470be3362e715e6424d7417a123863e15fe3b1b322b33353da4c375fa617"
    );
    assert_eq!(
        format!("{:x}", Sha256::digest(collector.as_bytes())),
        "f028e58a3819b255d82332ffd800b11beaa04648ad4173df7ec8f359dc0b38bd"
    );
    assert_eq!(
        format!("{:x}", Sha256::digest(bytes.as_bytes())),
        "3261d12565eb91f6b7318ab86b3bed73a33816159515634c3b9ef656336a376c"
    );
    let control: serde_json::Value = serde_json::from_str(bytes).unwrap();
    assert_eq!(control["channel"], "Stable");
    assert_eq!(control["platform"], "darwin-arm64");
    assert_eq!(control["browser"], "158.0.8127.88");
    assert_eq!(control["v8"], "15.8.62.31");
    assert_eq!(control["product"], "Chrome/158.0.8127.88");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        control["probeSha256"],
        "c9cd470be3362e715e6424d7417a123863e15fe3b1b322b33353da4c375fa617"
    );
    assert_eq!(
        control["collectorSha256"],
        "f028e58a3819b255d82332ffd800b11beaa04648ad4173df7ec8f359dc0b38bd"
    );
    let expected = &control["result"];
    assert_eq!(
        expected["featureObserved"], true,
        "Chrome positive control absent"
    );
    assert_eq!(expected["baseline"]["kind"], "return");
    assert_eq!(expected["baseline"]["value"]["source"], true);
    assert_eq!(expected["baseline"]["value"]["oldTarget"], true);
    let cases = expected["cases"].as_object().expect("Chrome case map");
    assert_eq!(cases.len(), 5);
    for name in [
        "retargetConnected",
        "disconnectOnly",
        "retargetDisconnect",
        "removeTarget",
        "preventDefault",
    ] {
        let case = &cases[name];
        assert!(
            case["events"].as_u64().is_some_and(|events| events > 0),
            "Chrome interest event absent: {name}"
        );
        for field in ["during", "afterShow", "afterBlur"] {
            assert!(case.get(field).is_some(), "Chrome missing {name}.{field}");
        }
    }
    let actual = crate::browser_env::reference_target::probe_harness::run(probe);
    let mut differences = Vec::new();
    crate::browser_env::reference_target::probe_harness::differences(
        "result",
        &actual,
        expected,
        &mut differences,
    );
    assert!(
        differences.is_empty(),
        "Chrome interest-show reentry differences:\n{}",
        differences.join("\n")
    );
}
