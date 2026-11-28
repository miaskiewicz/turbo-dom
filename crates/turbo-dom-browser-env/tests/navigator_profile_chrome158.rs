//! Source-hashed desktop Chrome UA control; consumer overrides are tested separately.
use serde_json::Value;
use sha2::{Digest, Sha256};

const PROBE: &str = include_str!("../../../scripts/navigator-profile-chrome-control.mjs");
const CONTROL: &str = include_str!("fixtures/navigator_profile_chrome158.json");
const PROBE_SHA256: &str = "25fd4686e6e14a2694023c3c61c947c9e6c726432d299c59531f8f67005b1bdb";

#[test]
fn pinned_chrome_158_navigator_and_request_headers_agree() {
    assert_eq!(
        format!("{:x}", Sha256::digest(PROBE.as_bytes())),
        PROBE_SHA256
    );
    let control: Value = serde_json::from_str(CONTROL).unwrap();
    assert_eq!(control["chrome"], "158.0.8127.88");
    assert_eq!(control["context"]["url"], "http://127.0.0.1/oracle");
    assert_eq!(
        control["navigator"]["userAgent"],
        control["requestHeaders"]["user-agent"]
    );
    assert_eq!(control["navigator"]["userAgentData"]["platform"], "macOS");
    assert_eq!(control["requestHeaders"]["sec-ch-ua-platform"], "\"macOS\"");
    assert_eq!(control["requestHeaders"]["sec-ch-ua-mobile"], "?0");
    let full = control["navigator"]["userAgentData"]["highEntropy"]["fullVersionList"]
        .as_array()
        .unwrap();
    assert!(full
        .iter()
        .any(|brand| brand["brand"] == "Chromium" && brand["version"] == control["chrome"]));
}
