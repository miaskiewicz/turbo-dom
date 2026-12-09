//! Production-library Fast API timing, without cfg(test) counters or JS instrumentation.
//! Run paired processes with/without --slow; startup and warmup are outside timing.
use std::time::Instant;
use turbo_dom_browser_env::browser_env;

fn run<'s>(scope: &mut v8::PinScope<'s, '_>, code: &str) -> v8::Local<'s, v8::Value> {
    let source = v8::String::new(scope, code).unwrap();
    v8::Script::compile(scope, source, None)
        .and_then(|code| code.run(scope))
        .expect("benchmark script succeeds")
}

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let slow = args.iter().any(|arg| arg == "--slow");
    let documents: usize = args
        .iter()
        .position(|arg| arg == "--documents")
        .map_or(1, |index| args[index + 1].parse().unwrap());
    assert!(documents > 0);
    let flags = if slow {
        "--allow-natives-syntax --no-concurrent-recompilation --no-turbo-fast-api-calls"
    } else {
        "--allow-natives-syntax --no-concurrent-recompilation --turbo-fast-api-calls"
    };
    v8::V8::set_flags_from_string(flags);
    let platform = v8::new_default_platform(0, false).make_shared();
    v8::V8::initialize_platform(platform);
    v8::V8::initialize();
    let isolate = &mut v8::Isolate::new(Default::default());
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        browser_env::install_with_html(scope, "<body><main id=root data-x=1></main>");
        let setup = format!(
            "globalThis.foreignDocs=[]; for(let i=1;i<{documents};i++) foreignDocs.push(document.implementation.createHTMLDocument('bench'));\n\
             globalThis.root=document.getElementById('root');\n\
             globalThis.read=node=>node.hasAttribute('data-x');\n\
             %PrepareFunctionForOptimization(read); read(root); read(root);\n\
             %OptimizeFunctionOnNextCall(read); read(root);\n\
             for(let i=0;i<10000;i++) read(root);\n\
             globalThis.runReads=function(count) {{let n=0;for(let i=0;i<count;i++) n+=read(root);return n}};\n\
             %PrepareFunctionForOptimization(runReads); runReads(100000); runReads(100000);\n\
             %OptimizeFunctionOnNextCall(runReads); runReads(100000);\n\
             String(%GetOptimizationStatus(read))"
        );
        let status = run(scope, &setup)
            .to_rust_string_lossy(scope)
            .parse::<u32>()
            .unwrap();
        // V8 15.8 runtime.h: kOptimized is bit3; bit4 names Maglev.
        assert_ne!(status & 8, 0);
        let loop_status_before = run(scope, "String(%GetOptimizationStatus(runReads))")
            .to_rust_string_lossy(scope)
            .parse::<u32>()
            .unwrap();
        assert_ne!(loop_status_before & 8, 0);
        let source = v8::String::new(scope, "runReads(100000)").unwrap();
        let code = v8::Script::compile(scope, source, None).unwrap();
        let start = Instant::now();
        let result = code.run(scope).unwrap();
        let nanoseconds = start.elapsed().as_nanos();
        assert_eq!(result.integer_value(scope), Some(100000));
        let loop_status_after = run(scope, "String(%GetOptimizationStatus(runReads))")
            .to_rust_string_lossy(scope)
            .parse::<u32>()
            .unwrap();
        assert_ne!(loop_status_after & 8, 0);
        println!(
            "{{\"documents\":{documents},\"slow\":{slow},\"iterations\":100000,\"optimizationStatus\":{status},\"loopStatusBefore\":{loop_status_before},\"loopStatusAfter\":{loop_status_after},\"nanoseconds\":{nanoseconds},\"v8\":\"{}\",\"flags\":\"{flags}\"}}",
            v8::V8::get_version()
        );
        browser_env::reset();
    }
}
