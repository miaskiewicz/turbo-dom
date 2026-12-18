//! Branded DragEvent extends MouseEvent (miaskiewicz/turbo-dom#602). `DragEvent` is installed
//! over the existing mouse-event machinery as a real `MouseEvent` subclass: the correct
//! prototype chain, the inherited coordinate / button / modifier surface, and one own member,
//! `dataTransfer`, a readonly `DataTransfer?` kept behind a private record (illegal invocation
//! on a foreign receiver, default null). The committed probe (`drag_event_probe.js`) exercises
//! every branch; the control (`drag_event_chrome158.json`) is its result in branded Chrome
//! 158.0.8127.107 (V8 15.8.62.84) on about:blank, the binding's default document context.
//!
//! The second test is the host-driven integration: a document-owned drag operation
//! (`drag_operation.rs`) associates its operation-owned `DataTransfer` wrapper, the embedder
//! builds a genuine `DragEvent` with it plus mouse coordinates, a guest listener observes the
//! data and the inherited mouse fields, and disassociation revokes the saved wrapper while the
//! event keeps the JS object. No operation handle is ever exposed to page JS.

use super::drag_operation::{
    associate_drag_event, create_drag_operation, disassociate_drag_event, dispose_drag_operation,
    set_drag_access, set_drag_drop_effect, set_drag_effect_allowed, DisposeOutcome,
};
use super::drag_store::{DragAccess, DragLimits};
use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;

/// The whole DragEvent surface the probe captures agrees with Chrome 158, field for field.
#[test]
fn drag_event_matches_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, include_str!("drag_event_probe.js")).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let actual: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("drag_event_chrome158.json")).unwrap();
    use sha2::Digest;
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("drag_event_probe.js"))
        ),
        expected["probeSha256"].as_str().unwrap(),
        "the committed probe is the one Chrome ran"
    );
    assert_eq!(expected["browser"].as_str().unwrap(), "158.0.8127.107");
    // Compare field by field so a divergence names the exact member.
    let actual_map = actual.as_object().unwrap();
    let expected_map = expected["result"].as_object().unwrap();
    for (section, value) in expected_map {
        assert_eq!(actual_map.get(section), Some(value), "section {section}");
    }
    assert_eq!(&actual, &expected["result"]);
    reset();
}

fn eval<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Value> {
    let code = v8::String::new(scope, source).unwrap();
    v8::Script::compile(scope, code, None)
        .unwrap()
        .run(scope)
        .unwrap()
}

fn text(scope: &mut v8::PinScope, source: &str) -> String {
    eval(scope, source).to_rust_string_lossy(scope)
}

fn set_global<'s>(scope: &mut v8::PinScope<'s, '_>, name: &str, value: v8::Local<'s, v8::Value>) {
    let key = v8::String::new(scope, name).unwrap();
    let global = scope.get_current_context().global(scope);
    global.set(scope, key.into(), value);
}

/// A host drag operation drives a genuine `DragEvent`: the operation-owned `DataTransfer`
/// wrapper is the event's `dataTransfer` (the exact object, preserved for the event's life), a
/// listener reads the data and the inherited mouse fields, and disassociation makes the saved
/// wrapper inert while the event keeps the JS object. Page JS never sees the operation handle.
#[test]
fn drag_operation_dispatch_preserves_wrapper_and_mouse_fields() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(
        scope,
        "<!doctype html><body><div id=drop></div></body>",
    );

    // A plain construction's dataTransfer is the init default (null) — the host operation is a
    // separate, host-only concern.
    assert_eq!(
        text(scope, "new DragEvent('dragover').dataTransfer"),
        "null"
    );

    let id = create_drag_operation(
        &[("text/plain".into(), "payload".into())],
        DragLimits::default(),
    )
    .unwrap();
    // drop stage: payload is readable, writes are refused (per the spec access mode).
    set_drag_access(id, DragAccess::ReadOnly).unwrap();
    assert!(set_drag_effect_allowed(id, "copy").is_ok());
    assert!(set_drag_drop_effect(id, "copy").unwrap());

    // The host associates the operation-owned wrapper and attaches it to a genuine DragEvent.
    let wrapper = associate_drag_event(scope, id).unwrap();
    set_global(scope, "__opDt", wrapper.into());
    assert_eq!(text(scope, "__opDt instanceof DataTransfer"), "true");

    // The embedder builds the event with the wrapper and mouse coordinates, dispatches it, and a
    // guest listener observes the payload and the inherited mouse surface.
    let observed = text(
        scope,
        r#"(() => {
          const el = document.getElementById('drop');
          const e = new DragEvent('drop', { dataTransfer: __opDt, clientX: 12, clientY: 34, buttons: 1, button: 0, ctrlKey: true, bubbles: true, cancelable: true });
          globalThis.__savedDt = null;
          let seen = null;
          el.addEventListener('drop', (ev) => {
            globalThis.__savedDt = ev.dataTransfer;
            seen = [
              ev instanceof DragEvent, ev instanceof MouseEvent, ev instanceof UIEvent, ev instanceof Event,
              ev.dataTransfer === __opDt,
              ev.dataTransfer.getData('text/plain'),
              ev.dataTransfer.dropEffect,
              Array.from(ev.dataTransfer.types).join(','),
              ev.clientX, ev.clientY, ev.buttons, ev.button, ev.ctrlKey, ev.which,
              ev.type, ev.isTrusted, ev.target === el, ev.eventPhase,
            ].join('|');
            ev.preventDefault();
          });
          const ret = el.dispatchEvent(e);
          return seen + '||ret=' + ret + '||dp=' + e.defaultPrevented + '||same=' + (e.dataTransfer === __opDt);
        })()"#,
    );
    assert_eq!(
        observed,
        "true|true|true|true|true|payload|copy|text/plain|12|34|1|0|true|1|drop|false|true|2\
         ||ret=false||dp=true||same=true"
    );

    // The host ends the dispatch. The saved wrapper (held by page JS) is revoked: the store is
    // inert, but the JS object is still a live DataTransfer (lifetime preserved, access gone).
    disassociate_drag_event(id).unwrap();
    assert_eq!(text(scope, "__savedDt instanceof DataTransfer"), "true");
    assert_eq!(text(scope, "__savedDt === __opDt"), "true");
    assert_eq!(text(scope, "__savedDt.getData('text/plain')"), "");
    assert_eq!(text(scope, "Array.from(__savedDt.types).length"), "0");
    assert_eq!(text(scope, "__savedDt.dropEffect"), "none");

    // Page JS holds a branded DataTransfer but no operation handle: there is nothing on the
    // wrapper (or the event) that names the operation id.
    assert_eq!(
        text(
            scope,
            "Object.getOwnPropertyNames(__savedDt).length + ',' + (typeof __savedDt.op) + ',' + (typeof __savedDt.epoch)"
        ),
        "0,undefined,undefined"
    );

    // Host-only teardown releases the operation; a second disposal is idempotent.
    assert_eq!(dispose_drag_operation(id), DisposeOutcome::Released);
    assert_eq!(dispose_drag_operation(id), DisposeOutcome::AlreadyGone);
    reset();
}
