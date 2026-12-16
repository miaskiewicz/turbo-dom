//! Run original classic scripts in one V8 context with a parsed HTML fixture.
//! The supplied stream stand-in only schedules sink calls; this is not a
//! conformance test of the embedder's Web Streams implementation.
use turbo_dom_browser_env::browser_env;

fn terminate_test_task(
    scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    scope.terminate_execution();
}

fn dispatch_lifecycle_event<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    constructor: v8::Local<'s, v8::Function>,
    target: v8::Local<'s, v8::Object>,
    name: &str,
    bubbles: bool,
) -> Option<bool> {
    let kind = v8::String::new(scope, name)?;
    let init = v8::Object::new(scope);
    let null = v8::null(scope);
    if init.set_prototype(scope, null.into()) != Some(true) {
        return None;
    }
    let key = v8::String::new(scope, "bubbles")?;
    let value = v8::Boolean::new(scope, bubbles);
    if init.create_data_property(scope, key.into(), value.into()) != Some(true) {
        return None;
    }
    let event = constructor.new_instance(scope, &[kind.into(), init.into()])?;
    // Test-only faults exercise missing records and unsupported targets.
    let fault = std::env::var_os("TURBO_DOM_WPT_TEST_LIFECYCLE_FAULT");
    let event = if fault.as_deref() == Some(std::ffi::OsStr::new("record")) {
        v8::Object::new(scope)
    } else {
        event
    };
    let target = if fault.as_deref() == Some(std::ffi::OsStr::new("target")) {
        v8::Object::new(scope)
    } else {
        target
    };
    browser_env::dispatch_host_event_checked(scope, event, target)
}

fn readiness_matches(
    scope: &mut v8::PinScope,
    guard: v8::Local<v8::Function>,
    expected: &str,
) -> bool {
    let Some(value) = v8::String::new(scope, expected) else {
        return false;
    };
    let receiver = v8::undefined(scope);
    guard
        .call(scope, receiver.into(), &[value.into()])
        .is_some_and(|value| value.is_true())
}

mod wpt_conformance;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let conformance = wpt_conformance::selected()?;
    let path = std::env::args()
        .nth(1)
        .ok_or("pass a JavaScript probe path")?;
    let scripts: Vec<String> = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let html_path = std::env::args().nth(2).ok_or("pass an HTML fixture path")?;
    let html = std::fs::read_to_string(html_path)?;
    let mode = std::env::args().nth(3);
    let canonical_assertions = std::env::args()
        .skip(3)
        .any(|arg| arg == "--canonical-assertions");
    let stage_origin = mode.as_deref() == Some("--stage-range-origin");
    let fixture_url = if stage_origin {
        let url = std::env::args().nth(4).ok_or("fixture URL required")?;
        if !matches!(
            url.as_str(),
            "http://wpt.test/dom/ranges/Range-set.html"
                | "http://wpt.test/dom/ranges/Range-selectNode.html"
                | "http://wpt.test/dom/ranges/Range-compareBoundaryPoints.html"
                | "http://wpt.test/dom/ranges/Range-isPointInRange.html"
                | "http://wpt.test/dom/ranges/Range-comparePoint.html"
                | "http://wpt.test/dom/ranges/Range-intersectsNode.html"
        ) {
            return Err("unreviewed fixture URL".into());
        }
        Some(url)
    } else {
        None
    };
    let stage_lifecycle = stage_origin || mode.as_deref() == Some("--stage-range-lifecycle");
    let stage_range = stage_lifecycle || mode.as_deref() == Some("--stage-range-scripts");
    let defer_tail = stage_range || mode.as_deref() == Some("--defer-final-lf");
    if stage_range && scripts.len() < 3 {
        return Err("invalid staged Range scripts".into());
    }
    let html = if defer_tail {
        let prefix = html
            .strip_suffix("</script>\n")
            .ok_or("unexpected deferred-tail fixture")?;
        format!("{prefix}</script>")
    } else {
        html
    };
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
        let context = if stage_origin {
            #[cfg(feature = "host-internals")]
            {
                let template =
                    turbo_dom_browser_env::host_internals::auxiliary_window_template(scope);
                v8::Context::new(
                    scope,
                    v8::ContextOptions {
                        global_template: Some(template),
                        ..Default::default()
                    },
                )
            }
            #[cfg(not(feature = "host-internals"))]
            {
                return Err("host internals required for fixture origin".into());
            }
        } else {
            v8::Context::new(scope, Default::default())
        };
        if stage_origin {
            let origin = v8::String::new(scope, "http://wpt.test").ok_or("origin unavailable")?;
            context.set_security_token(origin.into());
        }
        let scope = &mut v8::ContextScope::new(scope, context);
        browser_env::set_dom_conformance(scope, conformance);
        browser_env::install_independent_html(scope, &html);
        if let Some(url) = fixture_url.as_deref() {
            #[cfg(feature = "host-internals")]
            {
                let global = context.global(scope);
                let key = v8::String::new(scope, "document").unwrap();
                let document = global
                    .get(scope, key.into())
                    .ok_or("document unavailable")?;
                let document = v8::Local::<v8::Object>::try_from(document)?;
                // Test-only failures never admit an unseeded fixture.
                let fault = std::env::var_os("TURBO_DOM_WPT_TEST_ORIGIN_FAULT");
                let seed_url = if fault.as_deref() == Some(std::ffi::OsStr::new("seed")) {
                    "invalid"
                } else {
                    url
                };
                if !turbo_dom_browser_env::host_internals::seed_primary_document_location(
                    scope, document, seed_url,
                ) || fault.as_deref() == Some(std::ffi::OsStr::new("window"))
                    || !turbo_dom_browser_env::host_internals::install_auxiliary_context(
                        scope, context, url, None,
                    )
                {
                    return Err("fixture origin setup failed".into());
                }
            }
            #[cfg(not(feature = "host-internals"))]
            {
                let _ = url;
                return Err("host internals required for fixture origin".into());
            }
        }
        // Experimental host is opt-in until full File API review is complete.
        if std::env::var_os("TURBO_DOM_WPT_EXPERIMENTAL_FILE_HOST").is_some()
            && !browser_env::install_blob_file_form_data_host(scope)
        {
            return Err("experimental File host setup failed".into());
        }
        // Test-only interruption; ordinary runs do not expose this callback.
        if std::env::var_os("TURBO_DOM_WPT_TEST_TERMINATE_LIFECYCLE").as_deref()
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
        let lifecycle = if stage_lifecycle {
            let global = context.global(scope);
            let document_key = v8::String::new(scope, "document").unwrap();
            let document = global
                .get(scope, document_key.into())
                .ok_or("document unavailable")?;
            let document = v8::Local::<v8::Object>::try_from(document)?;
            let token =
                browser_env::begin_host_parser(scope, document).ok_or("host parser unavailable")?;
            let event_key = v8::String::new(scope, "Event").unwrap();
            let event = global
                .get(scope, event_key.into())
                .ok_or("Event unavailable")?;
            let event = v8::Local::<v8::Function>::try_from(event)?;
            Some((document, token, event, global))
        } else {
            None
        };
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
        wpt_conformance::attest(scope, conformance)?;
        let source = v8::String::new(scope, prelude).unwrap();
        v8::Script::compile(scope, source, None)
            .and_then(|code| code.run(scope))
            .ok_or("prelude failed")?;
        // The pinned fixtures have a final LF after the closing script. Capture the
        // parser's body and native methods before fixture code can replace them.
        let restore_tail = if defer_tail {
            let code = v8::String::new(scope, r#"(()=>{const body=document.body,doc=document,create=document.createTextNode,append=Node.prototype.appendChild,contains=Node.prototype.contains,parent=Object.getOwnPropertyDescriptor(Node.prototype,'parentNode').get,apply=Reflect.apply,originalParent=apply(parent,body,[]);return ()=>{if(!apply(contains,doc,[body])||apply(parent,body,[])!==originalParent)throw Error('parser body unavailable');return apply(append,body,[apply(create,doc,['\n'])])}})()"#).unwrap();
            let value = v8::Script::compile(scope, code, None)
                .and_then(|code| code.run(scope))
                .ok_or("deferred-tail capture failed")?;
            Some(v8::Local::<v8::Function>::try_from(value)?)
        } else {
            None
        };
        // The five pinned fixtures have three parser-blocking source scripts and
        // a suppressed reporter. Keep future parser nodes private until their turn.
        let advance_range = if stage_range {
            let code = v8::String::new(scope, r#"(()=>{
              const doc=document,body=doc.body,apply=Reflect.apply,append=Node.prototype.appendChild,remove=Node.prototype.removeChild,
                contains=Node.prototype.contains,parent=Object.getOwnPropertyDescriptor(Node.prototype,'parentNode').get,
                owner=Object.getOwnPropertyDescriptor(Node.prototype,'ownerDocument').get,
                last=Object.getOwnPropertyDescriptor(Node.prototype,'lastChild').get,attr=Element.prototype.getAttribute,
                nodes=Array.from(body.childNodes),originalParent=apply(parent,body,[]);
              if(nodes.length!==9||nodes.map(n=>n.nodeName).join(',')!=='DIV,#text,SCRIPT,#text,SCRIPT,#text,SCRIPT,#text,SCRIPT'||
                 nodes[1].data!=='\n'||nodes[3].data!=='\n'||nodes[5].data!=='\n'||nodes[7].data!=='\n'||
                 apply(attr,nodes[0],['id'])!=='log'||apply(attr,nodes[2],['src'])!=='/resources/testharness.js'||
                 apply(attr,nodes[4],['src'])!=='/resources/testharnessreport.js'||apply(attr,nodes[6],['src'])!=='../common.js'||
                 apply(attr,nodes[8],['src'])!==null)throw Error('unexpected parser nodes');
              for(let i=3;i<9;i++)apply(remove,body,[nodes[i]]);
              let phase=1;
              return (stage,tail)=>{
                if(stage===5){if(!apply(contains,doc,[body])||apply(parent,body,[])!==originalParent||apply(last,body,[])!==tail)throw Error('parser body unavailable');return;}
                if(stage!==phase++||!apply(contains,doc,[body])||apply(parent,body,[])!==originalParent)throw Error('parser body unavailable');
                const start=stage===1?3:stage===2?5:stage===3?7:-1;
                const anchor=stage===1?nodes[2]:stage===2?nodes[4]:stage===3?nodes[6]:nodes[8];
                if(apply(last,body,[])!==anchor)throw Error('parser insertion point changed');
                if(stage===4)return;
                if(start<0||apply(parent,nodes[start],[])!==null||apply(parent,nodes[start+1],[])!==null||
                   apply(owner,nodes[start],[])!==doc||apply(owner,nodes[start+1],[])!==doc)throw Error('parser nodes unavailable');
                apply(append,body,[nodes[start]]);apply(append,body,[nodes[start+1]]);
              };
            })()"#).unwrap();
            let value = v8::Script::compile(scope, code, None)
                .and_then(|code| code.run(scope))
                .ok_or("staged Range capture failed")?;
            Some(v8::Local::<v8::Function>::try_from(value)?)
        } else {
            None
        };
        let ready_guard = if stage_lifecycle {
            let code = v8::String::new(scope, r#"(()=>{const doc=document,proto=Document.prototype,descriptor=Object.getOwnPropertyDescriptor,own=Object.hasOwn,apply=Reflect.apply,get=descriptor(proto,'readyState').get;return expected=>!own(doc,'readyState')&&descriptor(proto,'readyState')?.get===get&&apply(get,doc,[])===expected})()"#).unwrap();
            let value = v8::Script::compile(scope, code, None)
                .and_then(|code| code.run(scope))
                .ok_or("readiness capture failed")?;
            Some(v8::Local::<v8::Function>::try_from(value)?)
        } else {
            None
        };
        let origin_guard = if let Some(url) = fixture_url.as_deref() {
            let code = v8::String::new(scope, r#"(()=>{const g=globalThis,doc=document,dp=Document.prototype,np=Node.prototype,descriptor=Object.getOwnPropertyDescriptor,own=Object.hasOwn,apply=Reflect.apply,loc=descriptor(g,'location')?.value,url=descriptor(dp,'URL')?.get,uri=descriptor(dp,'documentURI')?.get,base=descriptor(np,'baseURI')?.get,opener=descriptor(g,'opener');return expected=>{const current=descriptor(g,'location'),href=descriptor(loc,'href'),origin=descriptor(loc,'origin'),open=descriptor(g,'opener');return !!url&&!!uri&&!!base&&!!opener?.get&&!own(doc,'URL')&&!own(doc,'documentURI')&&!own(doc,'baseURI')&&descriptor(dp,'URL')?.get===url&&descriptor(dp,'documentURI')?.get===uri&&descriptor(np,'baseURI')?.get===base&&current?.value===loc&&href?.value===expected&&origin?.value==='http://wpt.test'&&open?.get===opener.get&&open?.set===opener.set&&apply(opener.get,g,[])===null&&apply(url,doc,[])===expected&&apply(uri,doc,[])===expected&&apply(base,doc,[])===expected}})()"#).unwrap();
            let value = v8::Script::compile(scope, code, None)
                .and_then(|code| code.run(scope))
                .ok_or("origin capture failed")?;
            let guard = v8::Local::<v8::Function>::try_from(value)?;
            if !readiness_matches(scope, guard, url) {
                return Err("fixture origin verification failed".into());
            }
            Some(guard)
        } else {
            None
        };
        let mut partial_snapshot: Option<v8::Local<v8::Function>> = None;
        macro_rules! fail_with_partial {
            ($reason:expr) => {{
                let reason = $reason;
                if scope.has_terminated() || scope.is_execution_terminating() {
                    return Err(format!("{reason}; execution terminated").into());
                }
                scope.reset();
                let Some(snapshot) = partial_snapshot else {
                    return Err(format!("{reason}; harness not registered").into());
                };
                let receiver = v8::undefined(scope);
                let Some(value) = snapshot.call(scope, receiver.into(), &[]) else {
                    return Err(format!("{reason}; result snapshot failed").into());
                };
                let partial: serde_json::Value =
                    serde_json::from_str(&value.to_rust_string_lossy(scope))?;
                if !partial.is_array() {
                    return Err(format!("{reason}; invalid result snapshot").into());
                }
                println!(
                    "{}",
                    serde_json::json!({
                        "outcome": "harness-error",
                        "reason": reason,
                        "results": [],
                        "partialResults": partial,
                        "complete": null,
                    })
                );
                browser_env::reset();
                return Ok(());
            }};
        }
        for (index, script) in scripts.iter().enumerate() {
            if let Some(url) = fixture_url.as_deref() {
                if !origin_guard.is_some_and(|guard| readiness_matches(scope, guard, url)) {
                    fail_with_partial!("fixture origin changed".to_string());
                }
            }
            if let Some((document, token, _, _)) = lifecycle {
                if !browser_env::host_parser_is_current(scope, document, token)
                    || !ready_guard.is_some_and(|guard| readiness_matches(scope, guard, "loading"))
                {
                    fail_with_partial!("host parser lifecycle retired".to_string());
                }
            }
            if let Some(advance) = advance_range {
                let stages: &[i32] = if index == 1 {
                    &[1, 2]
                } else if index == scripts.len() - 1 {
                    &[3]
                } else {
                    &[]
                };
                for stage in stages {
                    // Test-only interruption immediately before a parser checkpoint.
                    if *stage == 1
                        && std::env::var_os("TURBO_DOM_WPT_TEST_TERMINATE_STAGE").as_deref()
                            == Some(std::ffi::OsStr::new("1"))
                    {
                        scope.terminate_execution();
                    }
                    scope.perform_microtask_checkpoint();
                    if scope.has_terminated() || scope.is_execution_terminating() {
                        fail_with_partial!("staged Range insertion failed".to_string());
                    }
                    let receiver = v8::undefined(scope);
                    let stage = v8::Integer::new(scope, *stage);
                    if advance
                        .call(scope, receiver.into(), &[stage.into()])
                        .is_none()
                    {
                        fail_with_partial!("staged Range insertion failed".to_string());
                    }
                    scope.perform_microtask_checkpoint();
                    if scope.has_terminated() || scope.is_execution_terminating() {
                        fail_with_partial!("staged Range insertion failed".to_string());
                    }
                }
            }
            let source = v8::String::new(scope, script).ok_or("script exceeds V8 string limit")?;
            if v8::Script::compile(scope, source, None)
                .and_then(|code| code.run(scope))
                .is_none()
            {
                fail_with_partial!(format!("classic script {index} failed"));
            }
            if index == 0 {
                let registration = r#"(()=>{const rows=[];Object.setPrototypeOf(rows,null);const stringify=JSON.stringify,create=Object.create,apply=Reflect.apply;setup({explicit_done:true,output:false});add_result_callback(t=>{const target=__wptResults,push=target.push,name=t.name,status=t.status,message=t.message,row=create(null);row.name=typeof name==='string'?name:null;row.status=typeof status==='number'?status:null;row.message=typeof message==='string'?message:null;apply(push,target,[{name,status,message}]);rows[rows.length]=row});add_completion_callback((_,s)=>__wptComplete={status:s.status,message:s.message});return ()=>stringify(rows)})()"#;
                let source = v8::String::new(scope, registration).unwrap();
                let value = v8::Script::compile(scope, source, None)
                    .and_then(|code| code.run(scope))
                    .ok_or("harness registration failed")?;
                partial_snapshot = Some(v8::Local::<v8::Function>::try_from(value)?);
            }
        }
        let mut final_tail = None;
        if let Some(restore) = restore_tail {
            // Parser resumes after the script checkpoint, then delivers tail
            // mutations before the synthetic load event.
            scope.perform_microtask_checkpoint();
            if scope.has_terminated() {
                fail_with_partial!("deferred-tail restoration failed".to_string());
            }
            let receiver = v8::undefined(scope);
            if let Some(advance) = advance_range {
                let stage = v8::Integer::new(scope, 4);
                if advance
                    .call(scope, receiver.into(), &[stage.into()])
                    .is_none()
                {
                    fail_with_partial!("staged Range insertion failed".to_string());
                }
            }
            let Some(tail) = restore.call(scope, receiver.into(), &[]) else {
                fail_with_partial!("deferred-tail restoration failed".to_string());
            };
            final_tail = Some(tail);
            scope.perform_microtask_checkpoint();
            if scope.has_terminated() || scope.is_execution_terminating() {
                fail_with_partial!("deferred-tail restoration failed".to_string());
            }
            if let Some(url) = fixture_url.as_deref() {
                if !origin_guard.is_some_and(|guard| readiness_matches(scope, guard, url)) {
                    fail_with_partial!("fixture origin changed".to_string());
                }
            }
            if let Some((document, token, event, global)) = lifecycle {
                let Some(advance) = advance_range else {
                    return Err("parser stage unavailable".into());
                };
                for index in 0..4 {
                    if (index == 0
                        && !browser_env::advance_host_parser(scope, document, token, false))
                        || (index == 2
                            && !browser_env::advance_host_parser(scope, document, token, true))
                    {
                        fail_with_partial!("host parser lifecycle retired".to_string());
                    }
                    let expected = if index < 2 { "interactive" } else { "complete" };
                    if !ready_guard.is_some_and(|guard| readiness_matches(scope, guard, expected)) {
                        fail_with_partial!("host parser readiness changed".to_string());
                    }
                    let (target, name, bubbles) = match index {
                        0 | 2 => (document, "readystatechange", false),
                        1 => (document, "DOMContentLoaded", true),
                        _ => (global, "load", false),
                    };
                    if dispatch_lifecycle_event(scope, event, target, name, bubbles) != Some(false)
                    {
                        fail_with_partial!("host parser lifecycle event failed".to_string());
                    }
                    scope.perform_microtask_checkpoint();
                    if scope.has_terminated()
                        || scope.is_execution_terminating()
                        || !browser_env::host_parser_is_current(scope, document, token)
                        || !ready_guard
                            .is_some_and(|guard| readiness_matches(scope, guard, expected))
                    {
                        fail_with_partial!("host parser lifecycle retired".to_string());
                    }
                    if let Some(url) = fixture_url.as_deref() {
                        if !origin_guard.is_some_and(|guard| readiness_matches(scope, guard, url)) {
                            fail_with_partial!("fixture origin changed".to_string());
                        }
                    }
                    let stage = v8::Integer::new(scope, 5);
                    if advance
                        .call(scope, receiver.into(), &[stage.into(), tail])
                        .is_none()
                    {
                        fail_with_partial!("host parser lifecycle body changed".to_string());
                    }
                }
            }
        }
        let finish = if stage_lifecycle {
            r#"(async()=>{done();for(let n=0;__wptTasks.length&&n<1000;n++)__wptTasks.shift()();await Promise.resolve();return JSON.stringify({results:__wptResults,complete:__wptTasks.length?null:__wptComplete})})()"#
        } else {
            r#"(async()=>{dispatchEvent(new Event('load'));done();for(let n=0;__wptTasks.length&&n<1000;n++)__wptTasks.shift()();await Promise.resolve();return JSON.stringify({results:__wptResults,complete:__wptTasks.length?null:__wptComplete})})()"#
        };
        let finish = if canonical_assertions {
            let needle = "return JSON.stringify({results:";
            if finish.matches(needle).count() != 1 {
                return Err("canonical classic completion boundary changed".into());
            }
            finish.replace(needle,"return __nativeClassicCanonicalStringify({assertionHost:__nativeClassicCanonicalReceipt(),results:")
        } else {
            finish.to_owned()
        };
        let source = v8::String::new(scope, &finish).unwrap();
        let Some(value) = v8::Script::compile(scope, source, None).and_then(|code| code.run(scope))
        else {
            fail_with_partial!("classic completion failed".to_string());
        };
        let promise = v8::Local::<v8::Promise>::try_from(value)
            .map_err(|_| "finish must return a promise")?;
        for _ in 0..10_000 {
            if scope.has_terminated() {
                fail_with_partial!("classic completion failed".to_string());
            }
            if promise.state() != v8::PromiseState::Pending {
                break;
            }
            scope.perform_microtask_checkpoint();
        }
        if scope.has_terminated() || promise.state() != v8::PromiseState::Fulfilled {
            fail_with_partial!("classic completion failed".to_string());
        }
        let result = promise.result(scope).to_rust_string_lossy(scope);
        // done() callbacks and queued tasks are guest code too. They must not
        // retire the parser or change the origin after the last load guard.
        if let Some(url) = fixture_url.as_deref() {
            if !origin_guard.is_some_and(|guard| readiness_matches(scope, guard, url)) {
                fail_with_partial!("fixture origin changed".to_string());
            }
        }
        if let Some((document, token, _, _)) = lifecycle {
            if !browser_env::host_parser_is_current(scope, document, token)
                || !ready_guard.is_some_and(|guard| readiness_matches(scope, guard, "complete"))
            {
                fail_with_partial!("host parser lifecycle retired".to_string());
            }
        }
        if let (Some(advance), Some(tail)) = (advance_range, final_tail) {
            let receiver = v8::undefined(scope);
            let stage = v8::Integer::new(scope, 5);
            if advance
                .call(scope, receiver.into(), &[stage.into(), tail])
                .is_none()
            {
                fail_with_partial!("host parser lifecycle body changed".to_string());
            }
        }
        if defer_tail {
            let mut report: serde_json::Value = serde_json::from_str(&result)?;
            report
                .as_object_mut()
                .ok_or("invalid classic report")?
                .insert(
                    "classicParserTail".into(),
                    if stage_origin {
                        "staged-range-origin-v4"
                    } else if stage_lifecycle {
                        "staged-range-lifecycle-v3"
                    } else if stage_range {
                        "staged-range-scripts-v2"
                    } else {
                        "one-lf-after-final-script-v1"
                    }
                    .into(),
                );
            if let Some(url) = fixture_url {
                report
                    .as_object_mut()
                    .ok_or("invalid classic report")?
                    .insert("classicOrigin".into(), url.into());
            }
            println!("{report}");
        } else {
            println!("{result}");
        }
        browser_env::reset();
    }
    Ok(())
}
