use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;
use sha2::{Digest, Sha256};

/// Run an async committed probe against the binding with a FIFO task queue standing in for
/// setTimeout/requestAnimationFrame, and return the resolved JSON value.
fn run_probe(probe: &str, prelude: &str) -> serde_json::Value {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    // Pin the UA font to the macOS Chrome 156 control capture ("Times"/16px) so the
    // caret/text model's computed-font-dependent values match on every host.
    assert!(set_computed_font_defaults(context, "Times", 16.0));
    crate::browser_env::install_with_html_checked(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
    );
    crate::browser_env::run_js_checked(
        scope,
        "globalThis.__tasks=[];globalThis.setTimeout=callback=>{__tasks.push(callback);return __tasks.length};globalThis.requestAnimationFrame=callback=>setTimeout(()=>callback(0));globalThis.queueMicrotask??=callback=>{Promise.resolve().then(callback)};",
    );
    capture_popover_scheduler(scope);
    crate::browser_env::run_js_checked(scope, prelude);
    let source = format!(
        "Promise.resolve({}).then(JSON.stringify)",
        probe.trim().trim_end_matches(';')
    );
    let source = v8::String::new(scope, &source).unwrap();
    v8::tc_scope!(let scope, scope);
    let promise = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .and_then(|value| v8::Local::<v8::Promise>::try_from(value).ok())
        .unwrap_or_else(|| panic!("probe threw: {}", thrown(scope.exception(), scope)));
    // The probes settle within their microtasks: no queued task ever has to run.
    scope.perform_microtask_checkpoint();
    let value = promise.result(scope).to_rust_string_lossy(scope);
    assert_eq!(promise.state(), v8::PromiseState::Fulfilled, "{value}");
    reset();
    serde_json::from_str(&value).unwrap()
}

/// Collect every differing subtree as (path, chrome, binding), stopping at known-gap paths. Fixture
/// case lists are `[label, result]` pairs and are addressed by label.
fn differences(
    path: &str,
    chrome: &serde_json::Value,
    ours: &serde_json::Value,
    gaps: &[(&str, serde_json::Value, &str)],
    out: &mut Vec<(String, serde_json::Value, serde_json::Value)>,
) {
    use serde_json::Value;
    if gaps.iter().any(|gap| gap.0 == path) {
        if chrome != ours {
            out.push((path.to_string(), chrome.clone(), ours.clone()));
        }
        return;
    }
    match (chrome, ours) {
        (Value::Object(a), Value::Object(b)) if a.len() == b.len() => {
            for (key, value) in a {
                match b.get(key) {
                    Some(other) => differences(&format!("{path}/{key}"), value, other, gaps, out),
                    None => out.push((format!("{path}/{key}"), value.clone(), Value::Null)),
                }
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (index, (x, y)) in a.iter().zip(b).enumerate() {
                let label = match (x.get(0), x.as_array().map(|row| row.len())) {
                    (Some(Value::String(label)), Some(2)) if path.ends_with("/cases") => {
                        label.clone()
                    }
                    _ => index.to_string(),
                };
                differences(&format!("{path}/{label}"), x, y, gaps, out);
            }
        }
        _ if chrome != ours => out.push((path.to_string(), chrome.clone(), ours.clone())),
        _ => {}
    }
}

/// Compare a probe with its Chrome 156 control. Each known gap is pinned to the binding's exact
/// current value, so a gap that closes (or regresses differently) fails until the pin is updated.
fn assert_matches_control(
    probe: &str,
    fixture: &str,
    known_gaps: &[(&str, serde_json::Value, &str)],
) {
    let control: serde_json::Value = serde_json::from_str(fixture).unwrap();
    assert_eq!(control["browser"], "Chrome/156.0.8078.47");
    assert_eq!(control["v8"], "15.6.75.19");
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    let actual = run_probe(probe, "");
    let mut found = Vec::new();
    differences("", &control["result"], &actual, known_gaps, &mut found);
    assert_eq!(triage(&found, known_gaps), Vec::<String>::new());
}

/// The found differences that are not a known gap at its pinned binding value, then the
/// known gaps that no longer differ.
fn triage(
    found: &[(String, serde_json::Value, serde_json::Value)],
    known_gaps: &[(&str, serde_json::Value, &str)],
) -> Vec<String> {
    let mut out = Vec::new();
    for (path, chrome, ours) in found {
        let pinned = known_gaps.iter().find(|gap| gap.0 == path);
        if pinned.is_none_or(|(_, pinned, _)| pinned != ours) {
            out.push(format!("{path}\n  chrome:  {chrome}\n  binding: {ours}"));
        }
    }
    for gap in known_gaps {
        if !found.iter().any(|(path, _, _)| path == gap.0) {
            out.push(format!(
                "known gap {} now matches Chrome: remove the pin",
                gap.0
            ));
        }
    }
    out
}

#[test]
fn compare_helpers_report_differences_changed_pins_and_closed_gaps() {
    use serde_json::json;
    let mut found = Vec::new();
    // A key missing from the binding's object of the same size is reported as null.
    differences(
        "",
        &json!({"a": 1, "b": [["x", 2]]}),
        &json!({"a": 1, "c": 0}),
        &[],
        &mut found,
    );
    assert_eq!(
        found,
        vec![("/b".to_owned(), json!([["x", 2]]), json!(null))]
    );
    let found = vec![
        ("/a".to_owned(), json!(1), json!(2)),
        ("/b".to_owned(), json!(3), json!(4)),
    ];
    let gaps = [
        ("/a", json!(2), "pinned"),
        ("/b", json!(5), "stale pin"),
        ("/c", json!(0), "closed"),
    ];
    assert_eq!(
        triage(&found, &gaps),
        vec![
            "/b\n  chrome:  3\n  binding: 4".to_owned(),
            "known gap /c now matches Chrome: remove the pin".to_owned(),
        ]
    );
}

/// execCommand / queryCommand* over a fixture matrix captured in a fresh headless Chrome 156 profile
/// with scripts/invokers-chrome-control.mjs: return values, the resulting DOM and selection, the
/// trusted event logs, query states and values, undo/redo coalescing and focused text controls.
#[test]
fn editing_matches_chrome_156() {
    assert_matches_control(
        include_str!("editing_probe.js"),
        include_str!("editing_chrome156.json"),
        &[
            (
                "/selectionDuringInput/1",
                serde_json::json!(2),
                "Blink's SelectionEditor shifts a caret at an insertion offset past inserted text before \
                 `input` fires; the binding's Selection range follows live-Range rules and stays put",
            ),
        ],
    );
}

/// Trusted user input into a FOCUSED <input>/<textarea> (turbo-dom#603): Chrome's typing path
/// fires a cancelable beforeinput then edits the control's plain-text value and fires input,
/// re-binding to the live focused control across focus/removal/editability changes made during
/// beforeinput. Replayed against a FROZEN headless Chrome 158 control captured with the shared
/// scripts/editing-input-chrome-control.mjs collector (real CDP Input.insertText / key events).
#[test]
fn trusted_control_input_matches_chrome_158() {
    let steps = include_str!("editing_control_steps.json");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("editing_control_chrome158.json")).unwrap();
    assert!(["Chrome/158.0.8127.107", "HeadlessChrome/158.0.8127.107"]
        .contains(&control["browser"].as_str().unwrap()));
    assert_eq!(
        control["stepsSha256"],
        format!("{:x}", Sha256::digest(steps.as_bytes()))
    );
    // CDP Input.insertText on a readonly <input> dispatches a cancelable beforeinput before the
    // readonly check (no edit, no input); the binding treats a readonly control as unreachable and
    // dispatches nothing — matching real keyboard typing and Chrome's own readonly Backspace
    // (result[18], no events). Only the lone readonly-insertText beforeinput differs.
    let gaps: &[(&str, serde_json::Value, &str)] = &[(
        "/17/4",
        serde_json::json!([]),
        "readonly <input> insertText: Chrome dispatches a lone beforeinput via CDP Input.insertText; \
         the binding dispatches nothing for a readonly control",
    )];
    let actual = run_input_steps(&serde_json::from_str(steps).unwrap());
    let mut found = Vec::new();
    differences("", &control["result"], &actual, gaps, &mut found);
    assert_eq!(triage(&found, gaps), Vec::<String>::new());
}

/// Install a page, pin the UA font, and run `body` with the installed `document` object and a
/// scope; for the turbo-dom#603 focused-control host tests.
fn with_control_doc(html: &str, body: impl FnOnce(&mut v8::PinScope, v8::Local<v8::Object>)) {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    assert!(set_computed_font_defaults(context, "Times", 16.0));
    crate::browser_env::install_with_html_checked(scope, html);
    v8::tc_scope!(let scope, scope);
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

/// Run a page script (ignoring its value); used to position selection and install listeners.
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

/// turbo-dom#603 real-V8 host coverage: trusted editing into a focused <input>/<textarea> through
/// the embedder entry point, and the three-way outcome across cancellation, focus/ownership,
/// removal and type/editability changes made during `beforeinput`. Every new branch of
/// userInputControl / runControlCommand and the Rust outcome mapping is exercised.
#[test]
fn trusted_input_edits_focused_text_controls() {
    use crate::browser_env::EditingInputOutcome::{Canceled, Mutated, Unreachable};
    // Insertion, replacement and both deletions in a focused <input>, firing beforeinput + input.
    with_control_doc(
        "<input id=i value=abc><textarea id=t>hi</textarea><input id=j value=zz>",
        |scope, document| {
            step(
                scope,
                "window.ev=[];for(const ty of['beforeinput','input'])document.addEventListener(ty,e=>ev.push(ty[0]+':'+e.target.id+':'+(e.inputType||'')+':'+e.data),true);\
                 window.i=document.getElementById('i');window.t=document.getElementById('t');window.j=document.getElementById('j');\
                 i.focus();i.setSelectionRange(1,1);",
            );
            // insertText at a collapsed caret.
            assert_eq!(
                editing_user_input_outcome(scope, document, "insertText", Some("x")),
                Mutated
            );
            assert_eq!(
                read(scope, "[i.value,ev]"),
                r#"["axbc",["b:i:insertText:x","i:i:insertText:x"]]"#
            );
            // insertText over a selection replaces it.
            step(scope, "ev.length=0;i.setSelectionRange(1,3);");
            assert!(editing_user_input(
                scope,
                document,
                "insertText",
                Some("YZ")
            ));
            assert_eq!(read(scope, "i.value"), r#""aYZc""#);
            // Backward then forward deletion.
            step(scope, "ev.length=0;i.setSelectionRange(3,3);");
            assert_eq!(
                editing_user_input_outcome(scope, document, "deleteContentBackward", None),
                Mutated
            );
            assert_eq!(read(scope, "i.value"), r#""aYc""#);
            step(scope, "i.setSelectionRange(0,0);");
            assert_eq!(
                editing_user_input_outcome(scope, document, "deleteContentForward", None),
                Mutated
            );
            assert_eq!(read(scope, "i.value"), r#""Yc""#);
            // Backspace at the start is a reached no-op (beforeinput fires, nothing edited).
            step(scope, "ev.length=0;i.setSelectionRange(0,0);");
            assert_eq!(
                editing_user_input_outcome(scope, document, "deleteContentBackward", None),
                Mutated
            );
            assert_eq!(
                read(scope, "[i.value,ev]"),
                r#"["Yc",["b:i:deleteContentBackward:null"]]"#
            );
            // A focused <textarea>: multiline insert then deletions.
            step(scope, "ev.length=0;t.focus();t.setSelectionRange(2,2);");
            assert_eq!(
                editing_user_input_outcome(scope, document, "insertText", Some("a\nb")),
                Mutated
            );
            assert_eq!(read(scope, "t.value"), r#""hia\nb""#);
            assert_eq!(
                editing_user_input_outcome(scope, document, "deleteContentBackward", None),
                Mutated
            );
            assert_eq!(read(scope, "t.value"), r#""hia\n""#);
            step(scope, "t.setSelectionRange(0,0);");
            assert_eq!(
                editing_user_input_outcome(scope, document, "deleteContentForward", None),
                Mutated
            );
            assert_eq!(read(scope, "t.value"), r#""ia\n""#);
        },
    );
    // Guest cancels the cancelable beforeinput: nothing edited.
    with_control_doc("<input id=i value=abc>", |scope, document| {
        step(scope, "const i=document.getElementById('i');i.focus();i.setSelectionRange(1,1);i.addEventListener('beforeinput',e=>e.preventDefault(),{once:true});");
        assert_eq!(
            editing_user_input_outcome(scope, document, "insertText", Some("x")),
            Canceled
        );
        assert_eq!(
            read(scope, "document.getElementById('i').value"),
            r#""abc""#
        );
    });
    // readonly / disabled controls are unreachable (nothing dispatched, nothing edited).
    with_control_doc(
        "<input id=i value=abc readonly><input id=d value=q disabled>",
        |scope, document| {
            step(scope, "window.ev=[];document.addEventListener('beforeinput',e=>ev.push(e.target.id),true);const i=document.getElementById('i');i.focus();i.setSelectionRange(1,1);");
            assert_eq!(
                editing_user_input_outcome(scope, document, "insertText", Some("x")),
                Unreachable
            );
            assert_eq!(
                read(scope, "[document.getElementById('i').value,ev]"),
                r#"["abc",[]]"#
            );
        },
    );
    // An unsupported input type, and insertText with no data, are unreachable.
    with_control_doc("<input id=i value=abc>", |scope, document| {
        step(
            scope,
            "const i=document.getElementById('i');i.focus();i.setSelectionRange(1,1);",
        );
        assert_eq!(
            editing_user_input_outcome(scope, document, "insertFromPaste", Some("x")),
            Unreachable
        );
        assert_eq!(
            editing_user_input_outcome(scope, document, "insertText", None),
            Unreachable
        );
        assert_eq!(
            read(scope, "document.getElementById('i').value"),
            r#""abc""#
        );
    });
    // A beforeinput listener that moves focus to another control: Chrome edits the newly focused
    // control (the edit re-binds to the live focused control), not the original.
    with_control_doc(
        "<input id=i value=abc><input id=j value=zz>",
        |scope, document| {
            step(scope, "const i=document.getElementById('i'),j=document.getElementById('j');i.focus();i.setSelectionRange(1,1);j.setSelectionRange(0,0);i.addEventListener('beforeinput',()=>{j.focus();j.setSelectionRange(0,0);},{once:true});");
            assert_eq!(
                editing_user_input_outcome(scope, document, "insertText", Some("D")),
                Mutated
            );
            assert_eq!(
                read(scope, "[i.value,j.value,document.activeElement.id]"),
                r#"["abc","Dzz","j"]"#
            );
        },
    );
    // A beforeinput listener that removes the control: the target is stale, nothing is edited.
    with_control_doc("<input id=i value=abc>", |scope, document| {
        step(scope, "const i=document.getElementById('i');i.focus();i.setSelectionRange(1,1);i.addEventListener('beforeinput',()=>i.remove(),{once:true});");
        assert_eq!(
            editing_user_input_outcome(scope, document, "insertText", Some("x")),
            Unreachable
        );
        assert_eq!(read(scope, "document.querySelector('input')"), "null");
    });
    // A beforeinput listener that makes the control readonly, or changes its type away from a text
    // control: the live target is no longer an editable text control, so nothing is edited.
    with_control_doc("<input id=i value=abc>", |scope, document| {
        step(scope, "const i=document.getElementById('i');i.focus();i.setSelectionRange(1,1);i.addEventListener('beforeinput',()=>{i.readOnly=true;},{once:true});");
        assert_eq!(
            editing_user_input_outcome(scope, document, "insertText", Some("x")),
            Unreachable
        );
        assert_eq!(
            read(scope, "document.getElementById('i').value"),
            r#""abc""#
        );
    });
    with_control_doc("<input id=i value=abc>", |scope, document| {
        step(scope, "const i=document.getElementById('i');i.focus();i.setSelectionRange(1,1);i.addEventListener('beforeinput',()=>{i.type='checkbox';},{once:true});");
        assert_eq!(
            editing_user_input_outcome(scope, document, "insertText", Some("x")),
            Unreachable
        );
    });
}

/// turbo-surf#568: the typing/insert editing seam adjusts a focused control's `createValueRange`
/// OpaqueRanges the same way the delete/replace seam already does (Chrome's text-control value
/// ranges follow every value edit, not just deletions), and it never fires a `select` event.
/// Covers both `editStart`/`editEnd` branches of `controlEdit`: an insert/replace (the pre-edit
/// selection) and a delete (the deleted range `change[2]`), asserting the delete path adjusts the
/// range exactly once (not doubly, which would happen if the delete reached both seams).
#[test]
fn typing_keeps_value_ranges() {
    // Insert branch: typing "XY" over the selection (2,5) of "hello world" yields "heXY world",
    // caret (4,4), and a value range created at (6,11) follows to (5,10) — no `select` event.
    with_control_doc("<input id=i value='hello world'>", |scope, document| {
        step(
            scope,
            "window.i=document.getElementById('i');window.sel=0;\
             i.focus();i.setSelectionRange(2,5);window.r=i.createValueRange(6,11);\
             i.addEventListener('select',()=>sel++);",
        );
        assert!(editing_user_input(
            scope,
            document,
            "insertText",
            Some("XY")
        ));
        assert_eq!(
            read(
                scope,
                "[i.value,i.selectionStart,i.selectionEnd,r.startOffset,r.endOffset,sel]"
            ),
            r#"["heXY world",4,4,5,10,0]"#
        );
    });
    // Delete branch: deleting the selection (2,5) of "hello world" yields "he world", and the
    // value range (6,11) follows to (3,8), adjusted once (change[2] = [2,5]) — no `select` event.
    with_control_doc("<input id=i value='hello world'>", |scope, document| {
        step(
            scope,
            "window.i=document.getElementById('i');window.sel=0;\
             i.focus();i.setSelectionRange(2,5);window.r=i.createValueRange(6,11);\
             i.addEventListener('select',()=>sel++);",
        );
        assert!(editing_user_input(
            scope,
            document,
            "deleteContentBackward",
            None
        ));
        assert_eq!(
            read(
                scope,
                "[i.value,i.selectionStart,i.selectionEnd,r.startOffset,r.endOffset,sel]"
            ),
            r#"["he world",2,2,3,8,0]"#
        );
    });
}

/// turbo-surf#568 (host_input.rs::typing_keeps_value_ranges_and_fires_no_select_events): the
/// typing/insert editing seam restores the caret through the select-FREE range set, so — like
/// Chrome — it fires NO `select` event, while the value-range splice from f7ef0a92 still holds.
/// Unlike `typing_keeps_value_ranges` above, this DRAINS the async scheduler (`Native('schedule')`
/// → the captured `setTimeout`, a FIFO `__tasks` queue) before counting events: without the drain
/// the scheduled `select` tasks never run, so a pre-fix regression reads 0 falsely. A final
/// `execCommand('selectAll')` case proves the explicit select-all command is NOT over-suppressed
/// (it still fires `select`), and a `deleteContentBackward` case proves deletes stay select-free.
#[test]
fn typing_keeps_value_ranges_and_fires_no_select_events() {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    assert!(set_computed_font_defaults(context, "Times", 16.0));
    crate::browser_env::install_with_html_checked(
        scope,
        "<!doctype html><html><head></head><body>\
         <input id=q value='hello world'><textarea id=t>hello world</textarea></body></html>",
    );
    // FIFO task queue standing in for the scheduler, then capture it so `Native('schedule')` routes
    // the async `select` / `selectionchange` tasks into `__tasks` for draining.
    crate::browser_env::run_js_checked(
        scope,
        "globalThis.__tasks=[];globalThis.setTimeout=callback=>{__tasks.push(callback);return __tasks.length};globalThis.requestAnimationFrame=callback=>setTimeout(()=>callback(0));",
    );
    capture_popover_scheduler(scope);
    let document = {
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "document").unwrap();
        global
            .get(scope, key.into())
            .and_then(|value| value.to_object(scope))
            .unwrap()
    };
    // Log every select / selectionchange on BOTH controls (prefixed by control id), the way surf's
    // host_input.rs test does, so we can assert zero `select` and tolerate `selectionchange`.
    step(
        scope,
        "window.q=document.getElementById('q');window.t=document.getElementById('t');window.log=[];\
         for(const el of[q,t]){\
           el.addEventListener('select',()=>log.push(el.id+':select'));\
           el.addEventListener('selectionchange',()=>log.push(el.id+':selectionchange'));\
         }",
    );
    // Drain the FIFO queue so scheduled events dispatch; flush microtasks around it.
    let drain = |scope: &mut v8::PinScope| {
        scope.perform_microtask_checkpoint();
        step(
            scope,
            "(()=>{let n=100000;while(__tasks.length&&n-->0)__tasks.shift()();})();",
        );
        scope.perform_microtask_checkpoint();
    };

    // --- <input>: type "XY" over the selection (2,5) of "hello world" -------------------------
    step(
        scope,
        "q.focus();q.setSelectionRange(2,5);window.r=q.createValueRange(6,11);",
    );
    drain(scope); // flush the setup setSelectionRange's own select/selectionchange
    step(scope, "log.length=0;");
    assert!(editing_user_input(
        scope,
        document,
        "insertText",
        Some("XY")
    ));
    drain(scope);
    // Value "heXY world", caret (4,4), the value range (6,11) follows to (5,10); zero `select`.
    assert_eq!(
        read(scope, "[q.value,q.selectionStart,q.selectionEnd,r.startOffset,r.endOffset,log.filter(e=>e.endsWith(':select')).length]"),
        r#"["heXY world",4,4,5,10,0]"#
    );

    // --- <textarea>: the same edit, same select-free contract ---------------------------------
    step(
        scope,
        "t.focus();t.setSelectionRange(2,5);window.rt=t.createValueRange(6,11);",
    );
    drain(scope);
    step(scope, "log.length=0;");
    assert!(editing_user_input(
        scope,
        document,
        "insertText",
        Some("XY")
    ));
    drain(scope);
    assert_eq!(
        read(scope, "[t.value,t.selectionStart,t.selectionEnd,rt.startOffset,rt.endOffset,log.filter(e=>e.endsWith(':select')).length]"),
        r#"["heXY world",4,4,5,10,0]"#
    );

    // --- deleteContentBackward stays select-free and still adjusts the value range ------------
    step(
        scope,
        "q.value='hello world';q.focus();q.setSelectionRange(2,5);window.rd=q.createValueRange(6,11);",
    );
    drain(scope);
    step(scope, "log.length=0;");
    assert!(editing_user_input(
        scope,
        document,
        "deleteContentBackward",
        None
    ));
    drain(scope);
    assert_eq!(
        read(scope, "[q.value,q.selectionStart,q.selectionEnd,rd.startOffset,rd.endOffset,log.filter(e=>e.endsWith(':select')).length]"),
        r#"["he world",2,2,3,8,0]"#
    );

    // --- execCommand('selectAll') DOES fire select (not over-suppressed) ----------------------
    step(
        scope,
        "q.value='hello world';q.focus();q.setSelectionRange(0,0);",
    );
    drain(scope);
    step(scope, "log.length=0;document.execCommand('selectAll');");
    drain(scope);
    // Chrome fires `select` for the explicit select-all command; at least one landed on #q.
    assert_eq!(
        read(
            scope,
            "[q.selectionStart,q.selectionEnd,log.filter(e=>e==='q:select').length>=1]"
        ),
        r#"[0,11,true]"#
    );
    reset();
}

/// EditContext, its event interfaces, HTMLElement.editContext and ariaNotify against Chrome 156.
#[test]
fn edit_context_matches_chrome_156() {
    assert_matches_control(
        include_str!("edit_context_probe.js"),
        include_str!("edit_context_chrome156.json"),
        &[],
    );
}

#[test]
fn edit_context_bounds_share_branded_geometry_and_copy_values() {
    assert_eq!(
        run_probe(
            r#"(() => {
            const context = new EditContext(), rect = new DOMRect(1, 2, -3, -4);
            context.updateCharacterBounds(7, [rect]);
            rect.x = 9;
            const copy = context.characterBounds()[0];
            const rejected = [];
            for (const value of [new DOMRectReadOnly(), Object.create(DOMRect.prototype), new Proxy(rect, {})]) {
                try { context.updateControlBounds(value); rejected.push(false); }
                catch (error) { rejected.push(error instanceof TypeError); }
            }
            return [rect instanceof DOMRectReadOnly, copy instanceof DOMRect, copy.toJSON(), rect.x,
                context.characterBoundsRangeStart, rejected, DOMRect.fromRect({width: 8}).width];
        })()"#,
            ""
        ),
        serde_json::json!([true, true, {"x":1,"y":2,"width":-3,"height":-4,"top":-2,"right":1,"bottom":2,"left":-2}, 9, 7, [true,true,true], 8])
    );
}

#[test]
fn edit_context_bounds_never_call_page_geometry_accessors() {
    assert_eq!(
        run_probe(
            r#"(() => {
        const context = new EditContext(), rect = new DOMRect(1,2,3,4), NativeRect = DOMRect;
        let calls = 0;
        const poison = () => { calls++; throw Error('page geometry'); };
        for (const prototype of [DOMRect.prototype, DOMRectReadOnly.prototype]) {
            for (const name of ['x','y','width','height']) Object.defineProperty(prototype, name, {get:poison,set:poison,configurable:true});
        }
        globalThis.DOMRect = globalThis.DOMRectReadOnly = poison;
        globalThis['turbo-surf.geometry.factory'] = poison;
        context.updateControlBounds(rect); context.updateSelectionBounds(rect);
        context.updateCharacterBounds(0, [rect]);
        const copy = context.characterBounds()[0];
        return [calls, copy instanceof NativeRect, NativeRect.prototype.toJSON.call(copy)];
    })()"#,
            ""
        ),
        serde_json::json!([0,true,{"x":1,"y":2,"width":3,"height":4,"top":2,"right":4,"bottom":6,"left":1}])
    );
}

fn geometry_test_record<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let object = v8::Local::<v8::Object>::try_from(args.get(0)).unwrap();
    if args.length() == 2 {
        rv.set_bool(set_interface_record(scope, object, args.get(1)));
    } else if let Some(record) = get_interface_record(scope, object) {
        rv.set(record);
    }
}

#[test]
fn edit_context_bounds_use_private_host_geometry_records_and_factory() {
    with_control_doc("<!doctype html><body></body>", |scope, _| {
        let global = scope.get_current_context().global(scope);
        bind_method(scope, global, "__testGeometryRecord", geometry_test_record);
        let factory = run_engine_script(scope, r#"
            const record = globalThis.__testGeometryRecord; delete globalThis.__testGeometryRecord;
            const create = Object.create;
            const prototype = Object.create(null);
            for (const name of ['x','y','width','height']) Object.defineProperty(prototype,name,{get(){throw Error('page getter')},set(){throw Error('page setter')}});
            const factory = (x,y,width,height,readOnly) => {
                const object = create(prototype);
                record(object,{__proto__:null,kind:readOnly?'DOMRectReadOnly':'DOMRect',x,y,width,height});
                return object;
            };
            globalThis.hostRect = factory(1,2,3,4);
            globalThis.hostReadOnly = factory(1,2,3,4,true);
            globalThis.hostPrototype = prototype;
            return factory;
        "#).unwrap();
        let name = v8::String::new(scope, "turbo-surf.geometry.factory").unwrap();
        let key = v8::Private::for_api(scope, Some(name));
        assert_eq!(global.set_private(scope, key, factory), Some(true));
        let foreign = {
            let context = v8::Context::new(scope, Default::default());
            let scope = &mut v8::ContextScope::new(scope, context);
            let object = v8::Object::new(scope);
            let record = v8::Object::new(scope);
            let kind = v8::String::new(scope, "DOMRect").unwrap();
            set_prop(scope, record, "kind", kind.into());
            for (name, value) in [("x", 9), ("y", 8), ("width", 7), ("height", 6)] {
                let value = v8::Integer::new(scope, value);
                set_prop(scope, record, name, value.into());
            }
            assert!(set_interface_record(scope, object, record.into()));
            object
        };
        set_prop(scope, global, "foreignRect", foreign.into());

        assert_eq!(
            read(
                scope,
                r#"(() => {
            const context = new EditContext();
            context.updateControlBounds(hostRect); context.updateSelectionBounds(hostRect);
            context.updateCharacterBounds(3,[hostRect, foreignRect]);
            const [copy, foreignCopy] = context.characterBounds();
            globalThis.foreignCopy = foreignCopy;
            const failures=[];
            for (const object of [hostReadOnly,Object.create(hostPrototype),new Proxy(hostRect,{})]) {
                try {context.updateControlBounds(object);failures.push(false)}catch(error){failures.push(error instanceof TypeError)}
            }
            return [Object.getPrototypeOf(copy)===hostPrototype, copy!==hostRect, failures];
        })()"#
            ),
            "[true,true,[true,true,true]]"
        );
        let copy = get_prop(scope, global, "foreignCopy")
            .unwrap()
            .to_object(scope)
            .unwrap();
        let record = get_interface_record(scope, copy)
            .unwrap()
            .to_object(scope)
            .unwrap();
        for (name, value) in [("x", 9), ("y", 8), ("width", 7), ("height", 6)] {
            assert_eq!(
                get_prop(scope, record, name).unwrap().int32_value(scope),
                Some(value)
            );
        }
    });
}

/// Replay trusted-input steps: `eval` steps run as global scripts (like CDP Runtime.evaluate) and
/// record their JSON completion value; `insertText` / `key` steps drive the embedder input entry.
fn run_input_steps(steps: &serde_json::Value) -> serde_json::Value {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    // Pin the UA font to the macOS Chrome 156 control capture ("Times"/16px) so the
    // caret/text model's computed-font-dependent values match on every host.
    assert!(set_computed_font_defaults(context, "Times", 16.0));
    crate::browser_env::install_with_html_checked(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
    );
    let mut results = Vec::new();
    for step in steps.as_array().unwrap() {
        if let Some(code) = step.get("eval").and_then(|code| code.as_str()) {
            v8::tc_scope!(let tc, scope);
            let source = v8::String::new(tc, code).unwrap();
            let value = v8::Script::compile(tc, source, None)
                .and_then(|script| script.run(tc))
                .unwrap_or_else(|| panic!("step threw: {}", thrown(tc.exception(), tc)));
            let json = v8::json::stringify(tc, value)
                .unwrap()
                .to_rust_string_lossy(tc);
            results.push(serde_json::from_str::<serde_json::Value>(&json).unwrap());
            continue;
        }
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "document").unwrap();
        let document = global
            .get(scope, key.into())
            .and_then(|value| value.to_object(scope))
            .unwrap();
        match (
            step.get("insertText"),
            step.get("key").and_then(|key| key.as_str()),
        ) {
            (Some(text), _) => {
                editing_user_input(scope, document, "insertText", text.as_str());
            }
            (None, Some("Backspace")) => {
                editing_user_input(scope, document, "deleteContentBackward", None);
            }
            (None, key) => {
                assert_eq!(key, Some("Delete"), "unknown step {step}");
                editing_user_input(scope, document, "deleteContentForward", None);
            }
        }
    }
    reset();
    serde_json::Value::Array(results)
}

/// Trusted user input (Chrome's typing path: cancelable beforeinput with target ranges, the typing
/// command and input; EditContext textupdate) replayed against a headless Chrome 156 control driven
/// by real CDP input through scripts/editing-input-chrome-control.mjs. Keyboard events are the
/// embedder driver's own; Chrome's deprecated textInput event is not part of the comparison.
#[test]
fn trusted_input_matches_chrome_156() {
    let steps = include_str!("editing_input_steps.json");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("editing_input_chrome156.json")).unwrap();
    // The frozen headless shell (the same 156.0.8078.47 build) reports itself as HeadlessChrome.
    assert!(["Chrome/156.0.8078.47", "HeadlessChrome/156.0.8078.47"]
        .contains(&control["browser"].as_str().unwrap()));
    assert_eq!(
        control["stepsSha256"],
        format!("{:x}", Sha256::digest(steps.as_bytes()))
    );
    let actual = run_input_steps(&serde_json::from_str(steps).unwrap());
    let mut found = Vec::new();
    differences("", &control["result"], &actual, &[], &mut found);
    let report: Vec<String> = found
        .iter()
        .map(|(path, chrome, ours)| format!("{path}\n  chrome:  {chrome}\n  binding: {ours}"))
        .collect();
    assert!(report.is_empty(), "{}", report.join("\n"));
}

/// Commands run on primordials captured at install: guest replacements of DOM, Selection, event and
/// prototype members cannot reshape the edit, suppress the trusted input event or forge its data.
#[test]
fn editing_ignores_guest_replacements_of_its_primitives() {
    let actual = run_probe(
        r#"(() => {
          const rows = [];
          document.body.innerHTML = '<div id=e contenteditable>hello</div>';
          const e = document.body.firstChild, t = e.firstChild;
          getSelection().setBaseAndExtent(t, 2, t, 4);
          e.addEventListener('input', ev => rows.push([ev.type, ev.isTrusted, ev.inputType, ev.data, ev.constructor === OriginalInput]));
          Node.prototype.insertBefore = Node.prototype.removeChild = () => { throw new Error('guest tree'); };
          Element.prototype.setAttribute = Element.prototype.removeAttribute = () => { throw new Error('guest attributes'); };
          CharacterData.prototype.insertData = CharacterData.prototype.deleteData = () => { throw new Error('guest text'); };
          globalThis.InputEvent = function () { throw new Error('guest InputEvent'); };
          Object.defineProperty(Object.prototype, 'inputType', { get() { return 'forged'; }, configurable: true });
          Array.prototype[Symbol.iterator] = function () { throw new Error('guest iterator'); };
          Array.prototype.splice = Array.prototype.slice = () => { throw new Error('guest array'); };
          Document.prototype.createElement = () => { throw new Error('guest createElement'); };
          getSelection().setBaseAndExtent = () => { throw new Error('guest selection'); };
          rows.push(document.execCommand('bold'), e.innerHTML);
          rows.push(document.execCommand('insertText', false, 'X'), e.innerHTML);
          rows.push(document.execCommand('undo'), document.execCommand('undo'), e.innerHTML);
          delete Object.prototype.inputType;
          return rows;
        })()"#,
        "globalThis.OriginalInput=InputEvent;",
    );
    assert_eq!(
        actual,
        serde_json::json!([
            ["input", true, "formatBold", null, true],
            true,
            "he<b>ll</b>o",
            ["input", true, "insertText", "X", true],
            true,
            "he<b>X</b>o",
            ["input", true, "historyUndo", null, true],
            ["input", true, "historyUndo", null, true],
            true,
            true,
            "hello"
        ])
    );
}

/// Each document keeps its own editor state: the undo stack, styleWithCSS and the default paragraph
/// separator of a fresh context start from Chrome's defaults.
#[test]
fn editor_state_is_owned_by_each_context() {
    let first = run_probe(
        "(() => { document.body.innerHTML = '<div contenteditable>ab</div>'; const t = document.body.firstChild.firstChild; getSelection().collapse(t, 1); document.execCommand('styleWithCSS', false, true); document.execCommand('defaultParagraphSeparator', false, 'p'); document.execCommand('insertText', false, 'X'); return [document.queryCommandEnabled('undo'), document.queryCommandState('styleWithCSS'), document.queryCommandValue('defaultParagraphSeparator')]; })()",
        "",
    );
    let second = run_probe(
        "(() => [document.queryCommandEnabled('undo'), document.queryCommandState('styleWithCSS'), document.queryCommandValue('defaultParagraphSeparator')])()",
        "",
    );
    assert_eq!(first, serde_json::json!([true, true, "p"]));
    assert_eq!(second, serde_json::json!([false, false, "div"]));
}

#[test]
fn editing_and_delete_report_unreachable_after_context_teardown() {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    assert!(set_computed_font_defaults(context, "Times", 16.0));
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><body><input></body>");
    let document = {
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "document").unwrap();
        global
            .get(scope, key.into())
            .and_then(|value| value.to_object(scope))
            .unwrap()
    };
    // Teardown unregisters the document's owning context; a trusted editing / keyboard-delete
    // call through the saved wrapper then reports Unreachable instead of panicking.
    reset();
    assert_eq!(
        editing_user_input_outcome(scope, document, "insertText", Some("x")),
        EditingInputOutcome::Unreachable
    );
    assert!(!editing_user_input(
        scope,
        document,
        "insertText",
        Some("x")
    ));
    assert_eq!(
        keyboard_delete_content(scope, document, false),
        KeyboardDeleteOutcome::Unreachable
    );
}
