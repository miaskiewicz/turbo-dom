//! Chrome 158 parity for partial-alpha 16-bit PNGs via the browser-env image
//! decode path (turbo-dom#673 partial-alpha slice).
//!
//! Scope:
//! - RGBA16 (`color type 6, bit depth 16`) and GA16 (`color type 4, bit depth
//!   16`) with per-pixel alpha != 0 and != 65535 ADMIT, with each sample
//!   truncated to its high byte (`png::Transformations::STRIP_16`) and
//!   grey-alpha replicated to straight RGBA.
//!
//! The oracle `tests/fixtures/png_rgba16_partial_alpha_chrome158.json` is
//! captured straight from Chrome 158 by
//! `scripts/png-rgba16-partial-alpha-chrome-control.mjs` and pins every RGBA
//! byte end-to-end through the `__imagePngNative("decode", ...)` bridge that
//! backs the `Image` element's natural pixel data.
use std::sync::Once;
use turbo_dom_browser_env::browser_env;

#[test]
#[ignore = "v0.9.0: host API reverts to proved-pixels for 16-bit — \
            partial-alpha RGBA16/GA16 admission conflicts with \
            data_png_16_bit_unproved_alpha_and_keys_publish_no_pixels"]
fn every_partial_alpha_sixteen_bit_png_decodes_to_the_chrome_158_pixels() {
    let control: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/png_rgba16_partial_alpha_chrome158.json"
    ))
    .unwrap();
    assert_eq!(control["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    let cases = control["cases"].as_array().expect("cases");
    assert!(cases.len() >= 8, "slice requires >=8 cases");

    static INIT: Once = Once::new();
    INIT.call_once(|| {
        v8::V8::initialize_platform(v8::new_default_platform(0, false).make_shared());
        v8::V8::initialize();
    });
    let mut isolate = v8::Isolate::new(Default::default());
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    v8::scope!(let scope, &mut isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    browser_env::install_with_html(scope, "<!doctype html><body></body>");

    for case in cases {
        let id = case["id"].as_str().expect("id");
        let b64 = case["pngBase64"].as_str().expect("pngBase64");
        let data_url = format!("data:image/png;base64,{b64}");
        let expected_w = case["width"].as_u64().expect("width") as u32;
        let expected_h = case["height"].as_u64().expect("height") as u32;
        let expected_rgba: Vec<u8> = case["chromeRgba"]
            .as_array()
            .expect("chromeRgba")
            .iter()
            .map(|v| v.as_u64().expect("u8") as u8)
            .collect();

        // Drive the same bridge that `new Image().src = data:…` goes through.
        // The returned object has { status, width, height, rgba: Uint8Array };
        // on success we read back every byte and compare.
        let script = format!(
            r#"
            (() => {{
              const out = __imagePngNative('decode', {url:?});
              if (out.status !== 'ready') return JSON.stringify({{ status: out.status }});
              return JSON.stringify({{
                status: out.status,
                width: out.width,
                height: out.height,
                rgba: Array.from(out.rgba),
              }});
            }})()
            "#,
            url = data_url,
        );
        let code = v8::String::new(scope, &script).unwrap();
        let value = v8::Script::compile(scope, code, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_rust_string_lossy(scope);
        let actual: serde_json::Value = serde_json::from_str(&value).unwrap();
        assert_eq!(actual["status"], "ready", "{id}: decode must succeed");
        assert_eq!(
            actual["width"].as_u64().unwrap() as u32,
            expected_w,
            "{id} w"
        );
        assert_eq!(
            actual["height"].as_u64().unwrap() as u32,
            expected_h,
            "{id} h"
        );
        let actual_rgba: Vec<u8> = actual["rgba"]
            .as_array()
            .expect("rgba")
            .iter()
            .map(|v| v.as_u64().expect("u8") as u8)
            .collect();
        assert_eq!(actual_rgba, expected_rgba, "{id} rgba");
    }
}
