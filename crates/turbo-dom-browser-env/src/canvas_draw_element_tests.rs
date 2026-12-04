//! HTML-in-Canvas interface exposure vs Chrome 158 (miaskiewicz/turbo-dom#598): the
//! `CanvasPaintEvent` / `ElementGeometryUpdateEvent` events and the non-constructable
//! `ElementImage` interface. `canvas_draw_element_probe.js` was captured from a real branded
//! Chrome 158.0.8127.107 (raw CDP) into `canvas_draw_element_chrome158.json`; the reference and
//! provenance are recorded there. The probe returns the object the `run` harness stringifies.
use super::reference_target::probe_harness::{differences, run};
use serde_json::Value;

const PROBE: &str = include_str!("canvas_draw_element_probe.js");
const CONTROL: &str = include_str!("canvas_draw_element_chrome158.json");

/// The binding exposes all three interfaces on a default window exactly as Chrome 158 does:
/// the two events construct with real `type` / `bubbles` / `cancelable` / `isTrusted`, carry a
/// `[SameObject]` FrozenArray<Element> dictionary member (`changedElements` / `elements`) and
/// dispatch to an EventTarget keeping `isTrusted === false`; `ElementImage` is non-constructable
/// (every page `new ElementImage(...)` throws "Illegal constructor") and its `close()` brand
/// guard rejects a forged receiver with "Illegal invocation". Every window descriptor, prototype
/// parent, constructor length, sorted own-name set and thrown message matches the control.
#[test]
fn canvas_draw_element_interfaces_match_chrome158() {
    use sha2::{Digest, Sha256};
    let control: Value = serde_json::from_str(CONTROL).unwrap();
    assert_eq!(control["browser"], "Chrome/158.0.8127.107");
    assert_eq!(control["v8"], "15.8.62.84");
    assert_eq!(control["errors"], serde_json::json!([]));
    let hex = Sha256::digest(PROBE.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert_eq!(
        control["probeSha256"], hex,
        "control was captured from a different probe"
    );
    let expected = &control["result"];
    let actual = run(PROBE);
    let mut out = Vec::new();
    differences("result", &actual, expected, &mut out);
    assert!(out.is_empty(), "{}", out.join("\n"));
}
