//! Path2D, CanvasGradient and CanvasPattern against branded Chrome 158
//! (canvas-objects group): interface exposure (type / `length` / `name` / prototype member
//! set / `[object X]` tag / global descriptor / `Illegal constructor`), Path2D construction
//! (string / number / Path2D source, `addPath` brand + arg errors, negative-radius
//! `IndexSizeError`), `addColorStop` validation (arg count, non-finite `TypeError`, out-of-range
//! `IndexSizeError`, unparsable-colour `SyntaxError`), `createLinear` / `createRadial` /
//! `createConicGradient` validation, `createPattern` repetition / image validation, and
//! `ctx.fill` / `stroke` / `clip` accepting a Path2D. The committed probe
//! (`canvas_objects_probe.js`) exercises every branch of the implementation; the control
//! (`canvas_objects_chrome158.json`) is its result in branded Chrome 158.0.8127.108 (V8
//! 15.8.62.84), captured on about:blank — the binding's default document context — and verified
//! byte-identical in a data: and a localhost realm by the collector.
use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;

/// The whole surface the probe captures agrees with Chrome 158, field for field.
#[test]
fn canvas_objects_match_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    // The probe returns a plain object (the collector wraps it in JSON.stringify for CDP, which
    // only ships JSON-serializable values); offline we stringify it the same way before parsing.
    let wrapped = format!(
        "JSON.stringify({})",
        include_str!("canvas_objects_probe.js")
            .trim()
            .trim_end_matches(';')
    );
    let source = v8::String::new(scope, &wrapped).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let actual: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("canvas_objects_chrome158.json")).unwrap();
    use sha2::Digest;
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("canvas_objects_probe.js"))
        ),
        expected["probeSha256"].as_str().unwrap(),
        "the committed probe is the one Chrome ran"
    );
    assert_eq!(
        expected["browser"].as_str().unwrap(),
        "Chrome/158.0.8127.108"
    );
    // Compare field by field so a divergence names the exact member.
    let actual_map = actual.as_object().unwrap();
    let expected_map = expected["result"].as_object().unwrap();
    for (section, value) in expected_map {
        assert_eq!(actual_map.get(section), Some(value), "section {section}");
    }
    assert_eq!(&actual, &expected["result"]);
    branch_coverage::save(scope);
    reset();
}
