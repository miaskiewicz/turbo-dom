//! Browser-independent V8 script/Wasm parser results against the source-hashed Chrome control.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::Once;

const CONTROL: &str = include_str!("fixtures/v8_syntax_chrome158.json");
const PROBE: &str = include_str!("../../../scripts/v8-syntax-chrome-control.mjs");
const PROBE_SHA256: &str = "bceb3fcfb013a1270217b177b2ed0277484a15f32154a8fa3935928bf3e1ae63";

fn initialize_v8() {
    static PLATFORM: Once = Once::new();
    PLATFORM.call_once(|| {
        v8::V8::initialize_platform(v8::new_default_platform(0, false).make_shared());
        v8::V8::initialize();
    });
}

#[test]
fn script_and_wasm_parsing_match_pinned_chrome_158() {
    let control: Value = serde_json::from_str(CONTROL).unwrap();
    assert_eq!(control["chrome"], "158.0.8127.88");
    assert_eq!(
        format!("{:x}", Sha256::digest(PROBE.as_bytes())),
        PROBE_SHA256
    );
    assert_eq!(control["cases"]["scripts"].as_array().unwrap().len(), 8);
    assert_eq!(control["cases"]["wasm"].as_array().unwrap().len(), 3);

    initialize_v8();
    let isolate = &mut v8::Isolate::new(Default::default());
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    let cases = json!({
        "scripts": control["cases"]["scripts"],
        "wasm": control["cases"]["wasm"],
    });
    let source = format!(
        r#"(() => {{
          const cases = {cases};
          const failure = e => ({{ ok: false, name: e.name, message: e.message }});
          const scripts = cases.scripts.map(([id, source]) => {{
            try {{
              const value = new Function(source)();
              return {{ id, ok: true, value: value ?? null }};
            }} catch (e) {{ return {{ id, ...failure(e) }}; }}
          }});
          const wasm = cases.wasm.map(([id, bytes]) => {{
            try {{
              const module = new WebAssembly.Module(new Uint8Array(bytes));
              return {{ id, ok: true, exports: WebAssembly.Module.exports(module) }};
            }} catch (e) {{ return {{ id, ...failure(e) }}; }}
          }});
          return JSON.stringify({{ scripts, wasm }});
        }})()"#,
    );
    let source = v8::String::new(scope, &source).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    let actual: Value = serde_json::from_str(&result).unwrap();
    assert_eq!(actual["scripts"], control["results"]["scripts"]);
    assert_eq!(actual["wasm"], control["results"]["wasm"]);
}

#[test]
fn module_parse_acceptance_matches_pinned_chrome_158() {
    let control: Value = serde_json::from_str(CONTROL).unwrap();
    let cases = control["cases"]["modules"].as_array().unwrap();
    let expected = control["results"]["modules"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    assert_eq!(expected.len(), cases.len());
    initialize_v8();
    let isolate = &mut v8::Isolate::new(Default::default());
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    for (case, expected) in cases.iter().zip(expected) {
        let id = case[0].as_str().unwrap();
        let source_text = case[1].as_str().unwrap();
        assert_eq!(expected["id"], id);
        v8::tc_scope!(let caught, scope);
        let source_text = v8::String::new(caught, source_text).unwrap();
        let resource_name = v8::String::new(caught, "oracle.mjs").unwrap();
        let origin = v8::ScriptOrigin::new(
            caught,
            resource_name.into(),
            0,
            0,
            false,
            -1,
            None,
            false,
            false,
            true,
            None,
        );
        let mut source = v8::script_compiler::Source::new(source_text, Some(&origin));
        let compiled = v8::script_compiler::compile_module(caught, &mut source);
        assert_eq!(
            compiled.is_some(),
            expected["ok"].as_bool().unwrap(),
            "{id}"
        );
        if compiled.is_none() {
            let exception = caught.exception().unwrap();
            assert_eq!(
                exception.to_rust_string_lossy(caught),
                format!(
                    "{}: {}",
                    expected["name"].as_str().unwrap(),
                    expected["message"].as_str().unwrap()
                ),
                "{id}"
            );
        }
    }
}
