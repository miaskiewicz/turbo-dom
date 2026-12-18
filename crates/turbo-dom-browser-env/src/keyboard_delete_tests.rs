//! turbo-surf#542 real-V8 host coverage for the native keyboard-deletion default
//! ([`keyboard_delete_content`]): Backspace / Delete on a focused `<input>`/`<textarea>` fire the
//! Chrome event set (cancelable `beforeinput`, then `input` and `selectionchange`) and NEVER a
//! `select` event — the gap the public `setSelectionRange` seam left for a collapsed caret.
use super::*;
use crate::browser_env::KeyboardDeleteOutcome::{Canceled, Mutated, Unreachable};

/// A focused-control document with a FIFO task queue standing in for the scheduler, so the
/// asynchronously scheduled `selectionchange` / `select` events can be drained and observed. A
/// document-level capture listener logs all four edit/selection event types into `window.ev`
/// (every one bubbles, so it is caught wherever it is dispatched).
fn with_control_doc(html: &str, body: impl FnOnce(&mut v8::PinScope, v8::Local<v8::Object>)) {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    // Pin the UA font to the Chrome 156 control capture, like the editing/selection harnesses.
    assert!(set_computed_font_defaults(context, "Times", 16.0));
    crate::browser_env::install_with_html_checked(scope, html);
    crate::browser_env::run_js_checked(
        scope,
        "globalThis.__tasks=[];globalThis.setTimeout=callback=>{__tasks.push(callback);return __tasks.length};globalThis.requestAnimationFrame=callback=>setTimeout(()=>callback(0));",
    );
    capture_popover_scheduler(scope);
    v8::tc_scope!(let scope, scope);
    let document = {
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "document").unwrap();
        global
            .get(scope, key.into())
            .and_then(|value| value.to_object(scope))
            .unwrap()
    };
    crate::browser_env::run_js_checked(scope, "window.ev=[];for(const ty of['beforeinput','input','selectionchange','select'])document.addEventListener(ty,e=>ev.push(ty),true);");
    body(scope, document);
    reset();
}

/// Run a page script, ignoring its value (positions selection, installs listeners).
fn step(scope: &mut v8::PinScope, source: &str) {
    let code = v8::String::new(scope, source).unwrap();
    v8::Script::compile(scope, code, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("page script failed: {source}"));
}

/// `JSON.stringify(source)` of a page expression.
fn read(scope: &mut v8::PinScope, source: &str) -> String {
    let code = v8::String::new(scope, &format!("JSON.stringify({source})")).unwrap();
    v8::Script::compile(scope, code, None)
        .and_then(|script| script.run(scope))
        .unwrap()
        .to_rust_string_lossy(scope)
}

/// Drain the FIFO task queue so scheduled `selectionchange` / `select` events dispatch.
fn drain(scope: &mut v8::PinScope) {
    scope.perform_microtask_checkpoint();
    step(
        scope,
        "(()=>{let n=100000;while(__tasks.length&&n-->0)__tasks.shift()();})();",
    );
    scope.perform_microtask_checkpoint();
}

/// Position the selection (via the public seams, which schedule their own select/selectionchange),
/// flush those setup events, then clear the log so only the deletion's events are observed.
fn arm(scope: &mut v8::PinScope, setup: &str) {
    step(scope, setup);
    drain(scope);
    step(scope, "ev.length=0;");
}

/// Backspace and Delete at a collapsed caret and over a selection fire Chrome's event set
/// (beforeinput, input, selectionchange) and never a `select` event; the caret ends collapsed at
/// the deletion point.
#[test]
fn keyboard_delete_fires_chrome_events_without_select() {
    with_control_doc(
        "<input id=i value=abcd><textarea id=t>hello</textarea>",
        |scope, document| {
            let input = {
                let code = v8::String::new(scope, "document.getElementById('i')").unwrap();
                v8::Script::compile(scope, code, None)
                    .and_then(|script| script.run(scope))
                    .and_then(|value| value.to_object(scope))
                    .unwrap()
            };
            step(
                scope,
                "window.i=document.getElementById('i');window.t=document.getElementById('t');",
            );

            // Backspace at a collapsed caret deletes the previous grapheme.
            arm(scope, "i.focus();i.setSelectionRange(2,2);");
            assert_eq!(keyboard_delete_content(scope, input, false), Mutated);
            // input + beforeinput fired synchronously; selectionchange is still queued; no select.
            assert_eq!(read(scope, "ev"), r#"["beforeinput","input"]"#);
            drain(scope);
            assert_eq!(
                read(scope, "[i.value,i.selectionStart,i.selectionEnd,ev]"),
                r#"["acd",1,1,["beforeinput","input","selectionchange"]]"#
            );

            // Delete at a collapsed caret deletes the next grapheme.
            arm(scope, "i.setSelectionRange(0,0);");
            assert_eq!(keyboard_delete_content(scope, document, true), Mutated);
            drain(scope);
            assert_eq!(
                read(scope, "[i.value,i.selectionStart,ev]"),
                r#"["cd",0,["beforeinput","input","selectionchange"]]"#
            );

            // A non-collapsed selection is deleted whole (the existing select-free path).
            arm(scope, "t.focus();t.setSelectionRange(1,4);");
            assert_eq!(keyboard_delete_content(scope, document, false), Mutated);
            drain(scope);
            assert_eq!(
                read(scope, "[t.value,t.selectionStart,t.selectionEnd,ev]"),
                r#"["ho",1,1,["beforeinput","input","selectionchange"]]"#
            );
        },
    );
}

/// An astral emoji with a skin-tone modifier is one grapheme cluster (four UTF-16 units) and is
/// deleted as a unit in both directions — the UTF-16/grapheme correctness of the typing path.
#[test]
fn keyboard_delete_removes_an_astral_grapheme_as_one_unit() {
    with_control_doc("<input id=i>", |scope, document| {
        step(scope, "window.i=document.getElementById('i');i.focus();");
        // Backspace over the trailing emoji+modifier (offsets 1..5 of "x👍🏽y").
        arm(
            scope,
            "i.value='x\\u{1F44D}\\u{1F3FD}y';i.setSelectionRange(5,5);",
        );
        assert_eq!(keyboard_delete_content(scope, document, false), Mutated);
        drain(scope);
        assert_eq!(read(scope, "[i.value,i.selectionStart]"), r#"["xy",1]"#);
        // Delete of the leading emoji+modifier (offsets 1..5 again).
        arm(
            scope,
            "i.value='x\\u{1F44D}\\u{1F3FD}y';i.setSelectionRange(1,1);",
        );
        assert_eq!(keyboard_delete_content(scope, document, true), Mutated);
        drain(scope);
        assert_eq!(read(scope, "[i.value,i.selectionStart]"), r#"["xy",1]"#);
    });
}

/// A collapsed-caret no-op (Backspace at offset 0 / Delete at the value end) deletes nothing and
/// dispatches nothing — not even `beforeinput` — matching Chrome.
#[test]
fn keyboard_delete_boundary_noops_delete_and_fire_nothing() {
    with_control_doc("<input id=i value=ab>", |scope, document| {
        step(scope, "window.i=document.getElementById('i');i.focus();");
        arm(scope, "i.setSelectionRange(0,0);");
        assert_eq!(keyboard_delete_content(scope, document, false), Unreachable);
        drain(scope);
        assert_eq!(read(scope, "[i.value,ev]"), r#"["ab",[]]"#);

        arm(scope, "i.setSelectionRange(2,2);");
        assert_eq!(keyboard_delete_content(scope, document, true), Unreachable);
        drain(scope);
        assert_eq!(read(scope, "[i.value,ev]"), r#"["ab",[]]"#);
    });
}

/// A `beforeinput` listener that calls `preventDefault()` cancels the deletion: the value is
/// unchanged and the outcome is [`KeyboardDeleteOutcome::Canceled`].
#[test]
fn keyboard_delete_beforeinput_preventdefault_cancels() {
    with_control_doc("<input id=i value=abc>", |scope, document| {
        step(scope, "window.i=document.getElementById('i');i.focus();i.addEventListener('beforeinput',e=>e.preventDefault(),{once:true});");
        arm(scope, "i.setSelectionRange(2,2);");
        assert_eq!(keyboard_delete_content(scope, document, false), Canceled);
        assert_eq!(read(scope, "i.value"), r#""abc""#);
    });
}

/// The control is re-resolved live after `beforeinput`: a listener that moves focus to another
/// control deletes from the newly focused one (and a listener that removes the control leaves
/// nothing to edit).
#[test]
fn keyboard_delete_reresolves_the_live_control() {
    // A beforeinput handler moves focus to another input: the delete re-binds to it.
    with_control_doc(
        "<input id=i value=abc><input id=j value=xyz>",
        |scope, document| {
            step(scope, "window.i=document.getElementById('i');window.j=document.getElementById('j');i.focus();i.addEventListener('beforeinput',()=>{j.focus();j.setSelectionRange(2,2);},{once:true});");
            arm(
                scope,
                "i.setSelectionRange(2,2);j.setSelectionRange(2,2);i.focus();",
            );
            assert_eq!(keyboard_delete_content(scope, document, false), Mutated);
            drain(scope);
            assert_eq!(
                read(scope, "[i.value,j.value,document.activeElement.id]"),
                r#"["abc","xz","j"]"#
            );
        },
    );
    // A beforeinput handler that removes the control leaves nothing to edit.
    with_control_doc("<input id=i value=abc>", |scope, document| {
        step(scope, "const i=document.getElementById('i');i.focus();i.setSelectionRange(2,2);i.addEventListener('beforeinput',()=>i.remove(),{once:true});");
        assert_eq!(keyboard_delete_content(scope, document, false), Unreachable);
        assert_eq!(read(scope, "document.querySelector('input')"), "null");
    });
}

/// With no focused editable text control — nothing focused, or a readonly control — the deletion
/// is unreachable and nothing is dispatched.
#[test]
fn keyboard_delete_needs_a_focused_editable_control() {
    with_control_doc("<input id=i value=abc readonly>", |scope, document| {
        // Nothing focused.
        assert_eq!(keyboard_delete_content(scope, document, false), Unreachable);
        // A readonly control is focused but not editable.
        step(
            scope,
            "const i=document.getElementById('i');i.focus();i.setSelectionRange(1,1);",
        );
        drain(scope);
        step(scope, "ev.length=0;");
        assert_eq!(keyboard_delete_content(scope, document, false), Unreachable);
        drain(scope);
        assert_eq!(
            read(scope, "[document.getElementById('i').value,ev]"),
            r#"["abc",[]]"#
        );
    });
}
