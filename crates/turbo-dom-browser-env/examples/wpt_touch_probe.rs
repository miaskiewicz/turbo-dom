//! Test-only adapter for harness/dom-wpt/touch-native.cjs. Run trusted host
//! actions between scripts. No page callback grants the touch capability.
mod wpt_conformance;
use serde_json::Value;
use turbo_dom_browser_env::browser_env::{self as env, TouchPhase, TouchPoint};
fn run<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Value> {
    let code = v8::String::new(scope, source).unwrap();
    v8::tc_scope!(let scope,scope);
    v8::Script::compile(scope, code, None)
        .and_then(|code| code.run(scope))
        .unwrap_or_else(|| {
            panic!(
                "{}: {}",
                source.chars().take(100).collect::<String>(),
                scope.exception().unwrap().to_rust_string_lossy(scope)
            )
        })
}
fn main() {
    let data: Value = serde_json::from_reader(std::io::stdin()).unwrap();
    let platform = v8::new_default_platform(0, false).make_shared();
    v8::V8::initialize_platform(platform);
    v8::V8::initialize();
    let isolate = &mut v8::Isolate::new(Default::default());
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    let mode = wpt_conformance::selected().unwrap();
    env::set_dom_conformance(scope, mode);
    env::install_independent_html(scope, data["html"].as_str().unwrap());
    wpt_conformance::attest(scope, mode).unwrap();
    for src in data["scripts"].as_array().unwrap() {
        run(scope, src.as_str().unwrap());
    }
    let document = v8::Local::<v8::Object>::try_from(run(scope, "document")).unwrap();
    for _ in 0..500 {
        scope.perform_microtask_checkpoint();
        let data = run(
            scope,
            "JSON.stringify([window.__complete, window.__queue.shift()])",
        )
        .to_rust_string_lossy(scope);
        let data: Value = serde_json::from_str(&data).unwrap();
        if !data[0].is_null() {
            println!("{}", data[0]);
            env::reset();
            return;
        }
        let tick = &data[1];
        if tick.is_null() {
            continue;
        }
        let phase = match tick["phase"].as_str().unwrap() {
            "pointerDown" => TouchPhase::Start,
            "pointerMove" => TouchPhase::Move,
            "pointerUp" => TouchPhase::End,
            other => panic!("unsupported action {other}"),
        };
        let mut points = Vec::new();
        for p in tick["points"].as_array().unwrap() {
            let client = [p["x"].as_f64().unwrap(), p["y"].as_f64().unwrap()];
            let hit = v8::Local::try_from(run(
                scope,
                &format!("document.querySelector({})", p["selector"]),
            ))
            .unwrap();
            points.push(TouchPoint {
                identifier: p["id"].as_i64().unwrap() as i32,
                hit,
                internal_hit: false,
                client,
                page: client,
                screen: client,
                radius: [1., 1.],
                force: 0.5,
                tap_count: 1,
            });
        }
        env::host_touch(
            scope,
            document,
            phase,
            &points,
            env::notify_user_activation,
            |_, _| {},
        )
        .unwrap();
        run(scope, "window.__resolveTick()");
    }
    panic!("Incomplete WPT run");
}
