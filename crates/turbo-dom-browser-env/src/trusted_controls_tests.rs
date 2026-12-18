//! Activation-gated members with transient activation, dialog / popover edge steps and
//! custom element edges, against the Chrome 156 controls `activation_granted_chrome156.json`,
//! `dialog_popover_edges_chrome156.json` and `custom_elements_edges_chrome156.json` (their
//! `_probe.js`, recorded by `scripts/trusted-input-chrome-control.mjs`, which also delivers
//! trusted CDP mouse and key input).
//!
//! The offline driver plays the embedder: a trusted press sets the window's transient and
//! history-action activation and notifies the close watcher manager
//! ([`notify_user_activation`]); the embedder's [`ActivationHost`] answers from those flags,
//! which the consuming queries clear; a hit on a modal dialog's `::backdrop` targets the
//! dialog ([`modal_backdrop`]) and an uncanceled Esc is a close request
//! ([`process_close_watchers`]).
use super::native_guards_tests::control;
use crate::browser_env::crate_surface::harness_tests::thrown;
use crate::browser_env::reference_target::probe_harness::differences;
use crate::browser_env::*;

const PROBE: &str = include_str!("activation_granted_probe.js");

fn flag(scope: &mut v8::PinScope, name: &str, value: Option<bool>) -> bool {
    let global = scope.get_current_context().global(scope);
    let key = v8::String::new(scope, name).unwrap();
    let had = global
        .get(scope, key.into())
        .is_some_and(|value| value.is_true());
    if let Some(value) = value {
        let value = v8::Boolean::new(scope, value);
        global.set(scope, key.into(), value.into());
    }
    had
}

fn activation_host(
    scope: &mut v8::PinScope,
    _document: v8::Local<v8::Object>,
    query: ActivationQuery,
) -> bool {
    // Transient and history queries share one arm each: the `consume` form clears the
    // flag, the plain form reads it.
    match query {
        ActivationQuery::Transient | ActivationQuery::ConsumeTransient => flag(
            scope,
            "__transient",
            matches!(query, ActivationQuery::ConsumeTransient).then_some(false),
        ),
        ActivationQuery::HistoryAction | ActivationQuery::ConsumeHistoryAction => flag(
            scope,
            "__history",
            matches!(query, ActivationQuery::ConsumeHistoryAction).then_some(false),
        ),
        ActivationQuery::CrossOriginFrame | ActivationQuery::Sticky => false,
        ActivationQuery::FullscreenAllowed => true,
    }
}

fn host_dispatch(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    let event = v8::Local::<v8::Object>::try_from(args.get(0)).unwrap();
    let target = v8::Local::<v8::Object>::try_from(args.get(1)).unwrap();
    dispatch_host_event(scope, event, target);
}

fn host_activate(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    flag(scope, "__transient", Some(true));
    flag(scope, "__history", Some(true));
    let document = v8::Local::<v8::Object>::try_from(args.get(0)).unwrap();
    notify_user_activation(scope, document);
}

fn host_light_dismiss(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    let event = v8::Local::<v8::Object>::try_from(args.get(0)).unwrap();
    light_dismiss(scope, event, args.get(1).is_true());
}

fn host_close_request(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let document = v8::Local::<v8::Object>::try_from(args.get(0)).unwrap();
    rv.set_bool(process_close_watchers(scope, document));
}

fn host_backdrop(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let node = v8::Local::<v8::Object>::try_from(args.get(0)).unwrap();
    let backdrop = modal_backdrop(scope, node);
    let null = v8::null(scope).into();
    rv.set(backdrop.map_or(null, Into::into));
}

const DRIVER: &str = r#"(() => {
  const host = {};
  for (const name of ['Dispatch', 'Activate', 'CloseRequest', 'LightDismiss', 'Backdrop']) { host[name] = globalThis['__host' + name]; delete globalThis['__host' + name]; }
  // Timers on a virtual clock: the earliest due task runs next (FIFO among equals).
  const queue = [];
  let now = 0, sequence = 0;
  globalThis.__step = () => {
    if (!queue.length) return false;
    let best = 0;
    for (let index = 1; index < queue.length; index++) if (queue[index].due < queue[best].due) best = index;
    const [task] = queue.splice(best, 1);
    now = task.due;
    task.callback();
    return true;
  };
  globalThis.setTimeout = (callback, delay) => { queue.push({ due: now + (Number(delay) || 0), callback }); return ++sequence; };
  const fire = (target, Type, type, init) => { const event = new Type(type, init); if (type === 'pointerdown') host.Activate(document); host.Dispatch(event, target); return event; };
  const chain = node => { const out = []; for (; node; node = node.parentNode) out.push(node); return out; };
  let down = null;
  const pointer = step => {
    const hit = document.getElementById(step.target), backdrop = host.Backdrop(hit);
    if ((backdrop !== null) !== !!step.backdrop) throw new Error('backdrop mismatch at ' + step.target);
    const target = backdrop || hit;
    const init = { bubbles: true, cancelable: true, composed: true, clientX: step.x, clientY: step.y, pointerId: 1, pointerType: 'mouse', isPrimary: true, button: 0, buttons: step.type === 'down' ? 1 : 0 };
    const event = fire(target, PointerEvent, 'pointer' + step.type, init);
    if (step.type === 'down') {
      host.LightDismiss(event, backdrop !== null);
      if (!event.defaultPrevented) fire(target, MouseEvent, 'mousedown', init);
      down = target;
      return;
    }
    fire(target, MouseEvent, 'mouseup', init);
    host.LightDismiss(event, backdrop !== null);
    const ups = chain(target), common = chain(down).find(node => ups.includes(node));
    down = null;
    if (common) fire(common, PointerEvent, 'click', { ...init, isPrimary: false });
  };
  const key = step => {
    const init = { key: step.key, code: step.code, keyCode: step.keyCode, bubbles: true, cancelable: true, composed: true };
    const event = fire(document.activeElement || document.body, KeyboardEvent, 'keydown', init);
    if (!event.defaultPrevented && step.key === 'Escape') host.CloseRequest(document);
    fire(document.activeElement || document.body, KeyboardEvent, 'keyup', init);
  };
  globalThis.__cdpInput = payload => {
    // CDP delivers each input event as its own task after the tasks already queued, and
    // resolves the command after the tasks the input queued.
    const { id, steps } = JSON.parse(payload);
    for (const step of steps) {
      if (step.type === 'down' || step.type === 'up') setTimeout(() => pointer(step), 0);
      else if (step.type === 'key') setTimeout(() => key(step), 0);
      else throw new Error('Unsupported trusted step');
    }
    setTimeout(() => setTimeout(() => globalThis.__cdpInputDone(id), 0), 0);
  };
})()"#;

/// Run `probe` with the driver above and a virtual-clock task queue standing in for timers.
fn run_probe(probe: &str) -> serde_json::Value {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
    );
    set_activation_host(context, activation_host);
    let global = context.global(scope);
    bind_method(scope, global, "__hostDispatch", host_dispatch);
    bind_method(scope, global, "__hostActivate", host_activate);
    bind_method(scope, global, "__hostCloseRequest", host_close_request);
    bind_method(scope, global, "__hostLightDismiss", host_light_dismiss);
    bind_method(scope, global, "__hostBackdrop", host_backdrop);
    let source = v8::String::new(scope, DRIVER).unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    capture_popover_scheduler(scope);
    let source = format!(
        "Promise.resolve({}).then(JSON.stringify, error => {{ throw String(error && error.stack || error); }})",
        probe.trim().trim_end_matches(';')
    );
    let source = v8::String::new(scope, &source).unwrap();
    v8::tc_scope!(let scope, scope);
    let promise = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .and_then(|value| v8::Local::<v8::Promise>::try_from(value).ok())
        .unwrap();
    let step = v8::String::new(scope, "__step()").unwrap();
    let step = v8::Script::compile(scope, step, None).unwrap();
    // Run the earliest timer until the probe settles or no timer is left (or one threw).
    for _ in 0..100_000 {
        scope.perform_microtask_checkpoint();
        if promise.state() != v8::PromiseState::Pending
            || !step.run(scope).is_some_and(|value| value.is_true())
        {
            break;
        }
    }
    scope.perform_microtask_checkpoint();
    let error = thrown(scope.exception(), scope);
    assert_eq!(error, "no exception", "probe task threw");
    let value = promise.result(scope).to_rust_string_lossy(scope);
    assert_eq!(promise.state(), v8::PromiseState::Fulfilled, "{value}");
    reset();
    serde_json::from_str(&value).unwrap()
}

/// Compare a probe result with its control: no differences (every known gap is fixed).
fn assert_matches_control(actual: &serde_json::Value, expected: &serde_json::Value) {
    let mut out = Vec::new();
    differences("result", actual, expected, &mut out);
    assert_eq!(out, Vec::<String>::new(), "differences from the control");
}

#[test]
fn activation_granted_gates_match_chrome156() {
    let expected = control(include_str!("activation_granted_chrome156.json"), PROBE);
    assert_matches_control(&run_probe(PROBE), &expected);
}

#[test]
fn dialog_popover_edges_match_chrome156() {
    let probe = include_str!("dialog_popover_edges_probe.js");
    let expected = control(include_str!("dialog_popover_edges_chrome156.json"), probe);
    assert_matches_control(&run_probe(probe), &expected);
}

/// turbo-dom#188: focus events are composed, a shown picker leaves its control `:open`, and
/// an Esc close request closes a modal dialog synchronously (before already-queued toggle
/// tasks) and then moves focus out of it. Captured with the Chrome 156.0.8078.47 headless
/// shell (`chrome-headless-shell`), which reports itself as `HeadlessChrome`. A `close()`
/// call's close task and its toggle task race in Chrome (toggle first in 4 of 5 captures);
/// the committed capture has the usual order.
#[test]
fn activation_focus_matches_chrome156() {
    let probe = include_str!("activation_focus_probe.js");
    let json = include_str!("activation_focus_chrome156.json");
    let control: serde_json::Value = serde_json::from_str(json).unwrap();
    assert_eq!(control["browser"], "HeadlessChrome/156.0.8078.47");
    assert_eq!(
        control["probeSha256"],
        format!(
            "{:x}",
            <sha2::Sha256 as sha2::Digest>::digest(probe.as_bytes())
        )
    );
    assert_matches_control(&run_probe(probe), &control["result"]);
}

/// Run `source` (an async function body's value) with the host entry points exposed as
/// `__test*` globals, draining the driver's virtual-clock tasks.
fn run_host_script(source: &str) -> serde_json::Value {
    let probe = format!(
        "(async () => {{ const host = {{ dismiss: __testLightDismiss, dispatch: __testDispatch, close: __testCloseRequest, activate: __testActivate }}; {source} }})()"
    );
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
    );
    set_activation_host(context, activation_host);
    let global = context.global(scope);
    bind_method(scope, global, "__testDispatch", host_dispatch);
    bind_method(scope, global, "__testActivate", host_activate);
    bind_method(scope, global, "__testCloseRequest", host_close_request);
    bind_method(scope, global, "__testLightDismiss", host_light_dismiss);
    // The driver (for its virtual clock) captures and deletes its own copies.
    bind_method(scope, global, "__hostDispatch", host_dispatch);
    bind_method(scope, global, "__hostActivate", host_activate);
    bind_method(scope, global, "__hostCloseRequest", host_close_request);
    bind_method(scope, global, "__hostLightDismiss", host_light_dismiss);
    bind_method(scope, global, "__hostBackdrop", host_backdrop);
    let source = v8::String::new(scope, DRIVER).unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    capture_popover_scheduler(scope);
    let source = format!("Promise.resolve({probe}).then(JSON.stringify, error => {{ throw String(error && error.stack || error); }})");
    let source = v8::String::new(scope, &source).unwrap();
    v8::tc_scope!(let scope, scope);
    let promise = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .and_then(|value| v8::Local::<v8::Promise>::try_from(value).ok())
        .unwrap();
    let step = v8::String::new(scope, "__step()").unwrap();
    let step = v8::Script::compile(scope, step, None).unwrap();
    for _ in 0..10_000 {
        scope.perform_microtask_checkpoint();
        if promise.state() != v8::PromiseState::Pending
            || !step.run(scope).is_some_and(|value| value.is_true())
        {
            break;
        }
    }
    scope.perform_microtask_checkpoint();
    let value = promise.result(scope).to_rust_string_lossy(scope);
    assert_eq!(promise.state(), v8::PromiseState::Fulfilled, "{value}");
    reset();
    serde_json::from_str(&value).unwrap()
}

/// Host contract: light dismiss acts only on a trusted pointerdown / pointerup the embedder
/// dispatched at a node. Anything else leaves the showing auto popover alone.
#[test]
fn light_dismiss_ignores_events_it_cannot_act_on() {
    let result = run_host_script(
        r#"
        document.body.innerHTML = '<div id=out>o</div><div id=p popover>p</div>';
        const p = document.getElementById('p'), out = document.getElementById('out');
        p.showPopover();
        const open = () => p.matches(':popover-open');
        const states = [];
        host.dismiss({});
        states.push(open());
        const untrusted = new PointerEvent('pointerdown', { bubbles: true });
        out.dispatchEvent(untrusted);
        host.dismiss(untrusted);
        states.push(open());
        const click = new PointerEvent('click', { bubbles: true });
        host.dispatch(click, out);
        host.dismiss(click);
        states.push(open());
        const atWindow = new PointerEvent('pointerdown');
        host.dispatch(atWindow, window);
        host.dismiss(atWindow);
        const upAtWindow = new PointerEvent('pointerup');
        host.dispatch(upAtWindow, window);
        host.dismiss(upAtWindow);
        states.push(open());
        for (const type of ['pointerdown', 'pointerup']) {
            const event = new PointerEvent(type, { bubbles: true });
            host.dispatch(event, out);
            host.dismiss(event);
        }
        states.push(open());
        return states;
        "#,
    );
    assert_eq!(result, serde_json::json!([true, true, true, true, false]));
}

/// Host contract: a close request issued from a dialog's own cancel listener (the embedder
/// re-entering `process_close_watchers`) is absorbed while that cancel action runs.
#[test]
fn reentrant_close_request_during_cancel_is_absorbed() {
    let result = run_host_script(
        r#"
        document.body.innerHTML = '<dialog id=d>d</dialog>';
        const d = document.getElementById('d'), log = [];
        let nested = null;
        d.addEventListener('cancel', event => { log.push(['cancel', event.cancelable]); if (nested === null) nested = host.close(document); });
        d.addEventListener('close', () => log.push(['close', d.open]));
        host.activate(document);
        d.showModal();
        const processed = host.close(document);
        await new Promise(resolve => setTimeout(resolve, 10));
        return [processed, nested, d.open, log];
        "#,
    );
    assert_eq!(
        result,
        serde_json::json!([true, true, false, [["cancel", true], ["close", false]]])
    );
}

#[test]
fn custom_elements_edges_match_chrome156() {
    let probe = include_str!("custom_elements_edges_probe.js");
    let expected = control(include_str!("custom_elements_edges_chrome156.json"), probe);
    assert_matches_control(&run_probe(probe), &expected);
}

#[test]
fn selection_text_edges_match_chrome156() {
    let probe = include_str!("selection_text_edges_probe.js");
    let expected = control(include_str!("selection_text_edges_chrome156.json"), probe);
    // miaskiewicz/turbo-dom#144: caret moves step through a table's edges and cells.
    assert_matches_control(&run_probe(probe), &expected);
}

/// miaskiewicz/turbo-dom#131: a `<details>` whose open attribute the parser set (every
/// fragment parser, template contents) or a clone copied queues a
/// toggle task from "closed" to "open" (Chrome 156).
#[test]
fn parsed_details_toggle_matches_chrome156() {
    let probe = include_str!("details_toggle_probe.js");
    let expected = control(include_str!("details_toggle_chrome156.json"), probe);
    assert_matches_control(&run_probe(probe), &expected);
}

/// miaskiewicz/turbo-dom#139: popover method exceptions (Chrome 156 messages) and nested
/// show / hide / toggle calls from beforetoggle.
#[test]
fn popover_exceptions_match_chrome156() {
    let probe = include_str!("popover_exceptions_probe.js");
    let expected = control(include_str!("popover_exceptions_chrome156.json"), probe);
    assert_matches_control(&run_probe(probe), &expected);
}

/// turbo-dom#171: a task queued for a node of an inert document (template contents) runs
/// on the creating window's event loop: `<details open>` parsed into a template gets its
/// toggle task (Chrome 156: one toggle, "closed" -> "open").
#[test]
fn template_contents_details_toggle_runs() {
    let got = run_probe(
        "(async () => { document.body.innerHTML = '<template id=t><details id=td open></details></template>'; \
         const log = []; document.getElementById('t').content.firstChild.addEventListener('toggle', e => log.push(e.oldState + '>' + e.newState)); \
         await new Promise(resolve => setTimeout(resolve, 20)); return log; })()",
    );
    assert_eq!(got.to_string(), r#"["closed>open"]"#);
}

// -------------------------------------------------------------------------------------------
// turbo-dom#599: Chrome 158 TrustedHTMLParserOptions + TrustedTypePolicy.createParserOptions,
// against the real Chrome 158 control `trusted_html_parser_options_chrome158.json` (its probe
// `trusted_html_parser_options_probe.js` + cases `..._cases.json`, recorded with the collector
// `scripts/trusted-types-control/trusted-types-chrome.mjs` against branded desktop Chrome
// 158.0.8127.107 / V8 15.8.62.84). Browsing-context-free surface only; cross-realm / iframe /
// secure-context realm behaviour is recorded as prose evidence in the issue.

/// The binding's TrustedHTMLParserOptions surface and createParserOptions input behaviour match
/// the recorded Chrome 158 control leaf for leaf (interface descriptor, constructor / prototype
/// shape, illegal construction with and without `new`, the createParserOptions method descriptor
/// and its own-key position after `constructor`, and every accepted / rejected input).
#[test]
fn trusted_html_parser_options_match_chrome158() {
    let probe = include_str!("trusted_html_parser_options_probe.js");
    let cases = include_bytes!("trusted_html_parser_options_cases.json");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("trusted_html_parser_options_chrome158.json")).unwrap();
    assert_eq!(control["browser"], "Chrome/158.0.8127.107");
    assert_eq!(control["v8"], "15.8.62.84");
    assert_eq!(control["errors"], serde_json::json!([]));
    assert_eq!(
        control["probeSha256"],
        format!(
            "{:x}",
            <sha2::Sha256 as sha2::Digest>::digest(probe.as_bytes())
        )
    );
    assert_eq!(
        control["casesSha256"],
        format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(&cases[..]))
    );
    let expected = &control["result"][0]["result"];
    assert_matches_control(&run_probe(probe), expected);
}

/// The callback receives the converted dictionary (sanitizer kept, runScripts coerced) and
/// any forwarded extra arguments; a missing callback, a non-function rule and a callback that
/// returns a non-object all throw, while a function return is a valid object.
#[test]
fn parser_options_callback_and_errors() {
    let got = run_probe(
        r#"(() => {
          let captured = null, extra = null;
          const p = trustedTypes.createPolicy('cb', { createParserOptions: (o, ...rest) => { captured = o; extra = rest; return o; } });
          const s = new Sanitizer();
          p.createParserOptions({ runScripts: true, sanitizer: s }, 'a', 42, { x: 1 });
          const err = (fn) => { try { fn(); return 'no-throw'; } catch (e) { return e.name; } };
          const nonObject = [0, 123, true, false, 'string', null, undefined].map(v =>
            err(() => trustedTypes.createPolicy('r' + String(v), { createParserOptions: () => v }).createParserOptions({})));
          const functionReturn = trustedTypes.createPolicy('fn', { createParserOptions: () => (x) => x }).createParserOptions({}) instanceof TrustedHTMLParserOptions;
          const defaultRunScripts = (() => {
            let seen; trustedTypes.createPolicy('d0', { createParserOptions: (o) => { seen = o.runScripts; return o; } }).createParserOptions({}); return seen;
          })();
          return {
            capturedRunScripts: captured.runScripts,
            capturedSanitizer: captured.sanitizer instanceof Sanitizer,
            extra,
            defaultRunScripts,
            nonObject,
            functionReturn,
            missing: err(() => trustedTypes.createPolicy('m', { createHTML: (h) => h }).createParserOptions({})),
            badRule: err(() => trustedTypes.createPolicy('bad', { createParserOptions: 5 })),
          };
        })()"#,
    );
    assert_eq!(
        got,
        serde_json::json!({
            "capturedRunScripts": true,
            "capturedSanitizer": true,
            "extra": ["a", 42, { "x": 1 }],
            "defaultRunScripts": false,
            "nonObject": ["TypeError", "TypeError", "TypeError", "TypeError", "TypeError", "TypeError", "TypeError"],
            "functionReturn": true,
            "missing": "TypeError",
            "badRule": "TypeError",
        })
    );
}

/// A TrustedHTMLParserOptions passed to the unsafe parser sinks applies the policy's resolved
/// sanitizer (dropping forbidden elements), leaves content alone when no sanitizer is given,
/// accepts a TrustedHTML markup argument, and the plain-dictionary path still works.
#[test]
fn parser_options_sinks_apply_sanitizer() {
    let got = run_probe(
        r#"(() => {
          const pass = trustedTypes.createPolicy('pass', { createParserOptions: (o) => o });
          const el = document.createElement('div'); document.body.appendChild(el);
          el.setHTMLUnsafe("<div id='a'><span id='b'></span></div>", pass.createParserOptions({ sanitizer: { removeElements: ['span'] } }));
          const hostEl = document.createElement('div'); document.body.appendChild(hostEl);
          const root = hostEl.attachShadow({ mode: 'open' });
          root.setHTMLUnsafe("<div id='c'><span id='d'></span></div>", pass.createParserOptions({ sanitizer: { removeElements: ['span'] } }));
          const noSan = document.createElement('div'); document.body.appendChild(noSan);
          noSan.setHTMLUnsafe("<p id='e'><span id='f'></span></p>", pass.createParserOptions({}));
          const doc = Document.parseHTMLUnsafe("<div id='g'><span id='h'></span></div>", pass.createParserOptions({ sanitizer: { removeElements: ['span'] } }));
          const hp = trustedTypes.createPolicy('hp', { createHTML: (h) => h, createParserOptions: (o) => o });
          const trusted = hp.createHTML("<div id='t'><span id='u'></span></div>");
          const te = document.createElement('div'); document.body.appendChild(te);
          te.setHTMLUnsafe(trusted, hp.createParserOptions({ sanitizer: { removeElements: ['span'] } }));
          const plain = document.createElement('div'); document.body.appendChild(plain);
          plain.setHTMLUnsafe("<div id='p'><span id='q'></span></div>", { sanitizer: { removeElements: ['span'] } });
          // A branded value that is NOT a TrustedHTMLParserOptions (here a TrustedHTML) is not
          // treated as parser options; it flows through the ordinary options path (no sanitizer).
          const ttOpt = trustedTypes.createPolicy('hb', { createHTML: (h) => h }).createHTML('ignored');
          const wo = document.createElement('div'); document.body.appendChild(wo);
          wo.setHTMLUnsafe("<div id='w'><span id='v'></span></div>", ttOpt);
          return {
            elAllowed: !!el.querySelector('#a'), elForbidden: !!el.querySelector('#b'),
            shadowAllowed: !!root.querySelector('#c'), shadowForbidden: !!root.querySelector('#d'),
            noSanKept: !!noSan.querySelector('#f'),
            docAllowed: !!doc.querySelector('#g'), docForbidden: !!doc.querySelector('#h'),
            trustedAllowed: !!te.querySelector('#t'), trustedForbidden: !!te.querySelector('#u'),
            plainAllowed: !!plain.querySelector('#p'), plainForbidden: !!plain.querySelector('#q'),
            brandedNonParserKept: !!wo.querySelector('#v'),
          };
        })()"#,
    );
    assert_eq!(
        got,
        serde_json::json!({
            "elAllowed": true, "elForbidden": false,
            "shadowAllowed": true, "shadowForbidden": false,
            "noSanKept": true,
            "docAllowed": true, "docForbidden": false,
            "trustedAllowed": true, "trustedForbidden": false,
            "plainAllowed": true, "plainForbidden": false,
            "brandedNonParserKept": true,
        })
    );
}
