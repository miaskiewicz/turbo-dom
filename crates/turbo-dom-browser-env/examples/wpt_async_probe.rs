//! Bounded virtual-timer host for reviewed WPT probes.
//! Runs one native task at a time, with an explicit V8 microtask checkpoint.
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use turbo_dom_browser_env::browser_env;

#[derive(Default)]
struct PartialSnapshot(RefCell<Option<v8::Global<v8::Function>>>);

fn register_snapshot(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    let Some(slot) = scope.get_current_context().get_slot::<PartialSnapshot>() else {
        return;
    };
    let Ok(callback) = v8::Local::<v8::Function>::try_from(args.get(0)) else {
        return;
    };
    if slot.0.borrow().is_none() {
        *slot.0.borrow_mut() = Some(v8::Global::new(scope, callback));
    }
}

fn terminate_test_task(
    scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    scope.terminate_execution();
}

#[cfg(feature = "host-internals")]
mod wpt_canvas_host;
mod wpt_conformance;
mod wpt_frame_resources;
mod wpt_script_host;

#[cfg(feature = "host-internals")]
fn javascript_url_activation(scope: &mut v8::PinScope, anchor: v8::Local<v8::Object>) -> bool {
    let key = v8::String::new(scope, "href").unwrap();
    let Some(value) = anchor.get(scope, key.into()) else {
        return false;
    };
    let href = value.to_rust_string_lossy(scope);
    if !href
        .get(..11)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("javascript:"))
    {
        return false;
    }
    let encoded = serde_json::to_string(&href[11..]).unwrap();
    let script = format!("setTimeout(()=>{{(0,eval)(decodeURIComponent({encoded}));}},0)");
    let Some(source) = v8::String::new(scope, &script) else {
        return false;
    };
    v8::Script::compile(scope, source, None)
        .and_then(|code| code.run(scope))
        .is_some()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let conformance = wpt_conformance::selected()?;
    let path = std::env::args()
        .nth(1)
        .ok_or("pass a JavaScript probe path")?;
    let probe = std::fs::read_to_string(path)?;
    let html = match std::env::args().nth(2) {
        Some(path) => std::fs::read_to_string(path)?,
        None => "<!doctype html><html><head></head><body></body></html>".into(),
    };
    let platform = v8::new_default_platform(0, false).make_shared();
    v8::V8::initialize_platform(platform);
    v8::V8::initialize();
    eprintln!(
        "turbo-dom {}, V8 {} (bounded virtual timers)",
        env!("CARGO_PKG_VERSION"),
        v8::V8::get_version()
    );
    let isolate = &mut v8::Isolate::new(Default::default());
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        browser_env::set_dom_conformance(scope, conformance);
        let mime =
            std::env::var("TURBO_DOM_WPT_DOCUMENT_MIME").unwrap_or_else(|_| "text/html".into());
        if mime == "text/html" {
            browser_env::install_independent_html(scope, &html);
        } else if !browser_env::install_independent_xml(scope, &html, &mime, "utf-8")? {
            return Err("WPT XML root is not well formed".into());
        }
        wpt_frame_resources::install(context)?;
        #[cfg(feature = "host-internals")]
        if std::env::var_os("TURBO_DOM_WPT_CANVAS_HOST").as_deref()
            == Some(std::ffi::OsStr::new("1"))
        {
            wpt_canvas_host::install(scope)?;
            eprintln!("turbo-dom-wpt-canvas-host-v1");
        }
        if std::env::var_os("TURBO_DOM_WPT_INLINE_SCRIPT_HOST").as_deref()
            == Some(std::ffi::OsStr::new("1"))
        {
            wpt_script_host::install(scope)?;
        }
        #[cfg(feature = "host-internals")]
        if let Ok(url) = std::env::var("TURBO_DOM_WPT_DOCUMENT_URL") {
            let key = v8::String::new(scope, "document").unwrap();
            let document = context
                .global(scope)
                .get(scope, key.into())
                .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
                .ok_or("document URL host has no document")?;
            if !turbo_dom_browser_env::host_internals::seed_primary_document_location(
                scope, document, &url,
            ) {
                return Err("document URL host failed".into());
            }
        }
        #[cfg(not(feature = "host-internals"))]
        if std::env::var("TURBO_DOM_WPT_DOCUMENT_URL").is_ok() {
            return Err("document URL host requires host-internals".into());
        }
        if std::env::var_os("TURBO_DOM_WPT_JAVASCRIPT_URL_HOST").as_deref()
            == Some(std::ffi::OsStr::new("1"))
        {
            #[cfg(feature = "host-internals")]
            turbo_dom_browser_env::host_internals::set_hyperlink_activation_handler(
                context,
                Some(javascript_url_activation),
            );
            #[cfg(not(feature = "host-internals"))]
            return Err("JavaScript URL host requires host-internals".into());
        }
        // Explicit test-only fault; ordinary WPT probes never install it.
        if std::env::var_os("TURBO_DOM_WPT_TEST_TERMINATE").as_deref()
            == Some(std::ffi::OsStr::new("1"))
        {
            let callback = v8::Function::new(scope, terminate_test_task)
                .ok_or("test termination hook unavailable")?;
            let key = v8::String::new(scope, "__wptTestTerminate").unwrap();
            if context
                .global(scope)
                .set(scope, key.into(), callback.into())
                != Some(true)
            {
                return Err("test termination hook failed".into());
            }
        }
        let snapshot = Rc::new(PartialSnapshot::default());
        context.set_slot(snapshot.clone());
        let register = v8::Function::new(scope, register_snapshot)
            .ok_or("snapshot registration unavailable")?;
        let key = v8::String::new(scope, "__wptRegisterSnapshot").unwrap();
        if context
            .global(scope)
            .set(scope, key.into(), register.into())
            != Some(true)
        {
            return Err("snapshot registration failed".into());
        }
        v8::tc_scope!(let scope, scope);
        macro_rules! fail_with_partial {
            ($reason:expr) => {{
                let reason = $reason;
                if scope.has_terminated() {
                    return Err(format!("{reason}; execution terminated").into());
                }
                scope.reset();
                let stored = snapshot.0.borrow();
                let Some(callback) = stored.as_ref() else {
                    return Err(format!("{reason}; snapshot unavailable").into());
                };
                let callback = v8::Local::new(scope, callback);
                drop(stored);
                let receiver = v8::undefined(scope);
                let Some(value) = callback.call(scope, receiver.into(), &[]) else {
                    return Err(format!("{reason}; snapshot failed").into());
                };
                if !value.is_string() {
                    return Err(format!("{reason}; invalid snapshot").into());
                }
                let partial: serde_json::Value = serde_json::from_str(&value.to_rust_string_lossy(scope))?;
                if !partial.is_array() {
                    return Err(format!("{reason}; invalid snapshot").into());
                }
                println!("{}", serde_json::json!({"outcome":"harness-error","reason":reason,"results":[],"partialResults":partial,"complete":null}));
                browser_env::reset();
                return Ok(());
            }};
        }
        wpt_conformance::attest(scope, conformance)?;
        let source = v8::String::new(scope, &probe).ok_or("probe exceeds V8 string limit")?;
        let value = v8::Script::compile(scope, source, None)
            .and_then(|code| code.run(scope))
            .ok_or_else(|| {
                scope.exception().map_or_else(
                    || "probe terminated".into(),
                    |e| e.to_rust_string_lossy(scope),
                )
            })?;
        let promise =
            v8::Local::<v8::Promise>::try_from(value).map_err(|_| "probe must return a promise")?;
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "__wptTakeTask").unwrap();
        let take = v8::Local::<v8::Function>::try_from(
            global.get(scope, key.into()).ok_or("missing task queue")?,
        )
        .map_err(|_| "invalid task queue")?;
        let start = Instant::now();
        let mut timer_failed = false;
        for _ in 0..10_000 {
            if scope.has_terminated() {
                return Err("virtual execution terminated".into());
            }
            scope.perform_microtask_checkpoint();
            if scope.has_terminated() {
                return Err("virtual execution terminated".into());
            }
            if promise.state() != v8::PromiseState::Pending {
                break;
            }
            if start.elapsed() > Duration::from_secs(10) {
                fail_with_partial!("virtual wall-clock budget exceeded");
            }
            let receiver = v8::undefined(scope).into();
            let Some(value) = take.call(scope, receiver, &[]) else {
                fail_with_partial!("virtual task queue failed");
            };
            if value.is_null_or_undefined() {
                break;
            }
            // The adapter supplies the original callback as well as its task wrapper.
            // Frames are not supported here; do not report an error to the wrong Window.
            let (task, same_realm) = if let Ok(pair) = v8::Local::<v8::Array>::try_from(value) {
                let task = pair.get_index(scope, 0).ok_or("invalid queued task")?;
                let callback = pair.get_index(scope, 1).ok_or("invalid timer callback")?;
                let callback = v8::Local::<v8::Function>::try_from(callback)
                    .map_err(|_| "invalid timer callback")?;
                let same_realm =
                    callback.get_creation_context(scope) == Some(scope.get_current_context());
                (task, same_realm)
            } else {
                // Raw test probes may supply a task without callback metadata.
                (value, false)
            };
            let task =
                v8::Local::<v8::Function>::try_from(task).map_err(|_| "invalid queued task")?;
            if browser_env::engine_task_scope(scope, task).is_none() {
                if scope.has_terminated() {
                    return Err("virtual execution terminated".into());
                }
                let Some(error) = scope.exception() else {
                    fail_with_partial!("virtual timer task failed");
                };
                if !same_realm {
                    fail_with_partial!("virtual timer task failed");
                }
                scope.reset();
                browser_env::report_host_exception(scope, error);
                if scope.has_terminated() {
                    return Err("virtual execution terminated".into());
                }
                if scope.has_caught() {
                    fail_with_partial!("virtual timer error reporting failed");
                }
                timer_failed = true;
            }
        }
        if scope.has_terminated() {
            return Err("virtual execution terminated".into());
        }
        scope.perform_microtask_checkpoint();
        if scope.has_terminated() {
            return Err("virtual execution terminated".into());
        }
        if timer_failed {
            fail_with_partial!("virtual timer task failed");
        }
        if promise.state() == v8::PromiseState::Pending {
            fail_with_partial!("virtual incomplete or task budget exceeded");
        }
        if promise.state() != v8::PromiseState::Fulfilled {
            return Err(promise.result(scope).to_rust_string_lossy(scope).into());
        }
        println!("{}", promise.result(scope).to_rust_string_lossy(scope));
        browser_env::reset();
    }
    Ok(())
}
