use super::*;
#[test]
fn created_document_has_genuine_stream_methods() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    let source=v8::String::new(scope,"JSON.stringify((()=>{const d=document.implementation.createHTMLDocument('');return ['open','write','writeln','close'].map(k=>typeof d[k]);})())").unwrap();
    let actual = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(actual, r#"["function","function","function","function"]"#);
    reset();
}
#[test]
fn created_and_iframe_streams_match_chrome() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    eprintln!("V8 runtime: {}", v8::V8::get_version());
    v8::tc_scope!(let scope,scope);
    let source = v8::String::new(scope, include_str!("document_stream_probe.js")).unwrap();
    let actual = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap_or_else(|| {
            panic!(
                "{}",
                crate::browser_env::crate_surface::harness_tests::thrown(scope.exception(), scope)
            )
        });
    let actual = v8::json::stringify(scope, actual)
        .unwrap()
        .to_rust_string_lossy(scope);
    let actual: serde_json::Value = serde_json::from_str(&actual).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("document_stream_chrome158.json")).unwrap();
    let jsdom: serde_json::Value =
        serde_json::from_str(include_str!("document_stream_jsdom.json")).unwrap();
    assert_eq!(jsdom["probeSha256"], expected["probeSha256"]);
    use sha2::Digest;
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("document_stream_probe.js"))
        ),
        expected["probeSha256"].as_str().unwrap()
    );
    for key in [
        "created",
        "iframe",
        "convert",
        "units",
        "shadow",
        "ranges",
        "instructions",
        "reparent",
        "appendBoundaries",
        "rangeLifecycle",
        "rangeOldContainer",
        "selectedRangeSetter",
        "frameAnimations",
        "openArguments",
    ] {
        assert_eq!(
            actual[key], expected["result"][key],
            "{key}\nfull actual {actual}"
        );
    }
    for key in ["receiver", "xml", "symbol", "animationReceiver"] {
        assert_eq!(
            actual[key]["error"], expected["result"][key]["error"],
            "{key}"
        );
    }
    reset();
}
fn evaluate(scope: &mut v8::PinScope, source: &str) -> String {
    v8::tc_scope!(let scope,scope);
    let source = v8::String::new(scope, source).unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap_or_else(|| {
            panic!(
                "{}",
                crate::browser_env::crate_surface::harness_tests::thrown(scope.exception(), scope)
            )
        })
        .to_rust_string_lossy(scope)
}
fn run(source: &str) -> String {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    let result = evaluate(scope, source);
    reset();
    result
}
#[test]
fn handler_document_open_erases_attached_handlers_but_keeps_attributes() {
    assert_eq!(
        run(r#"JSON.stringify((()=>{
          globalThis.openHandlerCalls=0;
          const lazy=document.createElement('button');
          lazy.setAttribute('onclick','openHandlerCalls+=1');
          const compiled=document.createElement('button');
          compiled.setAttribute('onclick','openHandlerCalls+=10');
          const detached=document.createElement('button');
          detached.setAttribute('onclick','openHandlerCalls+=100');
          document.body.append(lazy,compiled);
          const before=typeof compiled.onclick;
          document.open();
          const erased=[lazy.onclick,compiled.onclick].map(value=>value===null);
          const attributes=[lazy.getAttribute('onclick'),compiled.getAttribute('onclick')];
          lazy.click();compiled.click();detached.click();
          const afterOpen=openHandlerCalls;
          lazy.setAttribute('onclick','openHandlerCalls+=1000');
          lazy.click();
          return [before,erased,attributes,afterOpen,openHandlerCalls];
        })())"#),
        r#"["function",[true,true],["openHandlerCalls+=1","openHandlerCalls+=10"],100,1100]"#
    );
}
#[test]
fn stream_capabilities_fail_before_unsupported_element_insertion() {
    assert_eq!(
        run(r#"JSON.stringify((()=>{
      const f=document.createElement('iframe');document.body.append(f);const d=f.contentDocument;
      const rows=[];
      for(const input of ['<script>globalThis.leak=1</script>','<script type="application/json">{}</script>','<x-example>','<p is="x-example">','<template><b>']){
        d.open();d.write('<p id=before>ok</p>');let error;try{d.write(input)}catch(e){error=e.name};rows.push([error,d.body.innerHTML]);d.close();
      }
      const inert=document.implementation.createHTMLDocument('');inert.open();inert.write('<script>globalThis.leak=2</script><p>ok</p>');inert.close();
      rows.push([typeof f.contentWindow.leak,typeof globalThis.leak,inert.querySelector('script').textContent]);return rows;
    })())"#),
        r#"[["NotSupportedError","<p id=\"before\">ok</p>"],["NotSupportedError","<p id=\"before\">ok</p>"],["NotSupportedError","<p id=\"before\">ok</p>"],["NotSupportedError","<p id=\"before\">ok</p>"],["NotSupportedError","<p id=\"before\">ok</p>"],["undefined","undefined","globalThis.leak=2"]]"#
    );
}
#[test]
fn closing_reentrant_open_preserves_the_new_stream() {
    assert_eq!(
        run(
            r#"JSON.stringify((()=>{const d=document.implementation.createHTMLDocument('');d.open();d.write('<p>old');const seen=[];d.addEventListener('readystatechange',()=>{seen.push(d.readyState);if(d.readyState==='interactive'){d.open();d.write('<p>new');}});d.close();const result=[seen,d.readyState,d.body.textContent];d.close();result.push(d.readyState);return result;})())"#
        ),
        r#"[["interactive"],"loading","new","complete"]"#
    );
}
#[test]
fn untouched_and_host_readiness_are_preserved() {
    assert_eq!(
        run(
            r#"JSON.stringify((()=>{const initial=document.readyState;let state='loading';Object.defineProperty(document,'readyState',{configurable:true,get(){return state}});const loading=document.readyState;state='interactive';const interactive=document.readyState;const d=document.implementation.createHTMLDocument('');d.open();d.write('<p>x');return [initial,loading,interactive,document.readyState,d.readyState];})())"#
        ),
        r#"["complete","loading","interactive","interactive","loading"]"#
    );
}
#[test]
fn parser_mutations_update_observers_and_live_collections() {
    assert_eq!(
        run(
            r#"JSON.stringify((()=>{const d=document.implementation.createHTMLDocument('');d.open();const list=d.getElementsByTagName('p'),observer=new MutationObserver(()=>{});observer.observe(d,{childList:true,subtree:true,characterData:true});d.write('<p id=a>one');const first=d.getElementById('a');const count=list.length;d.write('two</p><p id=b>three');d.close();const records=observer.takeRecords();return [count,list.length,first===list[0],first.textContent,records.some(r=>r.type==='childList'),records.some(r=>r.type==='characterData')];})())"#
        ),
        r#"[1,2,true,"onetwo",true,true]"#
    );
}
#[test]
fn retained_frame_document_and_borrowed_methods_keep_native_ownership() {
    assert_eq!(
        run(
            r#"JSON.stringify((()=>{const frame=document.createElement('iframe');document.body.append(frame);const w=frame.contentWindow,d=frame.contentDocument,ChildDocument=w.Document,open=Document.prototype.open,write=Document.prototype.write;const before=[d.defaultView===w,frame.contentWindow===w];frame.remove();const removed=[d.defaultView===null,d.defaultView===w,frame.contentWindow===null];open.call(d);write.call(d,'<p id=a>child');d.close();return {before,removed,after:[d.defaultView===w,d.defaultView===null,typeof w.Document,d instanceof ChildDocument,d.open===ChildDocument.prototype.open,d.open!==Document.prototype.open,d.getElementById('a').ownerDocument===d,document.getElementById('a')===null]};})())"#
        ),
        r#"{"before":[true,true],"removed":[true,false,true],"after":[false,true,"function",true,true,true,true,true]}"#
    );
}
#[test]
fn trusted_html_keeps_brand_and_mixed_input_enforces_policy_once() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    let code = v8::String::new(
        scope,
        "(op,...args)=>{if(op==='sink'){sinkCalls.push(args);return false;}return true;}",
    )
    .unwrap();
    let callback = v8::Script::compile(scope, code, None)
        .unwrap()
        .run(scope)
        .unwrap();
    trusted_types::install_policy(
        scope,
        v8::Local::<v8::Function>::try_from(callback).unwrap(),
    )
    .unwrap();
    let result = evaluate(
        scope,
        r#"JSON.stringify((()=>{globalThis.sinkCalls=[];const d=document.implementation.createHTMLDocument(''),p=trustedTypes.createPolicy('stream',{createHTML:s=>s}),a=p.createHTML('<p>A'),b=p.createHTML('B</p>');Object.defineProperty(a,'toString',{value(){throw Error('untrusted coercion')}});d.open();d.writeln(a,b);const before=d.body.innerHTML;let error;try{d.write(a,'plain')}catch(e){error=e.name};return [before,error,d.body.innerHTML,sinkCalls];})())"#,
    );
    assert_eq!(
        result,
        r#"["<p>AB</p>\n","TypeError","<p>AB</p>\n",[["TrustedHTML","Document write","<p>Aplain"]]]"#
    );
    reset();
}
#[test]
fn frame_document_style_owner_survives_open_and_srcdoc() {
    assert_eq!(
        run(
            r#"JSON.stringify((()=>{const f=document.createElement('iframe');f.style.width='240px';f.srcdoc='<p id=old>old</p>';document.body.append(f);const w=f.contentWindow,d=f.contentDocument,old=d.getElementById('old');d.open();d.write('<style>p{color:blue}@media(max-width:250px){p{color:red}}</style><p id=new>new');d.close();const n=d.getElementById('new');return [!!old,w.innerWidth,n.ownerDocument===d,getComputedStyle(n).color,w.getComputedStyle(n).color];})())"#
        ),
        r#"[true,240,true,"rgb(255, 0, 0)","rgb(255, 0, 0)"]"#
    );
}
#[test]
fn host_replacement_retires_open_parser_without_changing_owner() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    evaluate(scope,"globalThis.hostState='loading';Object.defineProperty(document,'readyState',{get(){return hostState},configurable:true});'ok'");
    let _owner = DomScope::enter(context.get_slot::<DomContextId>().unwrap().0);
    let root = with_tree(Tree::root).unwrap();
    let document = wrap(scope, root);
    document_stream::register_readiness(scope, document).unwrap();
    evaluate(scope,"document.open();document.write('<main id=old>old');globalThis.old=document.getElementById('old');if(document.readyState!=='loading')throw Error('stream phase');document.close();if(document.readyState!=='complete')throw Error('closed phase');document.open();'ok'");
    crate_surface::replace_document_content(
        scope,
        document,
        &"<p id=new>new</p>".encode_utf16().collect::<Vec<_>>(),
    )
    .unwrap();
    assert_eq!(evaluate(scope,"document.close();JSON.stringify([old.ownerDocument===document,old.isConnected,document.readyState,document.getElementById('new').textContent])"),r#"[true,false,"loading","new"]"#);
    reset();
}
#[test]
fn paused_parser_pins_detached_native_nodes_across_storage_collection() {
    tests::init_v8();
    let mut isolate = tests::new_isolate();
    let (context, owner, open_node) = {
        v8::scope!(let scope,&mut isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
        evaluate(scope,"globalThis.streamDoc=document.implementation.createHTMLDocument('');streamDoc.open();streamDoc.write('<main id=detached>one');streamDoc.body.firstChild.remove();'ok'");
        let key = v8::String::new(scope, "streamDoc").unwrap();
        let doc = context.global(scope).get(scope, key.into()).unwrap();
        let doc = v8::Local::<v8::Object>::try_from(doc).unwrap();
        let owner = dom_id_of(scope, doc);
        let _owner = DomScope::enter(owner);
        let node = DOM.with(|dom| {
            dom.borrow()
                .as_ref()
                .unwrap()
                .document_stream
                .borrow()
                .roots()
                .into_iter()
                .find(|&node| {
                    with_tree(|tree| tree.get_attribute(node, "id") == Some("detached")).unwrap()
                })
                .unwrap()
        });
        (v8::Global::new(scope, context), owner, node)
    };
    for _ in 0..3 {
        isolate.low_memory_notification();
    }
    {
        v8::scope!(let scope,&mut isolate);
        let context = v8::Local::new(scope, &context);
        let scope = &mut v8::ContextScope::new(scope, context);
        let budget = turbo_dom_parser::rtdom::tree::CollectionBudget {
            max_nodes: 100_000,
            max_edges: 1_000_000,
            max_payload_bytes: 16 * 1024 * 1024,
        };
        storage_ownership::collect_native_storage(scope, budget, 32).unwrap();
        evaluate(
            scope,
            "streamDoc.write('<b>two</b>');streamDoc.close();'ok'",
        );
        let _owner = DomScope::enter(owner);
        assert_eq!(
            with_tree(|tree| tree.text_content_utf16(open_node)).unwrap(),
            "onetwo".encode_utf16().collect::<Vec<_>>()
        );
        assert_eq!(with_tree(|tree| tree.parent(open_node)), Some(None));
    }
    reset();
}
#[test]
#[cfg(feature = "host-internals")]
fn installed_nested_context_uses_the_same_guest_stream() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let template = auxiliary_window_proxy::template(scope);
    let parent = v8::Context::new(
        scope,
        v8::ContextOptions {
            global_template: Some(template),
            ..Default::default()
        },
    );
    let scope = &mut v8::ContextScope::new(scope, parent);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><body>parent</body>",
    );
    assert!(auxiliary_contexts::install(
        scope,
        parent,
        "https://stream.test/",
        None
    ));
    let child = auxiliary_window_proxy::create_context(scope, None);
    child.set_security_token(parent.get_security_token(scope));
    {
        let scope = &mut v8::ContextScope::new(scope, child);
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><body>old</body>",
        );
    }
    assert!(auxiliary_contexts::install_nested(
        scope,
        child,
        parent,
        "https://stream.test/frame",
        &[],
        None
    ));
    let key = v8::String::new(scope, "managedChild").unwrap();
    let global = child.global(scope);
    parent.global(scope).set(scope, key.into(), global.into());
    assert_eq!(
        evaluate(
            scope,
            r#"JSON.stringify((()=>{const d=managedChild.document;const old=d.body;Document.prototype.open.call(d);Document.prototype.write.call(d,'<p id=a>one');const a=d.getElementById('a');d.write('two</p>');d.close();return [d.defaultView===managedChild,old.ownerDocument===d,old.isConnected,a.ownerDocument===d,a.textContent,d.readyState,document.body.textContent];})())"#
        ),
        r#"[true,true,false,true,"onetwo","complete","parent"]"#
    );
    reset();
}

#[test]
fn author_readiness_overrides_remain_authoritative() {
    assert_eq!(
        run(
            r#"JSON.stringify((()=>{Object.defineProperty(document,'readyState',{value:'sentinel',configurable:false});document.open();document.write('<p>new');document.close();return [document.readyState,document.body.textContent];})())"#
        ),
        r#"["sentinel","new"]"#
    );
}

#[test]
fn unsupported_same_write_prefix_is_published() {
    assert_eq!(
        run(
            r#"JSON.stringify((()=>{const f=document.createElement('iframe');document.body.append(f);const d=f.contentDocument;d.open();const observer=new MutationObserver(()=>{});observer.observe(d,{childList:true,subtree:true});let error;try{d.write('<input type=checkbox checked id=a><script>throw 1</script>')}catch(e){error=e.name}return [error,d.getElementById('a').checked,observer.takeRecords().length>0,d.querySelector('script')===null];})())"#
        ),
        r#"["NotSupportedError",true,true,true]"#
    );
}
#[test]
fn parser_owned_cross_document_adoption_fails_before_mutation() {
    assert_eq!(
        run(
            r#"JSON.stringify((()=>{const d=document.implementation.createHTMLDocument(''),other=document.implementation.createHTMLDocument('');d.open();d.write('<main id=a>one');const a=d.getElementById('a');let error;try{other.adoptNode(a)}catch(e){error=e.name}const unchanged=a.ownerDocument===d&&a.parentNode===d.body;d.write('<b>two</b>');d.close();other.adoptNode(a);other.body.append(a);return [error,unchanged,a.textContent,a.ownerDocument===other];})())"#
        ),
        r#"["NotSupportedError",true,"onetwo",true]"#
    );
}
#[test]
fn open_listener_cleanup_does_not_invoke_author_array_iterator() {
    assert_eq!(
        run(
            r#"JSON.stringify((()=>{let calls=0,hits=0;window.addEventListener('click',()=>hits++);const original=Object.getOwnPropertyDescriptor(Array.prototype,Symbol.iterator);Object.defineProperty(Array.prototype,Symbol.iterator,{configurable:true,get(){calls++;throw Error('author iterator')}});try{document.open()}finally{Object.defineProperty(Array.prototype,Symbol.iterator,original)}window.dispatchEvent(new Event('click'));return [calls,hits];})())"#
        ),
        "[0,0]"
    );
}
#[test]
fn standalone_frame_preserves_host_timer_bridge() {
    assert_eq!(
        run(
            r#"JSON.stringify((()=>{const queue=[];globalThis.setTimeout=fn=>queue.push(fn);globalThis.clearTimeout=()=>{};const f=document.createElement('iframe');document.body.append(f);let called=0;f.contentWindow.setTimeout(()=>called++);while(queue.length)queue.shift()();return [typeof f.contentWindow.clearTimeout,called];})())"#
        ),
        r#"["function",1]"#
    );
}

#[test]
fn close_mutation_consumer_cannot_discard_a_reentrant_stream() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    evaluate(
        scope,
        "document.open();document.write('<p>old<!--pending');'ok'",
    );
    let callback=v8::String::new(scope,"(()=>{let once=false;return ()=>{if(!once){once=true;document.open();document.write('<p>new');}}})()").unwrap();
    let callback = v8::Script::compile(scope, callback, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let _owner = DomScope::enter(context.get_slot::<DomContextId>().unwrap().0);
    let root = with_tree(Tree::root).unwrap();
    let doc = wrap(scope, root);
    assert!(mutation_observers::install_mutation_consumer(
        scope,
        doc,
        v8::Local::<v8::Function>::try_from(callback).unwrap()
    ));
    assert_eq!(
        evaluate(
            scope,
            "document.close();JSON.stringify([document.readyState,document.body.textContent])"
        ),
        r#"["loading","new"]"#
    );
    assert_eq!(
        evaluate(
            scope,
            "document.write('tail');document.close();document.body.textContent"
        ),
        "newtail"
    );
    reset();
}
#[test]
fn registered_readiness_checks_descriptors_without_author_accessors() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>keep</body>");
    evaluate(scope,"globalThis.calls=0;Object.defineProperty(document,'readyState',{get(){calls++;return 'host'},configurable:false});'ok'");
    let _owner = DomScope::enter(context.get_slot::<DomContextId>().unwrap().0);
    let root = with_tree(Tree::root).unwrap();
    let doc = wrap(scope, root);
    assert!(document_stream::register_readiness(scope, doc).is_err());
    assert_eq!(
        evaluate(scope, "JSON.stringify([calls,document.body.textContent])"),
        r#"[0,"keep"]"#
    );
    reset();
}
#[test]
fn injected_native_frame_window_keeps_its_genuine_document() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let parent = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, parent);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><body>parent</body>",
    );
    let child = v8::Context::new(scope, Default::default());
    child.set_security_token(parent.get_security_token(scope));
    {
        let scope = &mut v8::ContextScope::new(scope, child);
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><body>original</body>",
        );
    }
    let ns = crate_surface::engine_namespace(scope).unwrap();
    let name = v8::String::new(scope, "testNS").unwrap();
    parent.global(scope).set(scope, name.into(), ns.into());
    let name = v8::String::new(scope, "suppliedWindow").unwrap();
    let value = child.global(scope);
    parent.global(scope).set(scope, name.into(), value.into());
    assert_eq!(
        evaluate(
            scope,
            r#"JSON.stringify((()=>{const frame=document.createElement('iframe'),original=suppliedWindow.document;const style=suppliedWindow.getComputedStyle,media=suppliedWindow.matchMedia,list=suppliedWindow.MediaQueryList;const w=testNS.makeFrameRealm(frame,window,()=>suppliedWindow);w.document.open();w.document.write('<p>new');w.document.close();return [w===suppliedWindow,w.document===original,w.document.defaultView===w,w.document.body.ownerDocument===original,w.document.body.textContent,document.body.textContent,w.getComputedStyle===style,w.matchMedia===media,w.MediaQueryList===list];})())"#
        ),
        r#"[true,true,true,true,"new","parent",true,true,true]"#
    );
    reset();
}

#[test]
fn adoption_checks_parser_references_inside_the_entire_subtree() {
    assert_eq!(
        run(
            r#"JSON.stringify((()=>{const d=document.implementation.createHTMLDocument(''),other=document.implementation.createHTMLDocument('');d.open();d.write('<main><b>one');const body=d.body;let error;try{other.adoptNode(body)}catch(e){error=e.name}d.adoptNode(body);d.write('two');const same=body.ownerDocument===d;d.close();other.adoptNode(body);return [error,same,body.textContent,body.ownerDocument===other];})())"#
        ),
        r#"["NotSupportedError",true,"onetwo",true]"#
    );
}
#[test]
fn conversion_reentry_finishes_before_the_parser_borrows_its_tree() {
    assert_eq!(
        run(
            r#"JSON.stringify((()=>{const d=document.implementation.createHTMLDocument('');d.open();d.write({toString(){d.open();d.write('<p>inner');return 'outer</p>'}});d.close();let message;try{d.write({toString(){throw new Error('sentinel')}})}catch(e){message=e.message}return [d.body.textContent,message];})())"#
        ),
        r#"["innerouter","sentinel"]"#
    );
}

#[test]
fn implicit_adoption_fails_but_clone_and_import_remain_available() {
    assert_eq!(
        run(
            r#"JSON.stringify((()=>{const d=document.implementation.createHTMLDocument(''),other=document.implementation.createHTMLDocument('');d.open();d.write('<main id=a>one');const a=d.getElementById('a');let error;try{other.body.append(a)}catch(e){error=e.name}const copy=other.importNode(a,true),clone=a.cloneNode(true);const owner=a.ownerDocument===d&&a.parentNode===d.body;d.write('two');d.close();return [error,owner,copy.textContent,clone.textContent,a.textContent];})())"#
        ),
        r#"["NotSupportedError",true,"one","one","onetwo"]"#
    );
}
#[test]
fn untouched_ready_state_does_not_read_inherited_descriptor_fields() {
    assert_eq!(
        run(
            r#"JSON.stringify((()=>{let calls=0;Object.defineProperty(Object.prototype,'get',{configurable:true,get(){calls++;throw Error('descriptor get')}});let state;try{state=document.readyState}finally{delete Object.prototype.get}return [state,calls];})())"#
        ),
        r#"["complete",0]"#
    );
}

#[test]
fn standalone_frame_urls_are_seeded_without_navigating_supplied_windows() {
    assert_eq!(
        run(
            r#"JSON.stringify((()=>{const a=document.createElement('iframe'),b=document.createElement('iframe');b.src='https://example.test/';document.body.append(a,b);return [a.contentWindow.location.href,b.contentWindow.location.href,b.contentWindow.location.origin,a.contentDocument.URL,b.contentDocument.URL];})())"#
        ),
        r#"["about:blank","https://example.test/","https://example.test","about:blank","https://example.test/"]"#
    );
}

#[test]
fn stream_receiver_and_xml_failures_preserve_existing_trees() {
    assert_eq!(
        run(r#"JSON.stringify((()=>{
          const errors=[];
          for(const name of ['open','write','writeln','close']){
            try{Document.prototype[name].call(document.body,'changed')}catch(e){errors.push(e.name)}
          }
          const xml=document.implementation.createDocument(null,'root');
          xml.documentElement.textContent='original';
          for(const name of ['open','write','writeln','close']){
            try{Document.prototype[name].call(xml,'changed')}catch(e){errors.push(e.name)}
          }
          return [errors,xml.documentElement.localName,xml.documentElement.textContent];
        })())"#),
        r#"[["TypeError","TypeError","TypeError","TypeError","InvalidStateError","InvalidStateError","InvalidStateError","InvalidStateError"],"root","original"]"#
    );
}

#[test]
fn opening_one_document_preserves_other_document_listeners() {
    assert_eq!(
        run(r#"JSON.stringify((()=>{
          const a=document.implementation.createHTMLDocument(''),b=document.implementation.createHTMLDocument('');
          const old=a.body,other=b.body,detached=a.createElement('aside');let first=0,second=0,third=0;
          old.addEventListener('click',()=>first++);other.addEventListener('click',()=>second++);detached.addEventListener('click',()=>third++);
          a.open();old.dispatchEvent(new Event('click'));other.dispatchEvent(new Event('click'));detached.dispatchEvent(new Event('click'));
          a.write('<p>new');a.close();return [first,second,third,old.ownerDocument===a,other.ownerDocument===b,detached.ownerDocument===a];
        })())"#),
        "[0,1,1,true,true,true]"
    );
}

#[test]
fn host_stream_entrypoints_reject_non_document_nodes() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><body>original</body>",
    );
    let source = v8::String::new(scope, "document.body").unwrap();
    let body = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let body = v8::Local::<v8::Object>::try_from(body).unwrap();
    assert_eq!(
        document_stream::register_readiness(scope, body),
        Err("A native Document is required")
    );
    #[cfg(feature = "host-internals")]
    {
        assert_eq!(
            crate::host_internals::register_document_stream_readiness(scope, body),
            Err("A native Document is required")
        );
        let _owner = DomScope::enter(context.get_slot::<DomContextId>().unwrap().0);
        let root = with_tree(Tree::root).unwrap();
        let document = wrap(scope, root);
        crate::host_internals::register_document_stream_readiness(scope, document).unwrap();
    }
    let ns = crate_surface::engine_namespace(scope).unwrap();
    let name = v8::String::new(scope, "testNS").unwrap();
    context.global(scope).set(scope, name.into(), ns.into());
    assert_eq!(
        evaluate(
            scope,
            r#"JSON.stringify((()=>{const errors=[];for(const node of [document.createElement('div'),document.createElementNS('http://www.w3.org/2000/svg','iframe')]){try{testNS.createNativeFrame(node)}catch(e){errors.push(e.name)}}return [errors,document.body.textContent]})())"#
        ),
        r#"[["TypeError","TypeError"],"original"]"#
    );
    reset();
}

#[test]
fn open_rejects_reentrant_host_insertion_without_losing_new_content() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><body>original</body>",
    );
    let callback=v8::String::new(scope,"(()=>{let once=false;return ()=>{if(!once&&!document.documentElement){once=true;document.appendChild(document.createElement('replacement'));}}})()").unwrap();
    let callback = v8::Script::compile(scope, callback, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let _owner = DomScope::enter(context.get_slot::<DomContextId>().unwrap().0);
    let root = with_tree(Tree::root).unwrap();
    let doc = wrap(scope, root);
    assert!(mutation_observers::install_mutation_consumer(
        scope,
        doc,
        v8::Local::<v8::Function>::try_from(callback).unwrap()
    ));
    assert_eq!(evaluate(scope,"JSON.stringify((()=>{let error;try{document.open()}catch(e){error=e.name}const tag=document.documentElement.localName;document.write('<p>recovered');document.close();return [error,tag,document.body.textContent]})())"),r#"["InvalidStateError","replacement","recovered"]"#);
    reset();
}

#[test]
fn implicit_adoption_rechecks_parser_roots_after_fragment_notifications() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    evaluate(scope,"globalThis.donor=document;globalThis.destination=document.implementation.createHTMLDocument('');donor.open();donor.write('<main id=active>one');globalThis.active=donor.getElementById('active');globalThis.fragment=donor.createDocumentFragment();globalThis.box=donor.createElement('section');fragment.appendChild(box);'ok'");
    let source = v8::String::new(scope, "donor").unwrap();
    let doc = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let doc = v8::Local::<v8::Object>::try_from(doc).unwrap();
    let callback=v8::String::new(scope,"(()=>{let once=false;return record=>{if(!once&&record.target===fragment){once=true;box.appendChild(active);}}})()").unwrap();
    let callback = v8::Script::compile(scope, callback, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert!(mutation_observers::install_mutation_consumer(
        scope,
        doc,
        v8::Local::<v8::Function>::try_from(callback).unwrap()
    ));
    assert_eq!(evaluate(scope,"JSON.stringify((()=>{let error;try{destination.body.appendChild(fragment)}catch(e){error=e.name}donor.write('two');donor.close();return [error,destination.body.childNodes.length,active.ownerDocument===donor,active.parentNode===box,active.textContent]})())"),r#"["NotSupportedError",0,true,true,"onetwo"]"#);
    reset();
}

#[test]
fn parser_ranges_survive_native_registry_persistence_and_rehydration() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    assert_eq!(
        evaluate(
            scope,
            r#"JSON.stringify((()=>{
      globalThis.stream=document.implementation.createHTMLDocument('');stream.open();
      stream.write('<body><b id=format><p id=moved>one');
      globalThis.moved=stream.getElementById('moved');globalThis.originalText=moved.firstChild;
      globalThis.oldContainer=stream.getElementById('format');
      globalThis.parentRange=stream.createRange();parentRange.setStart(oldContainer,1);parentRange.collapse(true);
      globalThis.textRange=stream.createRange();textRange.setStart(originalText,1);textRange.setEnd(originalText,2);
      stream.write('</b>two');stream.close();
      return [parentRange.startOffset,textRange.toString(),textRange.startContainer===originalText,moved===stream.getElementById('moved')];
    })())"#
        ),
        r#"[2,"n",true,true]"#
    );
    // Exercise the native registry lifecycle with genuine public Range records.
    // This is not a snapshot of a live document; active-document serialization
    // remains outside the startup-snapshot contract.
    range_live::persist(scope);
    range_live::clear(scope);
    range_live::rehydrate(scope);
    assert_eq!(
        evaluate(
            scope,
            r#"JSON.stringify((()=>{
      const hr=stream.createElement('hr');stream.body.insertBefore(hr,moved);
      const inserted=[parentRange.startContainer===oldContainer,parentRange.startOffset,parentRange.endOffset,textRange.startContainer===originalText,textRange.toString()];
      moved.remove();
      return [inserted,parentRange.startContainer===oldContainer,parentRange.startOffset,parentRange.endOffset,textRange.startContainer===stream.body,textRange.endContainer===stream.body,textRange.startOffset,textRange.endOffset,textRange.collapsed,moved.ownerDocument===stream];
    })())"#
        ),
        r#"[[true,3,3,true,"n"],true,2,2,true,true,2,2,true,true]"#
    );
    reset();
}

#[test]
fn stream_close_events_do_not_read_inherited_event_options() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    let probe = include_str!("../tests/oracles/stream-event-init-round1/probe.js");
    let expected: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/oracles/stream-event-init-round1/chrome158.json"
    ))
    .unwrap();
    use sha2::Digest;
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes())),
        expected["probeSha256"]
    );
    let code = v8::String::new(scope, probe).unwrap();
    let actual = v8::Script::compile(scope, code, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let actual = v8::json::stringify(scope, actual)
        .unwrap()
        .to_rust_string_lossy(scope);
    let actual: serde_json::Value = serde_json::from_str(&actual).unwrap();
    assert_eq!(actual, expected["rows"]);
    reset();
}

#[test]
fn adversarial_lifecycle_captured_intrinsics_preserve_focus_and_range() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><body><input id=a><input id=b><p id=p>one</p></body>",
    );
    let source = v8::String::new(scope, r#"(() => {
      const a=document.getElementById('a'),b=document.getElementById('b'),p=document.getElementById('p');
      const r=document.createRange();r.selectNodeContents(p);
      let focus=0,blur=0; a.addEventListener('focus',()=>focus++);a.addEventListener('blur',()=>blur++);
      const define=Object.defineProperty, apply=Reflect.apply, weak=WeakMap.prototype.get, originalFocus=FocusEvent;
      let calls=0; const poison=()=>{calls++;throw Error('uncaptured intrinsic');};
      try {
        Object.defineProperty=poison;Reflect.apply=poison;WeakMap.prototype.get=poison;globalThis.FocusEvent=poison;
        a.focus();b.focus();p.appendChild(document.createTextNode('two'));
        if(document.activeElement!==b||r.endOffset!==1||focus!==1||blur!==1||calls!==0)throw Error('native lifecycle changed');
      } finally {Object.defineProperty=define;Reflect.apply=apply;WeakMap.prototype.get=weak;globalThis.FocusEvent=originalFocus;}
      // Explicit authored invocation continues to observe authored constructor replacement.
      let inverse=false;globalThis.FocusEvent=poison;
      try{FocusEvent('focus');}catch{inverse=true;}finally{globalThis.FocusEvent=originalFocus;}
      return JSON.stringify([focus,blur,r.endOffset,calls,inverse]);
    })()"#).unwrap();
    v8::tc_scope!(let scope, scope);
    let result = v8::Script::compile(scope, source, None).unwrap().run(scope);
    assert!(
        result.is_some(),
        "{}",
        crate::browser_env::crate_surface::harness_tests::thrown(scope.exception(), scope)
    );
    assert_eq!(
        result.unwrap().to_rust_string_lossy(scope),
        "[1,1,1,1,true]"
    );
    reset();
}

#[test]
fn document_open_erases_document_handler_slots_and_rearms_new_handler() {
    let probe = include_str!("../tests/oracles/stream-document-handlers-round2/probe.js");
    let expected: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/oracles/stream-document-handlers-round2/chrome158.json"
    ))
    .unwrap();
    use sha2::Digest;
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes())),
        expected["probeSha256"]
    );
    let source = format!("JSON.stringify({})", probe.trim().trim_end_matches(';'));
    let actual: serde_json::Value = serde_json::from_str(&run(&source)).unwrap();
    assert_eq!(actual, expected["rows"]);
}

#[test]
fn document_open_keeps_foreign_handlers_and_rearms_current_document() {
    assert_eq!(
        run(r#"JSON.stringify((()=>{
            const other=document.implementation.createHTMLDocument('');
            let calls=0;
            const foreign=()=>{calls+=100;};
            other.onclick=foreign;
            document.onclick=()=>{calls+=1000;};
            document.open();
            const cleared=document.onclick===null;
            document.dispatchEvent(new Event('click'));
            document.onclick=()=>{calls++;};
            document.dispatchEvent(new Event('click'));
            other.dispatchEvent(new Event('click'));
            return [cleared,calls,other.onclick===foreign,typeof document.onclick];
        })())"#),
        r#"[true,101,true,"function"]"#
    );
}

#[test]
fn document_open_handler_cleanup_does_not_expose_inherited_handlers() {
    let probe = include_str!("../tests/oracles/stream-document-handlers-round2/probe-extra.js");
    let expected: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/oracles/stream-document-handlers-round2/chrome158-hostile.json"
    ))
    .unwrap();
    use sha2::Digest;
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes())),
        expected["probeSha256"]
    );
    let source = format!("JSON.stringify({})", probe.trim().trim_end_matches(';'));
    let actual: serde_json::Value = serde_json::from_str(&run(&source)).unwrap();
    assert_eq!(actual, expected["rows"]);
}

#[test]
fn document_open_handler_cleanup_uses_captured_null_descriptor() {
    assert_eq!(
        run(r#"JSON.stringify((()=>{
            const d=document.implementation.createHTMLDocument('');
            const event=new Event('readystatechange');
            let calls=0,descriptorCalls=0,defineCalls=0;
            d.onreadystatechange=()=>{calls+=100;};
            const define=Object.defineProperty;
            define(Object.prototype,'get',{__proto__:null,configurable:true,get(){descriptorCalls++;throw Error('inherited get');}});
            define(Object.prototype,'set',{__proto__:null,configurable:true,get(){descriptorCalls++;throw Error('inherited set');}});
            Object.defineProperty=()=>{defineCalls++;throw Error('authored defineProperty');};
            let cleared=false,rearmed=false,error=null;
            try {
                d.open();cleared=d.onreadystatechange===null;
                d.onreadystatechange=()=>{calls++;};
                rearmed=typeof d.onreadystatechange==='function';
                d.dispatchEvent(event);
            } catch(e) {error=e.message;}
            finally {Object.defineProperty=define;delete Object.prototype.get;delete Object.prototype.set;}
            // Explicit authored operations keep observing page replacements.
            Object.defineProperty=()=>{defineCalls++;throw Error('authored defineProperty');};
            let inverse=false;try{Object.defineProperty({},'x',{});}catch{inverse=true;}
            finally{Object.defineProperty=define;}
            return [cleared,rearmed,calls,descriptorCalls,defineCalls,error,inverse];
        })())"#),
        r#"[true,true,1,0,1,null,true]"#
    );
}

#[test]
fn host_parser_lifecycle_is_guarded_and_retired_by_document_open() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let document_key = v8::String::new(scope, "document").unwrap();
    let document = context
        .global(scope)
        .get(scope, document_key.into())
        .unwrap();
    let document = v8::Local::<v8::Object>::try_from(document).unwrap();
    assert_eq!(evaluate(scope, "document.readyState"), "complete");
    let token = begin_host_parser(scope, document).expect("live parser document");
    assert_eq!(evaluate(scope, "document.readyState"), "loading");
    assert!(begin_host_parser(scope, document).is_none());
    assert!(!advance_host_parser(scope, document, token, true));
    assert!(advance_host_parser(scope, document, token, false));
    assert_eq!(evaluate(scope, "document.readyState"), "interactive");
    assert!(!advance_host_parser(scope, document, token, false));
    assert!(advance_host_parser(scope, document, token, true));
    assert_eq!(evaluate(scope, "document.readyState"), "complete");
    assert!(!advance_host_parser(scope, document, token, true));
    assert!(host_parser_is_current(scope, document, token));
    evaluate(scope, "document.open(); 'ok'");
    assert!(!host_parser_is_current(scope, document, token));
    assert!(!advance_host_parser(scope, document, token, false));
    reset();
}

#[test]
fn host_parser_token_rejects_inert_and_reinstalled_documents() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let key = v8::String::new(scope, "document").unwrap();
    let doc = context.global(scope).get(scope, key.into()).unwrap();
    let doc = v8::Local::<v8::Object>::try_from(doc).unwrap();
    let token = begin_host_parser(scope, doc).unwrap();
    let inert_key = v8::String::new(
        scope,
        "globalThis.inert=document.implementation.createHTMLDocument(''); inert",
    )
    .unwrap();
    let inert = v8::Script::compile(scope, inert_key, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let inert = v8::Local::<v8::Object>::try_from(inert).unwrap();
    assert!(begin_host_parser(scope, inert).is_none());
    assert!(!host_parser_is_current(scope, inert, token));
    install_independent_html_checked(scope, "<!doctype html><body>replacement</body>");
    let replacement = context.global(scope).get(scope, key.into()).unwrap();
    let replacement = v8::Local::<v8::Object>::try_from(replacement).unwrap();
    assert!(!host_parser_is_current(scope, doc, token));
    assert!(!host_parser_is_current(scope, replacement, token));
    assert!(!advance_host_parser(scope, replacement, token, false));
    reset();
}

#[test]
fn host_parser_token_does_not_cross_snapshot_restore() {
    tests::init_v8();
    let old = {
        let isolate = &mut tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html_checked(scope, "<!doctype html><body></body>");
        let key = v8::String::new(scope, "document").unwrap();
        let doc = context.global(scope).get(scope, key.into()).unwrap();
        let doc = v8::Local::<v8::Object>::try_from(doc).unwrap();
        let token = begin_host_parser(scope, doc).unwrap();
        reset();
        token
    };
    let blob = startup_snapshot::build().expect("every callback is registered");
    let params = v8::CreateParams::default()
        .snapshot_blob(blob.data)
        .external_references(std::borrow::Cow::Borrowed(blob.references));
    let isolate = &mut v8::Isolate::new(params);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    assert!(startup_snapshot::rehydrate(scope));
    attach_document(
        scope,
        Tree::parse_with_processing_instructions("<!doctype html><body></body>"),
    );
    let key = v8::String::new(scope, "document").unwrap();
    let doc = context.global(scope).get(scope, key.into()).unwrap();
    let doc = v8::Local::<v8::Object>::try_from(doc).unwrap();
    assert!(!host_parser_is_current(scope, doc, old));
    let token = begin_host_parser(scope, doc).unwrap();
    assert_eq!(evaluate(scope, "document.readyState"), "loading");
    assert!(advance_host_parser(scope, doc, token, false));
    assert!(advance_host_parser(scope, doc, token, true));
    reset();
}

#[test]
fn checked_host_dispatch_rejects_missing_record_and_failed_window_dispatch() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let global = context.global(scope);
    let make = v8::String::new(scope, "new Event('x')").unwrap();
    let event = v8::Script::compile(scope, make, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let event = v8::Local::<v8::Object>::try_from(event).unwrap();
    let record = context.remove_slot::<EventRecordAccessor>().unwrap();
    assert!(dispatch_host_event_checked(scope, event, global).is_none());
    context.set_slot(record);
    let dispatcher = context.remove_slot::<HostEventDispatcher>().unwrap();
    assert!(dispatch_host_event_checked(scope, event, global).is_none());
    let text = v8::String::new(scope, "(()=>{})").unwrap();
    let noop = v8::Script::compile(scope, text, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let noop = v8::Local::<v8::Function>::try_from(noop).unwrap();
    context.set_slot(std::rc::Rc::new(HostEventDispatcher(v8::Weak::new(
        scope, noop,
    ))));
    assert!(dispatch_host_event_checked(scope, event, global).is_none());
    let text = v8::String::new(scope, "(()=>{throw Error('dispatcher')})").unwrap();
    let throwing = v8::Script::compile(scope, text, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let throwing = v8::Local::<v8::Function>::try_from(throwing).unwrap();
    context.set_slot(std::rc::Rc::new(HostEventDispatcher(v8::Weak::new(
        scope, throwing,
    ))));
    {
        v8::tc_scope!(let scope, scope);
        assert!(dispatch_host_event_checked(scope, event, global).is_none());
        assert!(scope.has_caught());
        scope.reset();
    }
    context.set_slot(dispatcher);
    assert_eq!(
        dispatch_host_event_checked(scope, event, global),
        Some(false)
    );
    reset();
}

#[cfg(feature = "host-internals")]
#[test]
fn host_seeded_location_tracks_document_history_base_and_opener() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let template = crate::host_internals::auxiliary_window_template(scope);
    let context = v8::Context::new(
        scope,
        v8::ContextOptions {
            global_template: Some(template),
            ..Default::default()
        },
    );
    let origin = v8::String::new(scope, "http://wpt.test").unwrap();
    context.set_security_token(origin.into());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let key = v8::String::new(scope, "document").unwrap();
    let doc = context.global(scope).get(scope, key.into()).unwrap();
    let doc = v8::Local::<v8::Object>::try_from(doc).unwrap();
    let url = "http://wpt.test/dom/ranges/Range-set.html";
    assert!(crate::host_internals::seed_primary_document_location(
        scope, doc, url
    ));
    assert!(!crate::host_internals::seed_primary_document_location(
        scope, doc, url
    ));
    assert!(crate::host_internals::install_auxiliary_context(
        scope, context, url, None
    ));
    evaluate(
        scope,
        "history.replaceState(null,'','?intermediate=1'); 'ok'",
    );
    assert_eq!(
        crate::host_internals::auxiliary_document_url(context).as_deref(),
        Some("http://wpt.test/dom/ranges/Range-set.html?intermediate=1")
    );
    evaluate(
        scope,
        "history.replaceState(null,'','Range-set.html'); 'ok'",
    );
    let result = evaluate(
        scope,
        r#"JSON.stringify((()=>{const a=document.createElement('a');a.href='asset?q=1#x';const before=[document.URL,document.documentURI,document.baseURI,location.href,location.origin,a.href,document.cloneNode(false).URL,document.implementation.createHTMLDocument('').URL,window.opener===null];history.replaceState(null,'','?changed=1#h');const changed=[document.URL,document.documentURI,document.baseURI,location.href,location.origin,a.href];history.replaceState(null,'','Range-set.html');const base=document.createElement('base');base.href='../base/';document.head.append(base);const withBase=[document.URL,document.baseURI,a.href];base.remove();return [before,changed,withBase,[document.URL,document.baseURI,a.href]]})())"#,
    );
    assert_eq!(
        result,
        r#"[["http://wpt.test/dom/ranges/Range-set.html","http://wpt.test/dom/ranges/Range-set.html","http://wpt.test/dom/ranges/Range-set.html","http://wpt.test/dom/ranges/Range-set.html","http://wpt.test","http://wpt.test/dom/ranges/asset?q=1#x","http://wpt.test/dom/ranges/Range-set.html","about:blank",true],["http://wpt.test/dom/ranges/Range-set.html?changed=1#h","http://wpt.test/dom/ranges/Range-set.html?changed=1#h","http://wpt.test/dom/ranges/Range-set.html?changed=1#h","http://wpt.test/dom/ranges/Range-set.html?changed=1#h","http://wpt.test","http://wpt.test/dom/ranges/asset?q=1#x"],["http://wpt.test/dom/ranges/Range-set.html","http://wpt.test/dom/base/","http://wpt.test/dom/base/asset?q=1#x"],["http://wpt.test/dom/ranges/Range-set.html","http://wpt.test/dom/ranges/Range-set.html","http://wpt.test/dom/ranges/asset?q=1#x"]]"#
    );
    assert_eq!(
        evaluate(
            scope,
            r#"JSON.stringify((()=>{const d=Object.getOwnPropertyDescriptor(window,'opener');let fake;try{d.get.call({});fake='ok'}catch(e){fake=e.name}const a=[d.get.name,d.set.name,d.enumerable,d.configurable,fake];window.opener=window;const d1=Object.getOwnPropertyDescriptor(window,'opener'),b=[window.opener===window,!!d1.get,!!d1.set,Object.hasOwn(d1,'value'),d1.enumerable,d1.configurable];window.opener=null;const d2=Object.getOwnPropertyDescriptor(window,'opener');return [a,b,[window.opener===null,!!d2.get,!!d2.set,Object.hasOwn(d2,'value'),d2.enumerable,d2.configurable]]})())"#
        ),
        r#"[["get opener","set opener",true,true,"TypeError"],[true,false,false,true,true,true],[true,false,false,true,true,true]]"#
    );
    reset();
}

#[cfg(feature = "host-internals")]
#[test]
fn host_location_seed_rejects_bad_inputs_and_poisoned_accessors() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let key = v8::String::new(scope, "document").unwrap();
    let doc = context.global(scope).get(scope, key.into()).unwrap();
    let doc = v8::Local::<v8::Object>::try_from(doc).unwrap();
    let url = "http://wpt.test/dom/ranges/Range-set.html";
    assert!(!crate::host_internals::seed_primary_document_location(
        scope,
        doc,
        "not a URL"
    ));
    assert!(!crate::host_internals::seed_primary_document_location(
        scope,
        doc,
        "file:///tmp/x"
    ));
    let fake = v8::Object::new(scope);
    assert!(!crate::host_internals::seed_primary_document_location(
        scope, fake, url
    ));
    evaluate(scope, "globalThis.calls=0;globalThis.saved=Object.getOwnPropertyDescriptor(location,'href');Object.defineProperty(location,'href',{configurable:true,get(){calls++;throw Error('getter')},set(){calls++;throw Error('setter')}});'ok'");
    assert!(!crate::host_internals::seed_primary_document_location(
        scope, doc, url
    ));
    assert_eq!(evaluate(scope, "String(calls)"), "0");
    evaluate(scope, "Object.defineProperty(location,'href',saved);globalThis.globalLocation=Object.getOwnPropertyDescriptor(window,'location');Object.defineProperty(window,'location',{configurable:true,get(){calls++;throw Error('global getter')}});'ok'");
    assert!(!crate::host_internals::seed_primary_document_location(
        scope, doc, url
    ));
    assert_eq!(evaluate(scope, "String(calls)"), "0");
    evaluate(
        scope,
        "Object.defineProperty(window,'location',globalLocation);'ok'",
    );
    assert!(crate::host_internals::seed_primary_document_location(
        scope, doc, url
    ));
    assert!(!crate::host_internals::seed_primary_document_location(
        scope, doc, url
    ));
    assert_eq!(
        evaluate(scope, "document.URL+'|'+location.href"),
        format!("{url}|{url}")
    );
    reset();
}

#[cfg(feature = "host-internals")]
#[test]
fn host_location_seed_survives_document_open() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let key = v8::String::new(scope, "document").unwrap();
    let doc = context.global(scope).get(scope, key.into()).unwrap();
    let doc = v8::Local::<v8::Object>::try_from(doc).unwrap();
    let url = "http://wpt.test/dom/ranges/Range-set.html";
    assert!(crate::host_internals::seed_primary_document_location(
        scope, doc, url
    ));
    assert_eq!(evaluate(scope, "document.open();document.write('<p>new</p>');document.close();document.URL+'|'+document.baseURI+'|'+location.href"), format!("{url}|{url}|{url}"));
    reset();
}

#[cfg(feature = "host-internals")]
#[test]
fn host_location_seed_works_after_snapshot_restore_and_rejects_reinstall() {
    tests::init_v8();
    let blob = startup_snapshot::build().expect("every callback is registered");
    let params = v8::CreateParams::default()
        .snapshot_blob(blob.data)
        .external_references(std::borrow::Cow::Borrowed(blob.references));
    let isolate = &mut v8::Isolate::new(params);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    assert!(startup_snapshot::rehydrate(scope));
    attach_document(
        scope,
        Tree::parse_with_processing_instructions("<!doctype html><body></body>"),
    );
    let key = v8::String::new(scope, "document").unwrap();
    let doc = context.global(scope).get(scope, key.into()).unwrap();
    let doc = v8::Local::<v8::Object>::try_from(doc).unwrap();
    let url = "http://wpt.test/dom/ranges/Range-set.html";
    assert!(crate::host_internals::seed_primary_document_location(
        scope, doc, url
    ));
    assert_eq!(
        evaluate(scope, "document.URL+'|'+location.href"),
        format!("{url}|{url}")
    );
    install_independent_html_checked(scope, "<!doctype html><body>replacement</body>");
    let replacement = context.global(scope).get(scope, key.into()).unwrap();
    let replacement = v8::Local::<v8::Object>::try_from(replacement).unwrap();
    assert!(!crate::host_internals::seed_primary_document_location(
        scope, doc, url
    ));
    assert!(!crate::host_internals::seed_primary_document_location(
        scope,
        replacement,
        url
    ));
    reset();
}

#[cfg(feature = "host-internals")]
fn coverage_frame_response(url: &str) -> Option<crate::host_internals::FrameDocument> {
    let (source, mime_type) = match url {
        "https://streams.example/child.html" => (
            "<!doctype html><p id=loaded>html</p><iframe id=nested src='/child.xml'></iframe>",
            "text/html",
        ),
        "https://streams.example/child.xml" => ("<root><item>xml</item></root>", "application/xml"),
        "https://streams.example/denied" => ("private response", "text/plain"),
        _ => return None,
    };
    Some(crate::host_internals::FrameDocument {
        source: source.into(),
        mime_type: mime_type.into(),
        encoding: "UTF-8".into(),
    })
}

#[cfg(feature = "host-internals")]
#[test]
fn host_frame_loader_preserves_html_xml_urls_and_nested_loader_inheritance() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>parent</body>");
    let key = v8::String::new(scope, "document").unwrap();
    let doc = context.global(scope).get(scope, key.into()).unwrap();
    let doc = v8::Local::<v8::Object>::try_from(doc).unwrap();
    assert!(crate::host_internals::seed_primary_document_location(
        scope,
        doc,
        "https://streams.example/base/index.html"
    ));
    crate::host_internals::set_frame_document_loader(context, Some(coverage_frame_response));
    assert_eq!(
        evaluate(
            scope,
            r#"JSON.stringify((()=>{
      const frame=document.createElement('iframe');frame.src='/child.html';document.body.append(frame);
      const html=frame.contentDocument,nested=html.getElementById('nested'),xml=nested.contentDocument;
      const blank=document.createElement('iframe');blank.src='about:blank';document.body.append(blank);
      return [html.contentType,html.getElementById('loaded').textContent,html.URL,xml.contentType,xml.documentElement.localName,xml.querySelector('item').textContent,xml.URL,blank.contentDocument.URL,document.URL];
    })())"#
        ),
        r#"["text/html","html","https://streams.example/child.html","application/xml","root","xml","https://streams.example/child.xml","about:blank","https://streams.example/base/index.html"]"#
    );
    reset();
}

#[cfg(feature = "host-internals")]
#[test]
fn unsupported_host_frame_response_fails_closed_without_a_child_document() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>parent</body>");
    let key = v8::String::new(scope, "document").unwrap();
    let doc = context.global(scope).get(scope, key.into()).unwrap();
    let doc = v8::Local::<v8::Object>::try_from(doc).unwrap();
    assert!(crate::host_internals::seed_primary_document_location(
        scope,
        doc,
        "https://streams.example/base/index.html"
    ));
    crate::host_internals::set_frame_document_loader(context, Some(coverage_frame_response));
    assert_eq!(
        evaluate(
            scope,
            r#"String((()=>{
      const frame=document.createElement('iframe');frame.src='/denied';document.body.append(frame);
      let denied=false;try{denied=frame.contentDocument===null}catch(_){denied=true}
      return denied&&document.body.textContent==='parent'&&document.URL==='https://streams.example/base/index.html';
    })())"#
        ),
        "true"
    );
    reset();
}

#[cfg(feature = "host-internals")]
#[test]
fn host_location_admission_rejects_foreign_context_and_retired_frame_documents() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>parent</body>");
    let source = v8::String::new(scope, "globalThis.frame=document.createElement('iframe');document.body.append(frame);frame.contentDocument").unwrap();
    let child = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let child = v8::Local::<v8::Object>::try_from(child).unwrap();
    assert!(!crate::host_internals::seed_primary_document_location(
        scope,
        child,
        "https://streams.example/child.html"
    ));
    let child_context = child.get_creation_context(scope).unwrap();
    assert_eq!(
        evaluate(scope, "frame.remove();document.body.textContent"),
        "parent"
    );
    {
        let scope = &mut v8::ContextScope::new(scope, child_context);
        assert!(!crate::host_internals::seed_primary_document_location(
            scope,
            child,
            "https://streams.example/child.html"
        ));
    }
    let source = v8::String::new(scope, "document.body").unwrap();
    let body = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let body = v8::Local::<v8::Object>::try_from(body).unwrap();
    assert!(begin_host_parser(scope, body).is_none());
    assert_eq!(evaluate(scope, "document.readyState"), "complete");
    reset();
}

#[cfg(feature = "host-internals")]
#[test]
fn standalone_file_host_accepts_blank_frames_and_rejects_loaded_frame_composition() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>parent</body>");
    assert!(install_blob_file_form_data_host(scope));
    let key = v8::String::new(scope, "document").unwrap();
    let doc = context.global(scope).get(scope, key.into()).unwrap();
    let doc = v8::Local::<v8::Object>::try_from(doc).unwrap();
    assert!(crate::host_internals::seed_primary_document_location(
        scope,
        doc,
        "https://streams.example/base/index.html"
    ));
    crate::host_internals::set_frame_document_loader(context, Some(coverage_frame_response));
    assert_eq!(
        evaluate(
            scope,
            r#"String((()=>{
      const blank=document.createElement('iframe');document.body.append(blank);
      const child=blank.contentWindow;
      if(new child.File(['abc'],'child.txt').size!==3||blank.contentDocument.URL!=='about:blank')return false;
      const loaded=document.createElement('iframe');loaded.src='/child.html';document.body.append(loaded);
      let denied=false;try{denied=loaded.contentDocument===null}catch(_){denied=true}
      return denied&&new File(['parent'],'parent.txt').size===6&&document.body.textContent==='parent';
    })())"#
        ),
        "true"
    );
    reset();
}
