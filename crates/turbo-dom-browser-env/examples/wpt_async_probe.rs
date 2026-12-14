//! Bounded virtual-timer host for reviewed WPT probes.
//! Runs one native task at a time, with an explicit V8 microtask checkpoint.
use std::time::{Duration, Instant};
use turbo_dom_browser_env::browser_env;

fn main() -> Result<(), Box<dyn std::error::Error>> {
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
        browser_env::install_independent_html(scope, &html);
        v8::tc_scope!(let scope, scope);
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
        for _ in 0..10_000 {
            scope.perform_microtask_checkpoint();
            if promise.state() != v8::PromiseState::Pending {
                break;
            }
            if start.elapsed() > Duration::from_secs(10) {
                return Err("WPT wall-clock budget exceeded".into());
            }
            let receiver = v8::undefined(scope).into();
            let value = take.call(scope, receiver, &[]).ok_or_else(|| {
                scope.exception().map_or_else(
                    || "task queue failed".into(),
                    |e| e.to_rust_string_lossy(scope),
                )
            })?;
            if value.is_null_or_undefined() {
                break;
            }
            let task =
                v8::Local::<v8::Function>::try_from(value).map_err(|_| "invalid queued task")?;
            browser_env::engine_task_scope(scope, task).ok_or_else(|| {
                scope.exception().map_or_else(
                    || "timer task failed".into(),
                    |e| e.to_rust_string_lossy(scope),
                )
            })?;
        }
        scope.perform_microtask_checkpoint();
        if promise.state() != v8::PromiseState::Fulfilled {
            return Err(if promise.state() == v8::PromiseState::Pending {
                "WPT incomplete or task budget exceeded".into()
            } else {
                promise.result(scope).to_rust_string_lossy(scope).into()
            });
        }
        println!("{}", promise.result(scope).to_rust_string_lossy(scope));
        browser_env::reset();
    }
    Ok(())
}
