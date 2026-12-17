use super::*;

#[test]
fn draining_observer_events_does_not_dirty_native_ownership_graphs() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body>sentinel");
        let source = v8::String::new(
            scope,
            "new MutationObserver(()=>{}).observe(document.body,{childList:true});",
        )
        .unwrap();
        v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        DOM.with(|dom| dom.borrow_mut().as_mut().unwrap().ownership_dirty = false);
        mutation_observers::flush(scope);
        assert!(!DOM.with(|dom| dom.borrow().as_ref().unwrap().ownership_dirty));
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn trusted_document_consumer_runs_after_observer_fanout_and_supports_nested_mutations() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><html><body><div id=resources></div></body></html>",
        );
        v8::tc_scope!(let scope, scope);
        let source = v8::String::new(scope, r#"(()=>{
          const root=document.getElementById('resources'),observer=new MutationObserver(()=>{});
          observer.observe(root,{childList:true,attributes:true,subtree:true});
          const rows=[];globalThis.resourceRows=rows;globalThis.resourceRoot=root;globalThis.resourceObserver=observer;
          return function(event){
            const pending=observer.takeRecords();rows.push([event.type,event.target===root,pending.length,event.addedNodes.length]);
            if(event.type==='childList'&&event.addedNodes.length)event.addedNodes[0].setAttribute('data-prepared','true');
          };
        })()"#).unwrap();
        let callback = v8::Script::compile(scope, source, None)
            .and_then(|script| script.run(scope))
            .unwrap();
        let callback = v8::Local::<v8::Function>::try_from(callback).unwrap();
        let id = context.get_slot::<DomContextId>().unwrap().0;
        let _owner = DomScope::enter(id);
        let document = wrap(scope, with_tree(Tree::root).unwrap());
        assert!(install_mutation_consumer(scope, document, callback));
        let source = v8::String::new(scope, "resourceRoot.appendChild(document.createElement('script'));JSON.stringify(resourceRows)").unwrap();
        let result = v8::Script::compile(scope, source, None)
            .and_then(|script| script.run(scope))
            .unwrap();
        assert_eq!(
            result.to_rust_string_lossy(scope),
            "[[\"childList\",true,1,1],[\"attributes\",false,1,0]]"
        );
        remove_mutation_consumer(scope, document);
        let source = v8::String::new(scope, "resourceRoot.setAttribute('data-after','true');resourceObserver.disconnect();resourceRows.length").unwrap();
        let result = v8::Script::compile(scope, source, None)
            .and_then(|script| script.run(scope))
            .unwrap();
        assert_eq!(result.int32_value(scope), Some(2));
        let inert = parse_html_document(scope, "<body></body>", false);
        assert!(!install_mutation_consumer(scope, inert, callback));
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn observer_records_and_static_lists_bypass_page_intrinsic_hooks() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><html><body><div id='watched'></div></body></html>",
        );
        v8::tc_scope!(let scope, scope);
        let source = v8::String::new(scope, r#"(()=>{
          const root=document.getElementById('watched'),observer=new MutationObserver(()=>{});
          observer.observe(root,{childList:true,attributes:true,subtree:true});
          const define=Object.defineProperty,apply=Reflect.apply;
          const originals=[WeakMap.prototype.get,WeakMap.prototype.set,WeakRef.prototype.deref,
            Object.defineProperty,Reflect.apply,Array.prototype.push,Array.prototype[Symbol.iterator]];
          let hooks=0,records;const poison=()=>{hooks++;throw Error('page observer intrinsic');};
          try{
            WeakMap.prototype.get=WeakMap.prototype.set=WeakRef.prototype.deref=poison;
            Object.defineProperty=Reflect.apply=Array.prototype.push=Array.prototype[Symbol.iterator]=poison;
            define(Array.prototype,'0',{configurable:true,set:poison});
            root.innerHTML='<b>native</b>';
            root.setAttribute('data-observer','yes');
            records=observer.takeRecords();
          } finally {
            WeakMap.prototype.get=originals[0];WeakMap.prototype.set=originals[1];WeakRef.prototype.deref=originals[2];
            Object.defineProperty=originals[3];Reflect.apply=originals[4];Array.prototype.push=originals[5];Array.prototype[Symbol.iterator]=originals[6];delete Array.prototype['0'];
          }
          observer.disconnect();
          if(hooks!==0||records.length!==2||records[0].type!=='childList'||records[1].type!=='attributes')throw Error('observer interception '+hooks);
          const list=records[0].addedNodes;
          if(list.length!==1||list.item(0)!==root.firstChild||list[0]!==root.firstChild||Object.keys(list).join()!=='0')throw Error('static node list');
          const item=NodeList.prototype.item;
          let forged=false;try{apply(item,Object.create(NodeList.prototype),[0]);}catch(error){forged=error.name==='TypeError';}
          if(!forged||Reflect.ownKeys(observer).length||Reflect.ownKeys(records[0]).length)throw Error('private brands');
          return true;
        })()"#).unwrap();
        let value = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
        assert!(
            value.is_some_and(|value| value.is_true()),
            "{:?}",
            scope
                .exception()
                .map(|value| value.to_rust_string_lossy(scope))
        );
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn native_mutation_observers_match_authored_chrome_control() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><html><head></head><body></body></html>",
        );
        v8::tc_scope!(let scope, scope);
        let probe = include_str!("mutation_observers_probe.js");
        let source = v8::String::new(scope, probe).unwrap();
        let result = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
        let result = result.unwrap_or_else(|| {
            panic!(
                "{:?}",
                scope
                    .exception()
                    .map(|value| value.to_rust_string_lossy(scope))
            )
        });
        let promise = v8::Local::<v8::Promise>::try_from(result).unwrap();
        for _ in 0..12 {
            mutation_observers::flush(scope);
            scope.perform_microtask_checkpoint();
            if promise.state() != v8::PromiseState::Pending {
                break;
            }
        }
        assert_eq!(
            promise.state(),
            v8::PromiseState::Fulfilled,
            "{}",
            promise.result(scope).to_rust_string_lossy(scope)
        );
        let value = promise.result(scope);
        let value = v8::json::stringify(scope, value)
            .unwrap()
            .to_rust_string_lossy(scope);
        let actual: serde_json::Value = serde_json::from_str(&value).unwrap();
        let expected: serde_json::Value =
            serde_json::from_str(include_str!("mutation_observers_chrome155.json")).unwrap();
        let differences = expected["result"]
            .as_object()
            .unwrap()
            .iter()
            .filter_map(|(name, value)| (actual[name] != *value).then_some(name.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(differences, Vec::<&str>::new(), "Native result: {actual}");
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn private_smil_fast_path_keeps_guest_observers_and_brands() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body></body>");
    let before = mutation_observers::payloads_built();
    run_js_checked(
        scope,
        r#"(() => {
      if('__mutationObserverNative' in globalThis || '__tsNs' in globalThis) throw Error('private observer seam exposed');
      const leaf=document.createElement('div');leaf.setAttribute('class','first');document.body.appendChild(leaf);leaf.setAttribute('class','second');
    })()"#,
    );
    assert_eq!(mutation_observers::payloads_built() - before, 0);
    run_js_checked(
        scope,
        r#"(() => {
      const observer=new MutationObserver(()=>{});observer.smilImmediate=true;observer['smil-observer']=true;
      observer.observe(document.body,{subtree:true,childList:true,attributes:true});
      const leaf=document.createElement('div');document.body.appendChild(leaf);leaf.setAttribute('data-x','1');
      const rows=observer.takeRecords();
      if(rows.length!==2||rows[0].type!=='childList'||rows[1].type!=='attributes'||rows[1].attributeName!=='data-x')throw Error('guest observer records lost');
    })()"#,
    );
    assert_eq!(mutation_observers::payloads_built() - before, 2);
    reset();
}

#[test]
fn skipped_leaf_still_detects_later_smil_insertion() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body></body>");
    run_js_checked(
        scope,
        r#"(() => {
      const leaf=document.createElement('div');document.body.appendChild(leaf);
      const n='http://www.w3.org/2000/svg';
      const root=document.createElementNS(n,'svg'),rect=document.createElementNS(n,'rect'),anim=document.createElementNS(n,'animate');
      rect.setAttribute('x','5');anim.setAttribute('attributeName','x');anim.setAttribute('from','10');anim.setAttribute('to','110');anim.setAttribute('dur','2s');
      rect.appendChild(anim);root.appendChild(rect);leaf.appendChild(root);root.pauseAnimations();root.setCurrentTime(1);
      if(rect.x.animVal.value!==60)throw Error('later animation was missed');
    })()"#,
    );
    reset();
}

#[test]
fn cross_document_observer_records_follow_mutation_order() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body></body>");
    run_js_checked(
        scope,
        r#"(() => {
      const a=document.implementation.createHTMLDocument('a'),b=document.implementation.createHTMLDocument('b');
      const f=document.createElement('iframe');document.body.append(f);const c=f.contentDocument;f.remove();
      const docs=[a,b,c],labels=new Map(docs.map((d,i)=>[d.body,String(i)]));globalThis.crossDocumentOrder=[];
      globalThis.crossDocumentObserver=new MutationObserver(records=>{
        crossDocumentOrder.push(records.map(r=>labels.get(r.target)+':'+r.attributeName).join(','));
        if(crossDocumentOrder.length===1)b.body.setAttribute('from-callback','1');
      });
      for(const d of docs)crossDocumentObserver.observe(d.body,{attributes:true});
      c.body.setAttribute('x','1');a.body.setAttribute('y','1');b.body.setAttribute('z','1');c.body.setAttribute('last','1');
    })()"#,
    );
    scope.perform_microtask_checkpoint();
    run_js_checked(
        scope,
        r#"if(JSON.stringify(crossDocumentOrder)!=='["2:x,0:y,1:z,2:last","1:from-callback"]')throw Error('wrong order: '+JSON.stringify(crossDocumentOrder));"#,
    );
    reset();
}

#[test]
fn observer_delivery_uses_proven_creation_order_across_realms() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body></body>");
    run_js_checked(
        scope,
        r#"(()=>{
      const x=document.createElement('i'),y=document.createElement('i');globalThis.order=[];
      globalThis.first=new MutationObserver(()=>{order.push('first');y.setAttribute('later','1')});
      globalThis.second=new MutationObserver(()=>order.push('second'));
      first.observe(x,{attributes:true});second.observe(y,{attributes:true});
      y.setAttribute('before','1');x.setAttribute('after','1');
    })()"#,
    );
    scope.perform_microtask_checkpoint();
    run_js_checked(
        scope,
        r#"if(JSON.stringify(order)!=='["first","second"]')throw Error('wrong order '+JSON.stringify(order));first.disconnect();second.disconnect();"#,
    );
    run_js_checked(
        scope,
        r#"(()=>{
      const f=document.createElement('iframe');document.body.append(f);globalThis.frame=f;
      const x=document.createElement('i'),y=f.contentDocument.createElement('i');order=[];
      globalThis.childObserver=new f.contentWindow.MutationObserver(()=>order.push('child'));
      globalThis.parentObserver=new MutationObserver(()=>order.push('parent'));
      childObserver.observe(y,{attributes:true});parentObserver.observe(x,{attributes:true});
      x.setAttribute('x','');y.setAttribute('y','');
    })()"#,
    );
    scope.perform_microtask_checkpoint();
    run_js_checked(
        scope,
        r#"if(JSON.stringify(order)!=='["child","parent"]')throw Error('wrong cross-realm order '+JSON.stringify(order));"#,
    );
    reset();
}

#[test]
fn observer_delivery_preserves_arrival_order_when_epoch_is_unknown() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body></body>");
    run_js_checked(
        scope,
        r#"(()=>{globalThis.order=[];globalThis.x=document.createElement('i');globalThis.y=document.createElement('i');globalThis.z=document.createElement('i');globalThis.a=new MutationObserver(()=>order.push('a'));globalThis.b=new MutationObserver(()=>order.push('b'));a.observe(x,{attributes:true});b.observe(y,{attributes:true});})()"#,
    );
    mutation_observers::simulate_order_key_loss(scope);
    run_js_checked(
        scope,
        r#"(()=>{globalThis.c=new MutationObserver(()=>order.push('c'));c.observe(z,{attributes:true});y.setAttribute('x','');x.setAttribute('x','');z.setAttribute('x','')})()"#,
    );
    scope.perform_microtask_checkpoint();
    run_js_checked(
        scope,
        r#"if(JSON.stringify(order)!=='["b","a","c"]')throw Error('ambiguous batch did not fall back '+JSON.stringify(order));"#,
    );
    reset();
}

#[test]
fn snapshot_restored_and_new_observers_are_both_delivered() {
    tests::init_v8();
    startup_snapshot::OBSERVER_ORDER_FIXTURE.with(|flag| flag.set(true));
    let blob = startup_snapshot::build().expect("snapshot with observer");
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
    run_js_checked(scope, "globalThis.newObserver=new MutationObserver(()=>snapshotOrder.push('new'));newObserver.observe(document.body,{attributes:true});document.body.setAttribute('x','1')");
    scope.perform_microtask_checkpoint();
    run_js_checked(
        scope,
        r#"if(JSON.stringify(snapshotOrder.slice().sort())!=='["new","snapshot"]')throw Error('snapshot observers lost: '+JSON.stringify(snapshotOrder))"#,
    );
    reset();
}

#[test]
fn observer_order_write_failure_preserves_pending_callbacks() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body></body>");
    mutation_observers::fail_next_order_set();
    run_js_checked(
        scope,
        r#"(()=>{globalThis.order=[];const a=document.createElement('i'),b=document.createElement('i');globalThis.first=new MutationObserver(()=>order.push('a'));globalThis.second=new MutationObserver(()=>order.push('b'));first.observe(a,{attributes:true});second.observe(b,{attributes:true});b.setAttribute('x','');a.setAttribute('x','')})()"#,
    );
    scope.perform_microtask_checkpoint();
    run_js_checked(
        scope,
        r#"if(JSON.stringify(order)!=='["b","a"]')throw Error('write failure did not fall back '+JSON.stringify(order))"#,
    );
    reset();
}

#[test]
fn observer_order_interruption_stops_v8_work_and_records_survive_retry() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body></body>");
    run_js_checked(
        scope,
        r#"(()=>{globalThis.order=[];globalThis.target=document.createElement('i');globalThis.a=new MutationObserver(rows=>order.push('a:'+rows.length));globalThis.b=new MutationObserver(rows=>order.push('b:'+rows.length));a.observe(target,{attributes:true});b.observe(target,{attributes:true});})()"#,
    );
    mutation_observers::terminate_next_order_read();
    {
        v8::tc_scope!(let catch, scope);
        let source = v8::String::new(catch, "target.setAttribute('x','')").unwrap();
        let _ = v8::Script::compile(catch, source, None).unwrap().run(catch);
        catch.perform_microtask_checkpoint();
        assert!(catch.is_execution_terminating() || catch.has_terminated());
        catch.cancel_terminate_execution();
    }
    run_js_checked(scope, "target.setAttribute('y','')");
    scope.perform_microtask_checkpoint();
    run_js_checked(
        scope,
        r#"if(JSON.stringify(order)!=='["a:2","b:2"]')throw Error('records lost: '+JSON.stringify(order))"#,
    );
    reset();
}

#[test]
#[ignore = "manual work measurement"]
fn measure_observer_pending_delivery_work() {
    fn sample(count: usize, ambiguous: bool) -> u128 {
        tests::init_v8();
        let isolate = &mut tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_with_html_checked(scope, "<!doctype html><body></body>");
        run_js_checked(
            scope,
            &format!(
                r#"(()=>{{globalThis.target=document.createElement('i');globalThis.watchers=[];globalThis.calls=0;for(let i=0;i<{count};i++){{const observer=new MutationObserver(()=>calls++);observer.observe(target,{{attributes:true}});watchers.push(observer)}}}})()"#
            ),
        );
        if ambiguous {
            mutation_observers::simulate_order_key_loss(scope);
        }
        let start = std::time::Instant::now();
        run_js_checked(scope, "target.setAttribute('x','1')");
        scope.perform_microtask_checkpoint();
        let elapsed = start.elapsed().as_micros();
        run_js_checked(
            scope,
            &format!("if(calls!=={count})throw Error('missing callbacks '+calls)"),
        );
        reset();
        elapsed
    }
    for count in [500, 1000, 2000] {
        let mut proven = Vec::new();
        let mut fallback = Vec::new();
        for _ in 0..3 {
            proven.push(sample(count, false));
            fallback.push(sample(count, true));
        }
        proven.sort();
        fallback.sort();
        eprintln!(
            "pending={count} proven_us={} fallback_us={}",
            proven[1], fallback[1]
        );
    }
}

#[test]
fn public_observer_callback_watchdog_stops_batch_and_later_delivery_recovers() {
    fn stop(scope: &mut v8::PinScope, _: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
        scope.terminate_execution();
    }
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body>");
    let global = context.global(scope);
    bind_method(scope, global, "stopHostObserverExecution", stop);
    run_js_checked(
        scope,
        r#"globalThis.delivered=[];globalThis.stopOnce=true;
      globalThis.target=document.createElement('div');
      globalThis.first=new MutationObserver(records=>{delivered.push(['first',records.length]);if(stopOnce){stopOnce=false;stopHostObserverExecution()}});
      globalThis.second=new MutationObserver(records=>delivered.push(['second',records.length]));
      first.observe(target,{attributes:true});second.observe(target,{attributes:true});"#,
    );
    {
        v8::tc_scope!(let caught, scope);
        // Auto microtasks can run as Script::run returns, so guard the mutation too.
        let source = v8::String::new(caught, "target.setAttribute('first','1')").unwrap();
        let _ = v8::Script::compile(caught, source, None)
            .unwrap()
            .run(caught);
        caught.perform_microtask_checkpoint();
        assert!(caught.is_execution_terminating() || caught.has_terminated());
        caught.cancel_terminate_execution();
        caught.reset();
    }
    run_js_checked(
        scope,
        r#"if(JSON.stringify(delivered)!=='[["first",1]]')throw Error('batch continued after watchdog');target.setAttribute('next','2')"#,
    );
    scope.perform_microtask_checkpoint();
    run_js_checked(
        scope,
        r#"if(JSON.stringify(delivered)!=='[["first",1],["first",1],["second",2]]')throw Error('observer recovery '+JSON.stringify(delivered));first.disconnect();second.disconnect()"#,
    );
    reset();
}

#[test]
fn public_consumer_refuses_non_documents_and_inert_owner_without_guest_calls() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body>");
    fn value<'s>(scope: &mut v8::PinScope<'s, '_>, text: &str) -> v8::Local<'s, v8::Value> {
        let source = v8::String::new(scope, text).unwrap();
        v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
    }
    let callback = v8::Local::<v8::Function>::try_from(value(
        scope,
        "()=>{throw Error('must not call consumer')}",
    ))
    .unwrap();
    for expression in [
        "({get nodeType(){throw Error('guest nodeType')}})",
        "document.body",
        "document.implementation.createHTMLDocument('inert')",
    ] {
        let target = v8::Local::<v8::Object>::try_from(value(scope, expression)).unwrap();
        assert!(!install_mutation_consumer(scope, target, callback));
    }
    run_js_checked(scope,"document.body.append(document.createElement('b'));if(document.body.lastChild.localName!=='b')throw Error('page damaged')");
    reset();
}
