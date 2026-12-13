//! Legacy event constructor contracts against pinned Chrome 158 controls.
use super::*;

fn evaluate(probe: &str) -> serde_json::Value {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
    );
    let source = v8::String::new(
        scope,
        &format!("JSON.stringify({})", probe.trim().trim_end_matches(';')),
    )
    .unwrap();
    let script = v8::Script::compile(scope, source, None).unwrap();
    let actual = script.run(scope).unwrap().to_rust_string_lossy(scope);
    branch_coverage::save(scope);
    reset();
    serde_json::from_str(&actual).unwrap()
}

#[test]
fn composition_event_matches_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("composition_event_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("composition_event_chrome158_v2.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}

#[test]
fn clipboard_event_matches_chrome158() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("clipboard_event_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("clipboard_event_chrome158.json")).unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(evaluate(probe), oracle["result"]);
}
