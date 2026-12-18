//! turbo-dom#66: the DOM event path across shadow trees, against the Chrome 156 control
//! `shadow_events_{probe.js,cases.json,chrome156.json}` (recorded by
//! scripts/select-element-chrome-control.mjs): composed events cross shadow roots into their
//! hosts (uncomposed ones stop at the root of the target's tree), each listener sees `target`
//! and `relatedTarget` retargeted against its own tree, hosts are AT_TARGET, `composedPath()`
//! hides closed shadow trees the listener is outside of, slotted nodes pass through their
//! slot, propagation stops where the retargeted `relatedTarget` is the host, and after
//! dispatch `target` / `relatedTarget` are cleared when they stayed inside a shadow tree.
use super::*;
use sha2::{Digest, Sha256};

const PROBE: &str = include_str!("shadow_events_probe.js");
const CASES: &str = include_str!("shadow_events_cases.json");
const CONTROL: &str = include_str!("shadow_events_chrome156.json");

fn rows(prefix: &str, value: &serde_json::Value, out: &mut Vec<(String, String)>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, value) in map {
                rows(&format!("{prefix}.{key}"), value, out);
            }
        }
        serde_json::Value::Array(items) => {
            out.push((format!("{prefix}.length"), items.len().to_string()));
            for (index, value) in items.iter().enumerate() {
                rows(&format!("{prefix}.{index}"), value, out);
            }
        }
        _ => out.push((prefix.to_owned(), value.to_string())),
    }
}

/// Run a sync committed probe over its single case (an installed document) and list every
/// control row the binding reports differently, as `path: binding …, chrome …`.
pub(super) fn control_mismatches(probe: &str, cases: &str, control: &str) -> Vec<String> {
    let control: serde_json::Value = serde_json::from_str(control).unwrap();
    assert!(control["browser"]
        .as_str()
        .unwrap()
        .starts_with("Chrome/156."));
    assert_eq!(control["errors"], serde_json::json!([]));
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(
        control["casesSha256"],
        format!("{:x}", Sha256::digest(cases.as_bytes()))
    );
    let cases: serde_json::Value = serde_json::from_str(cases).unwrap();
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, cases[0]["html"].as_str().unwrap());
    let code = format!("JSON.stringify({})", probe.trim().trim_end_matches(';'));
    let code = v8::String::new(scope, &code).unwrap();
    v8::tc_scope!(let scope, scope);
    let value = v8::Script::compile(scope, code, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", scope.exception().unwrap().to_rust_string_lossy(scope)))
        .to_rust_string_lossy(scope);
    reset();
    let actual: serde_json::Value = serde_json::from_str(&value).unwrap();
    let (mut want, mut got) = (Vec::new(), Vec::new());
    rows("", &control["result"][0]["result"], &mut want);
    rows("", &actual, &mut got);
    row_mismatches(want, got)
}

/// `path: binding …, chrome …` for every wanted row the binding lacks or differs on.
fn row_mismatches(want: Vec<(String, String)>, got: Vec<(String, String)>) -> Vec<String> {
    let got: std::collections::BTreeMap<_, _> = got.into_iter().collect();
    want.into_iter()
        .filter(|(path, value)| got.get(path) != Some(value))
        .map(|(path, value)| {
            let binding = got
                .get(&path)
                .cloned()
                .unwrap_or_else(|| "<missing>".into());
            format!("{path}: binding {binding}, chrome {value}")
        })
        .collect()
}

#[test]
fn row_mismatches_report_differing_and_missing_rows() {
    let row = |path: &str, value: &str| (path.to_owned(), value.to_owned());
    assert_eq!(
        row_mismatches(
            vec![row("a", "1"), row("b", "2"), row("c", "3")],
            vec![row("a", "1"), row("b", "9"), row("extra", "0")]
        ),
        ["b: binding 9, chrome 2", "c: binding <missing>, chrome 3"]
    );
}

#[test]
fn shadow_event_paths_match_chrome156_control() {
    let found = control_mismatches(PROBE, CASES, CONTROL);
    assert!(
        found.is_empty(),
        "{} mismatches:\n{}",
        found.len(),
        found.join("\n")
    );
}
