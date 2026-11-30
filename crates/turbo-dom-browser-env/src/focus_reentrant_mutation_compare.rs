//! Reentrant public mutation error and ownership recovery, recorded in fresh Stable Chrome.
use super::*;
use sha2::{Digest, Sha256};

const PROBE: &str = include_str!("../tests/oracles/focus-reentrant-coverage/probe.js");
const CASES: &str = include_str!("../tests/oracles/focus-reentrant-coverage/cases.json");
const CONTROL: &str =
    include_str!("../tests/oracles/focus-reentrant-coverage/chrome-stable-formatted.json");

fn compare() {
    let sources: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/oracles/focus-reentrant-coverage/source-sha256.json"
    ))
    .unwrap();
    for (name, source) in [
        ("probe.js", PROBE),
        ("cases.json", CASES),
        (
            "collect.mjs",
            include_str!("../tests/oracles/focus-reentrant-coverage/collect.mjs"),
        ),
    ] {
        assert_eq!(
            sources[name],
            format!("{:x}", Sha256::digest(source.as_bytes()))
        );
    }
    assert_eq!(
        format!("{:x}", Sha256::digest(CONTROL.as_bytes())),
        "8ecd5a70fb1f75ead2b894ef17c13a84796a04886c80129be3f447abf74b82a0"
    );
    let receipt: serde_json::Value = serde_json::from_str(CONTROL).unwrap();
    assert_eq!(receipt["sources"], sources);
    assert_eq!(receipt["channel"], "Stable");
    assert_eq!(receipt["browser"], "158.0.8127.88");
    assert_eq!(receipt["v8"], "15.8.62.31");
    assert_eq!(
        receipt["metadata"]["channels"]["Stable"]["version"],
        receipt["browser"]
    );
    assert_eq!(
        receipt["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    let names: Vec<String> = serde_json::from_str(CASES).unwrap();
    assert_eq!(names.len(), 24);
    let mut differences = Vec::new();
    for name in names {
        let actual = reference_target::probe_harness::run(&format!(
            "({PROBE})({})",
            serde_json::to_string(&name).unwrap()
        ));
        let expected = &receipt["result"]["cases"][&name];
        reference_target::probe_harness::differences(&name, &actual, expected, &mut differences);
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
#[test]
fn focus_reentrant_mutation_matches_chrome() {
    compare();
}
