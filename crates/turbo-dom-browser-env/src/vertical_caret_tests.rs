//! Vertical keyboard caret navigation + rendered-line Home/End through the live caret-line
//! geometry host seam (turbo-dom#610, extending #604's keyboard_control_selection).
//!
//! #604 drove ArrowLeft/ArrowRight/Home/End over a focused text control's canonical selection with
//! NO line geometry — Home/End scanned only `\n`, and there was no ArrowUp/ArrowDown. #610 adds
//! ArrowUp/ArrowDown (+ Shift extension) and fixes Home/End to stop at the current RENDERED line,
//! both resolved over the control's LIVE native text layout exposed through a PRIVATE engine-
//! namespace seam `__tsNs.registerControlCaretGeometry(control -> [x, top, bottom, ...])` (a flat
//! caret box per value offset 0..=value.length). Vertical moves keep the caret's preferred x across
//! repeated presses (Blink's sticky x); a shared soft-wrap boundary is disambiguated by the tracked
//! focus line (affinity). With no resolvable geometry a vertical move is explicitly unsupported
//! (`KeyboardSelectionOutcome::UnsupportedGeometry`), never an invented caret, and Home/End keep the
//! newline model.
//!
//! Ground truth: `vertical_caret_chrome158.json` (source-hashed), recorded in real Chrome 158 by
//! `scripts/vertical-caret-chrome-control.mjs` running `vertical_caret_steps.json`. The control
//! carries, per focused control + value, the caret-line geometry Chrome laid out (measured in-page
//! with a style-matched mirror) AND the per-step selectionStart / selectionEnd / selectionDirection
//! + ordered select / selectionchange events. The replay test registers a stub seam returning that
//! recorded geometry, drives the SAME key steps through `keyboard_control_selection`, and asserts
//! the binding reproduces Chrome. The host-outcome test covers the preferred-x preservation and the
//! unsupported / rejected outcomes directly.

use super::*;

const CONTROL: &str = include_str!("vertical_caret_chrome158.json");
const STEPS: &str = include_str!("vertical_caret_steps.json");

/// Map a control key name to its [`CaretKey`].
fn caret_key(name: &str) -> CaretKey {
    match name {
        "ArrowLeft" => CaretKey::ArrowLeft,
        "ArrowRight" => CaretKey::ArrowRight,
        "ArrowUp" => CaretKey::ArrowUp,
        "ArrowDown" => CaretKey::ArrowDown,
        "Home" => CaretKey::Home,
        "End" => CaretKey::End,
        other => panic!("unknown key step {other}"),
    }
}

fn set_global(scope: &mut v8::PinScope, key: &str, value: &str) {
    let key = v8::String::new(scope, key).unwrap();
    let val = v8::String::new(scope, value).unwrap();
    let global = scope.get_current_context().global(scope);
    global.set(scope, key.into(), val.into());
}

/// The stub geometry seam: an engine-namespace hook (like turbo-surf's live one) answering the
/// control's per-offset caret boxes from the Chrome-recorded geometry, keyed by `id\u0001value`.
/// A control / value with no recorded geometry answers null (explicit unsupported).
const INSTALL_SEAM: &str = "(() => { const map = JSON.parse(globalThis.__geomJSON); \
    __tsNs.registerControlCaretGeometry(control => { \
      const key = control.id + '\\u0001' + control.value; \
      return Object.prototype.hasOwnProperty.call(map, key) ? map[key] : null; }); })();";

/// Run `vertical_caret_steps.json` against the binding with the stub geometry seam installed, one
/// FIFO timer queue shared by the private selection scheduler and the probe's setTimeout, draining
/// queued select / selectionchange tasks after every step (matching the collector's post-step
/// flush). Returns the ordered `eval`-step JSON values.
fn run_steps(geometry: &serde_json::Value) -> serde_json::Value {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    assert!(set_computed_font_defaults(context, "monospace", 16.0));
    crate::browser_env::install_with_html_checked(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
    );
    crate::browser_env::run_js_checked(
        scope,
        "globalThis.__tasks=[];globalThis.setTimeout=callback=>{__tasks.push(callback);return __tasks.length};globalThis.requestAnimationFrame=callback=>setTimeout(()=>callback(0));",
    );
    capture_popover_scheduler(scope);
    set_global(
        scope,
        "__geomJSON",
        &serde_json::to_string(geometry).unwrap(),
    );
    crate::browser_env::run_js_checked(scope, INSTALL_SEAM);
    let steps: serde_json::Value = serde_json::from_str(STEPS).unwrap();
    let mut results = Vec::new();
    for step in steps.as_array().unwrap() {
        if let Some(code) = step.get("eval").and_then(|code| code.as_str()) {
            v8::tc_scope!(let tc, scope);
            let source = v8::String::new(tc, code).unwrap();
            let value = v8::Script::compile(tc, source, None)
                .and_then(|script| script.run(tc))
                .unwrap_or_else(|| {
                    panic!(
                        "step threw: {:?}",
                        tc.exception().map(|error| error.to_rust_string_lossy(tc))
                    )
                });
            let json = v8::json::stringify(tc, value)
                .unwrap()
                .to_rust_string_lossy(tc);
            results.push(serde_json::from_str::<serde_json::Value>(&json).unwrap());
        } else {
            let key = caret_key(step.get("key").and_then(|key| key.as_str()).unwrap());
            let extend = step.get("shift").and_then(serde_json::Value::as_bool) == Some(true);
            let canceled = step.get("canceled").and_then(serde_json::Value::as_bool) == Some(true);
            if !canceled {
                let source = v8::String::new(scope, "window.c").unwrap();
                let control = v8::Script::compile(scope, source, None)
                    .and_then(|script| script.run(scope))
                    .and_then(|value| value.to_object(scope))
                    .unwrap();
                keyboard_control_selection(scope, control, key, extend);
            }
        }
        v8::tc_scope!(let tc, scope);
        let drain = v8::String::new(
            tc,
            "(()=>{let n=100000;while(__tasks.length&&n-->0)__tasks.shift()();})();",
        )
        .unwrap();
        v8::Script::compile(tc, drain, None)
            .and_then(|script| script.run(tc))
            .unwrap();
    }
    reset();
    serde_json::Value::Array(results)
}

/// The committed steps are the ones Chrome ran, and the control is Chrome 158.
#[test]
fn control_is_source_pinned_chrome158() {
    use sha2::{Digest, Sha256};
    let control: serde_json::Value = serde_json::from_str(CONTROL).unwrap();
    assert!(["Chrome/158.0.8127.107", "HeadlessChrome/158.0.8127.107"]
        .contains(&control["browser"].as_str().unwrap()));
    assert_eq!(
        control["stepsSha256"],
        format!("{:x}", Sha256::digest(STEPS.as_bytes()))
    );
}

/// Vertical caret navigation, rendered-line Home/End on a soft-wrapped `<textarea>`, empty lines,
/// line boundaries, non-collapsed Shift extension, emoji / surrogate graphemes and a single-line
/// `<input>`, replayed against the FROZEN Chrome 158 control. Each step's value / selectionStart /
/// selectionEnd / selectionDirection + sorted select + selectionchange events must match Chrome.
#[test]
fn vertical_caret_matches_chrome_158() {
    let control: serde_json::Value = serde_json::from_str(CONTROL).unwrap();
    let geometry = &control["geometry"];
    let actual = run_steps(geometry);
    let expected = control["result"].as_array().unwrap();
    let actual = actual.as_array().unwrap();
    assert_eq!(actual.len(), expected.len(), "step count");
    let mut diffs = Vec::new();
    for (index, (chrome, ours)) in expected.iter().zip(actual).enumerate() {
        if chrome != ours {
            diffs.push(format!(
                "step {index}\n  chrome:  {chrome}\n  binding: {ours}"
            ));
        }
    }
    assert!(diffs.is_empty(), "{}", diffs.join("\n"));
}

/// Install a page, pin the UA font and capture the private scheduler, then run `body` with the
/// installed scope and a geometry seam that answers `provider` (engine script registering the
/// private hook). For the host-outcome coverage of vertical navigation.
fn with_doc(
    provider: &str,
    html: &str,
    body: impl FnOnce(&mut v8::PinScope, v8::Local<v8::Object>),
) {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    assert!(set_computed_font_defaults(context, "monospace", 16.0));
    crate::browser_env::install_with_html_checked(scope, html);
    crate::browser_env::run_js_checked(
        scope,
        "globalThis.__tasks=[];globalThis.setTimeout=callback=>{__tasks.push(callback);return __tasks.length};globalThis.requestAnimationFrame=callback=>setTimeout(()=>callback(0));",
    );
    capture_popover_scheduler(scope);
    if !provider.is_empty() {
        crate::browser_env::run_js_checked(scope, provider);
    }
    let document = {
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "document").unwrap();
        global
            .get(scope, key.into())
            .and_then(|value| value.to_object(scope))
            .unwrap()
    };
    body(scope, document);
    reset();
}

fn key_step(scope: &mut v8::PinScope, source: &str) {
    let code = v8::String::new(scope, source).unwrap();
    v8::Script::compile(scope, code, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("page script failed: {source}"));
}

fn key_read(scope: &mut v8::PinScope, source: &str) -> String {
    let code = v8::String::new(scope, &format!("JSON.stringify({source})")).unwrap();
    v8::Script::compile(scope, code, None)
        .and_then(|script| script.run(scope))
        .unwrap()
        .to_rust_string_lossy(scope)
}

fn key_object<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Object> {
    let code = v8::String::new(scope, source).unwrap();
    v8::Script::compile(scope, code, None)
        .and_then(|script| script.run(scope))
        .and_then(|value| value.to_object(scope))
        .unwrap()
}

/// Host-seam outcomes of vertical navigation: a focused control with live geometry MOVES and keeps
/// its preferred x across repeated Up/Down (sticky x — a down-then-up round trip returns to the
/// start column even from a shorter intermediate line), while a vertical key with no resolvable
/// geometry is the distinct `UnsupportedGeometry` outcome (no seam at all, or a seam that does not
/// own this control), and a stale / unfocused control stays `Rejected`. Horizontal keys and Home/
/// End never report UnsupportedGeometry.
#[test]
fn vertical_navigation_host_outcomes() {
    use KeyboardSelectionOutcome::{Moved, Rejected, Unchanged, UnsupportedGeometry};
    // A seam laying out three rendered lines of unequal width for the textarea `t`, value
    // "aaaabbcccc" (offsets 0..=10), as an explicit flat [x, top, bottom] per offset:
    //   line0 "aaaa" offsets 0,1,2,3 at x 0,10,20,30 (top 0); 4 is line1's first (shared boundary)
    //   line1 "bb"   offsets 4,5       at x 0,10        (top 20); 6 is line2's first
    //   line2 "cccc" offsets 6,7,8,9,10 at x 0,10,20,30,40 (top 40)
    const SEAM: &str = "__tsNs.registerControlCaretGeometry(control => control && control.id === 't' \
        ? [0,0,20, 10,0,20, 20,0,20, 30,0,20, 0,20,40, 10,20,40, 0,40,60, 10,40,60, 20,40,60, 30,40,60, 40,40,60] \
        : null);";
    with_doc(
        SEAM,
        "<textarea id=t>aaaabbcccc</textarea>",
        |scope, _document| {
            key_step(
                scope,
                "window.t=document.getElementById('t');t.focus();t.setSelectionRange(3,3);",
            );
            let t = key_object(scope, "window.t");
            // Caret at offset 3 (line0, x30). Down -> line1 (offsets 4 x0, 5 x10); closest to x30 is
            // offset 5. The preferred x = 30 is remembered.
            assert_eq!(
                keyboard_control_selection(scope, t, CaretKey::ArrowDown, false),
                Moved
            );
            assert_eq!(
                key_read(scope, "[t.selectionStart,t.selectionEnd]"),
                "[5,5]"
            );
            // Down again from the short line1 -> line2, STILL closest to the preferred x 30 -> offset 9
            // (x30), not to line1's landing column 10. This is the sticky preferred x.
            assert_eq!(
                keyboard_control_selection(scope, t, CaretKey::ArrowDown, false),
                Moved
            );
            assert_eq!(
                key_read(scope, "[t.selectionStart,t.selectionEnd]"),
                "[9,9]"
            );
            // Up twice returns to the start column (x30): line1 offset 5, then line0 offset 3.
            assert_eq!(
                keyboard_control_selection(scope, t, CaretKey::ArrowUp, false),
                Moved
            );
            assert_eq!(
                key_read(scope, "[t.selectionStart,t.selectionEnd]"),
                "[5,5]"
            );
            assert_eq!(
                keyboard_control_selection(scope, t, CaretKey::ArrowUp, false),
                Moved
            );
            assert_eq!(
                key_read(scope, "[t.selectionStart,t.selectionEnd]"),
                "[3,3]"
            );
            // A fresh caret resets the preferred x: from offset 0 (x0), Down keeps column 0 -> offset 4.
            key_step(scope, "t.setSelectionRange(0,0);");
            assert_eq!(
                keyboard_control_selection(scope, t, CaretKey::ArrowDown, false),
                Moved
            );
            assert_eq!(
                key_read(scope, "[t.selectionStart,t.selectionEnd]"),
                "[4,4]"
            );
            // Shift+Down extends (non-collapsed), tracking direction forward.
            key_step(scope, "t.setSelectionRange(1,1);");
            assert_eq!(
                keyboard_control_selection(scope, t, CaretKey::ArrowDown, true),
                Moved
            );
            assert_eq!(
                key_read(
                    scope,
                    "[t.selectionStart,t.selectionEnd,t.selectionDirection]"
                ),
                r#"[1,5,"forward"]"#
            );
            // Down at the last line is an in-bounds no-op once the caret is already at the value end.
            key_step(scope, "t.setSelectionRange(10,10);");
            assert_eq!(
                keyboard_control_selection(scope, t, CaretKey::ArrowDown, false),
                Unchanged
            );
            // Home/End on the shared soft-wrap boundary follow the rendered line via the seam.
            key_step(scope, "t.setSelectionRange(2,2);");
            assert_eq!(
                keyboard_control_selection(scope, t, CaretKey::End, false),
                Moved
            );
            assert_eq!(key_read(scope, "t.selectionStart"), "4"); // line0 end = shared boundary 4
            assert_eq!(
                keyboard_control_selection(scope, t, CaretKey::Home, false),
                Moved
            );
            assert_eq!(key_read(scope, "t.selectionStart"), "0"); // affinity keeps the caret on line0
        },
    );
    // No seam at all: a vertical key on a focused control is unsupported (never an invented caret),
    // while a horizontal key still moves and Home/End still work (newline model).
    with_doc("", "<textarea id=t>abc</textarea>", |scope, _document| {
        key_step(
            scope,
            "window.t=document.getElementById('t');t.focus();t.setSelectionRange(1,1);",
        );
        let t = key_object(scope, "window.t");
        assert_eq!(
            keyboard_control_selection(scope, t, CaretKey::ArrowDown, false),
            UnsupportedGeometry
        );
        assert_eq!(
            keyboard_control_selection(scope, t, CaretKey::ArrowUp, true),
            UnsupportedGeometry
        );
        assert_eq!(
            key_read(scope, "[t.selectionStart,t.selectionEnd]"),
            "[1,1]"
        );
        assert_eq!(
            keyboard_control_selection(scope, t, CaretKey::ArrowRight, false),
            Moved
        );
        assert_eq!(
            key_read(scope, "[t.selectionStart,t.selectionEnd]"),
            "[2,2]"
        );
        assert_eq!(
            keyboard_control_selection(scope, t, CaretKey::End, false),
            Moved
        );
        assert_eq!(key_read(scope, "t.selectionStart"), "3");
    });
    // A seam that does not own the addressed control (answers null) is unsupported for vertical, too.
    const FOREIGN_SEAM: &str =
        "__tsNs.registerControlCaretGeometry(control => control.id === 'other' ? [0,0,20] : null);";
    with_doc(
        FOREIGN_SEAM,
        "<textarea id=t>abc</textarea>",
        |scope, _document| {
            key_step(
                scope,
                "window.t=document.getElementById('t');t.focus();t.setSelectionRange(1,1);",
            );
            let t = key_object(scope, "window.t");
            assert_eq!(
                keyboard_control_selection(scope, t, CaretKey::ArrowDown, false),
                UnsupportedGeometry
            );
            // An unfocused / stale control is rejected before geometry is consulted.
            key_step(scope, "t.blur();");
            assert_eq!(
                keyboard_control_selection(scope, t, CaretKey::ArrowDown, false),
                Rejected
            );
        },
    );
}
