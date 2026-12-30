//! Chrome 158 parity gate for `turbo_dom_browser_env::image_srcset::resolve_srcset`
//! (miaskiewicz/turbo-dom#673). Reads
//! `tests/fixtures/image_srcset_resolution_chrome158.json` (12 cases, recorded by
//! `scripts/image-srcset-resolution-chrome-control.mjs`) and asserts the pure-Rust
//! port picks the same URL Chrome 158 reports via `img.currentSrc` for each
//! `(srcset, sizes, viewport, dpr)` tuple.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use turbo_dom_browser_env::image_srcset::resolve_srcset;

const FIXTURE: &str =
    include_str!("fixtures/image_srcset_resolution_chrome158.json");
const PROBE: &[u8] =
    include_bytes!("../../../scripts/image-srcset-resolution-chrome-control.mjs");

#[derive(Debug, Deserialize)]
struct Case {
    id: String,
    srcset: String,
    sizes: Option<String>,
    #[serde(rename = "viewportWidth")]
    viewport_width: f32,
    dpr: f32,
    chrome: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Oracle {
    browser: String,
    #[serde(rename = "probeSha256")]
    probe_sha256: String,
    cases: Vec<Case>,
}

fn oracle() -> Oracle {
    let parsed: Oracle = serde_json::from_str(FIXTURE).expect("fixture parses");
    assert!(
        parsed.browser.starts_with("Chrome/158."),
        "fixture must come from Chrome 158, got {}",
        parsed.browser,
    );
    assert_eq!(
        parsed.probe_sha256,
        format!("{:x}", Sha256::digest(PROBE)),
        "probe source must match the recorded SHA-256",
    );
    parsed
}

#[test]
fn resolves_srcset_byte_exact_with_chrome_158() {
    let Oracle { cases, .. } = oracle();
    assert_eq!(cases.len(), 12, "fixture must carry 12 cases");
    let mut failures: Vec<String> = Vec::new();
    for case in &cases {
        let got = resolve_srcset(
            &case.srcset,
            case.sizes.as_deref(),
            case.viewport_width,
            case.dpr,
        );
        let actual_url = got.as_ref().map(|c| c.url.as_str());
        let expected_url = case.chrome.as_deref();
        if actual_url != expected_url {
            failures.push(format!(
                "{}:\n  got:    {:?}\n  chrome: {:?}",
                case.id, actual_url, expected_url,
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "Chrome 158 srcset parity failures:\n{}",
        failures.join("\n"),
    );
}
