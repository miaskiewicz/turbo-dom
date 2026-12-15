//! Run original classic scripts in one V8 context with a parsed HTML fixture.
//! The supplied stream stand-in only schedules sink calls; this is not a
//! conformance test of the embedder's Web Streams implementation.
use turbo_dom_browser_env::browser_env;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("pass a JavaScript probe path")?;
    let scripts: Vec<String> = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let html_path = std::env::args().nth(2).ok_or("pass an HTML fixture path")?;
    let html = std::fs::read_to_string(html_path)?;
    let platform = v8::new_default_platform(0, false).make_shared();
    v8::V8::initialize_platform(platform);
    v8::V8::initialize();
    eprintln!(
        "turbo-dom {}, V8 {}",
        env!("CARGO_PKG_VERSION"),
        v8::V8::get_version()
    );
    let isolate = &mut v8::Isolate::new(Default::default());
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        browser_env::install_independent_html(scope, &html);
        // Experimental host is opt-in until full File API review is complete.
        if std::env::var_os("TURBO_DOM_WPT_EXPERIMENTAL_FILE_HOST").is_some()
            && !browser_env::install_blob_file_form_data_host(scope)
        {
            return Err("experimental File host setup failed".into());
        }
        v8::tc_scope!(let scope, scope);
        let setup = v8::String::new(scope, include_str!("parity_stream_standins.js")).unwrap();
        v8::Script::compile(scope, setup, None)
            .and_then(|code| code.run(scope))
            .ok_or("stand-in setup failed")?;
        browser_env::install_chrome158_surface(scope);
        let namespace = browser_env::engine_namespace(scope).ok_or("engine namespace missing")?;
        let key = v8::String::new(scope, "__parityEngine").unwrap();
        let global = scope.get_current_context().global(scope);
        global.set(scope, key.into(), namespace.into());
        let css = v8::String::new(scope, "((ns)=>{delete globalThis.__parityEngine;globalThis.CSS={supports(...args){return args.length>1?ns.cssSupportsProperty(args[0],args[1]):ns.cssSupports(args[0]);}}})(__parityEngine)").unwrap();
        v8::Script::compile(scope, css, None)
            .and_then(|code| code.run(scope))
            .ok_or("CSS setup failed")?;
        let prelude = r#"globalThis.__wptTasks=[];globalThis.setTimeout=(fn,delay)=>{if(!delay)__wptTasks.push(fn);return 1};globalThis.clearTimeout=()=>{};globalThis.__wptResults=[];globalThis.__wptComplete=null;"#;
        let source = v8::String::new(scope, prelude).unwrap();
        v8::Script::compile(scope, source, None)
            .and_then(|code| code.run(scope))
            .ok_or("prelude failed")?;
        for (index, script) in scripts.iter().enumerate() {
            let source = v8::String::new(scope, script).ok_or("script exceeds V8 string limit")?;
            if v8::Script::compile(scope, source, None)
                .and_then(|code| code.run(scope))
                .is_none()
            {
                return Err(format!("classic script {index} failed").into());
            }
            if index == 0 {
                let registration = r#"setup({explicit_done:true,output:false});add_result_callback(t=>__wptResults.push({name:t.name,status:t.status,message:t.message}));add_completion_callback((_,s)=>__wptComplete={status:s.status,message:s.message});"#;
                let source = v8::String::new(scope, registration).unwrap();
                v8::Script::compile(scope, source, None)
                    .and_then(|code| code.run(scope))
                    .ok_or("harness registration failed")?;
            }
        }
        let finish = r#"(async()=>{dispatchEvent(new Event('load'));done();for(let n=0;__wptTasks.length&&n<1000;n++)__wptTasks.shift()();await Promise.resolve();return JSON.stringify({results:__wptResults,complete:__wptTasks.length?null:__wptComplete})})()"#;
        let source = v8::String::new(scope, finish).unwrap();
        let value = v8::Script::compile(scope, source, None)
            .and_then(|code| code.run(scope))
            .ok_or("finish failed")?;
        let promise = v8::Local::<v8::Promise>::try_from(value)
            .map_err(|_| "finish must return a promise")?;
        for _ in 0..10_000 {
            if promise.state() != v8::PromiseState::Pending {
                break;
            }
            scope.perform_microtask_checkpoint();
        }
        let result = promise.result(scope).to_rust_string_lossy(scope);
        if promise.state() != v8::PromiseState::Fulfilled {
            return Err(result.into());
        }
        println!("{result}");
        browser_env::reset();
    }
    Ok(())
}
