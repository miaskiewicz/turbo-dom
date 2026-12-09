//! Paired production-library CSS/setup microbench; keep source and SDK fixed.
use std::time::Instant;
use turbo_dom_browser_env::browser_env;

const PAGE: &str = "<!doctype html><body><main id=target>value</main>";

fn run<'s>(scope: &mut v8::PinScope<'s, '_>, text: &str) -> v8::Local<'s, v8::Value> {
    let source = v8::String::new(scope, text).unwrap();
    v8::Script::compile(scope, source, None)
        .and_then(|code| code.run(scope))
        .expect("benchmark script succeeds")
}

fn style(iterations: usize) -> u128 {
    let isolate = &mut v8::Isolate::new(Default::default());
    let elapsed;
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        browser_env::install_with_html(scope, PAGE);
        run(
            scope,
            "globalThis.target=document.getElementById('target');globalThis.readStyles=function(count){let sum=0;for(let i=0;i<count;i++){target.style.color=i%2?'red':'blue';const value=getComputedStyle(target).color;if(value!==(i%2?'rgb(255, 0, 0)':'rgb(0, 0, 255)'))throw Error(value);sum+=value.length;}return sum;};readStyles(4096);",
        );
        let source = v8::String::new(scope, &format!("readStyles({iterations})")).unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        let start = Instant::now();
        let result = script.run(scope).unwrap();
        elapsed = start.elapsed().as_nanos();
        assert_eq!(
            result.integer_value(scope),
            Some(i64::try_from(iterations.checked_mul(14).unwrap()).unwrap())
        );
        browser_env::reset();
    }
    browser_env::clear_interface_records(isolate);
    elapsed
}

fn install(iterations: usize) -> u128 {
    let mut total = 0;
    for index in 0..iterations + 2 {
        let started = Instant::now();
        let isolate = &mut v8::Isolate::new(Default::default());
        {
            v8::scope!(let scope, isolate);
            let context = v8::Context::new(scope, Default::default());
            let scope = &mut v8::ContextScope::new(scope, context);
            browser_env::install_with_html(scope, PAGE);
            assert!(
                run(
                    scope,
                    "document.getElementById('target').textContent==='value'"
                )
                .is_true()
            );
            browser_env::reset();
        }
        browser_env::clear_interface_records(isolate);
        let elapsed = started.elapsed().as_nanos();
        if index >= 2 {
            total += elapsed;
        }
    }
    total
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().expect("style or install");
    let iterations: usize = args.next().expect("iteration count").parse().unwrap();
    assert!(iterations > 0);
    v8::V8::set_flags_from_string("--no-concurrent-recompilation");
    let platform = v8::new_default_platform(0, false).make_shared();
    v8::V8::initialize_platform(platform);
    v8::V8::initialize();
    let nanoseconds = match mode.as_str() {
        "style" => style(iterations),
        "install" => install(iterations),
        _ => panic!("style or install"),
    };
    println!(
        "{}",
        serde_json::json!({"mode":mode,"iterations":iterations,"nanoseconds":nanoseconds,"v8":v8::V8::get_version()})
    );
}
