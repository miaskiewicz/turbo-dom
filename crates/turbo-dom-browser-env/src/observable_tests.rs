use super::*;

fn with_page(body: &str) {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body><div id=child></div></body>");
    run_js_checked(scope, body);
    reset();
}

#[test]
fn observable_sync_lifetime_and_observer_conversions_match_chrome() {
    with_page(
        r#"(() => {
      const check=(v,m)=>{if(!v)throw Error(m)};
      const eq=(v,e,m)=>check(JSON.stringify(v)===JSON.stringify(e),m+': '+JSON.stringify(v));
      const trace=[]; let subscriber;
      const obs=new Observable(s=>{subscriber=s;trace.push(['enter',s.active,s.signal.aborted]);s.addTeardown(()=>trace.push(['t1',s.active,s.signal.aborted]));s.addTeardown(()=>trace.push(['t2',s.active,s.signal.aborted]));s.signal.addEventListener('abort',()=>trace.push(['abort',s.active,s.signal.aborted]));s.next(1);s.complete();s.next(2);trace.push(['exit',s.active,s.signal.aborted]);});
      const result=obs.subscribe({next:v=>trace.push(['next',v]),complete:()=>trace.push('complete')});
      check(result===undefined,'subscribe result');subscriber.addTeardown(()=>trace.push('late'));
      eq(trace,[['enter',true,false],['next',1],['abort',false,true],['t2',false,true],['t1',false,true],'complete',['exit',false,true],'late'],'teardown');
      let starts=0,current;const values=[];const a=new AbortController(),b=new AbortController();
      const shared=new Observable(s=>{starts++;current=s;s.addTeardown(()=>values.push('teardown'));});
      shared.subscribe(v=>values.push('a'+v),{signal:a.signal});const first=current;
      shared.subscribe(v=>values.push('b'+v),{signal:b.signal});current.next('x');a.abort();check(first.active,'one abort');current.next('y');b.abort();check(!first.active,'all abort');
      shared.subscribe(v=>values.push('c'+v));check(starts===2&&current!==first,'reopen');current.next('z');current.complete();
      eq(values,['ax','bx','by','teardown','cz','teardown'],'multicast');
      const reads=[],receiver=[];const obj={get complete(){reads.push('complete');return function(){'use strict';receiver.push(this===undefined)}},get error(){reads.push('error')},get next(){reads.push('next');return function(){'use strict';receiver.push(this===undefined)}}};
      new Observable(s=>{s.next(1);s.complete()}).subscribe(obj);eq(reads,['complete','error','next'],'getters');eq(receiver,[true,true],'callback this');
      const aborted=new AbortController();aborted.abort('x');let state;
      new Observable(s=>{state=[s.active,s.signal.aborted,s.signal.reason];s.addTeardown(()=>state.push('teardown'))}).subscribe(()=>{}, {signal:aborted.signal});eq(state,[false,true,'x','teardown'],'already aborted');
      for(const action of [()=>new Observable(),()=>Observable(()=>{}),()=>new Subscriber(),()=>subscriber.next(),()=>subscriber.error(),()=>subscriber.addTeardown(1)]){let threw=false;try{action()}catch(e){threw=e instanceof TypeError}check(threw,'required/constructor');}
    })()"#,
    );
}

#[test]
fn observable_operators_and_event_target_when_follow_chrome() {
    with_page(
        r#"(() => {
      const check=(v,m)=>{if(!v)throw Error(m)};
      const eq=(v,e,m)=>check(JSON.stringify(v)===JSON.stringify(e),m+': '+JSON.stringify(v));
      const values=[],indices=[];
      new Observable(s=>{s.next(1);s.next(2);s.next(3);s.complete()}).map((v,i)=>{indices.push(i);return v*2}).filter(v=>v>2).drop(1).subscribe({next:v=>values.push(v),complete:()=>values.push('done')});
      eq(values,[6,'done'],'pipeline');eq(indices,[0,1,2],'indices');
      const events=[],body=document.body,child=document.getElementById('child'),controller=new AbortController();
      body.when('x',{capture:true}).subscribe(e=>events.push(e.eventPhase),{signal:controller.signal});
      body.when('x',{capture:false}).subscribe(e=>events.push(e.eventPhase));
      child.dispatchEvent(new Event('x',{bubbles:true}));controller.abort();child.dispatchEvent(new Event('x',{bubbles:true}));
      eq(events,[1,3,3],'when phases and abort');
      const t=new EventTarget();let passive;t.when('y',{passive:true}).subscribe(e=>{e.preventDefault();passive=e.defaultPrevented});t.dispatchEvent(new Event('y',{cancelable:true}));check(passive===false,'passive');
      const order=[];const opts=new Proxy({capture:true,passive:true},{get(o,p){order.push('get:'+String(p));return o[p]}});t.when({toString(){order.push('type');return 'z'}},opts);eq(order,['type','get:capture','get:passive'],'conversion order');
      for(const action of [()=>EventTarget.prototype.when.call({},'x'),()=>t.when(),()=>t.when(Symbol()),()=>t.when('x',true)]){let threw=false;try{action()}catch(e){threw=e instanceof TypeError}check(threw,'when validation');}
    })()"#,
    );
}

#[test]
fn observable_reports_callback_errors_and_keeps_delivery_active() {
    with_page(
        r#"(() => {
      const log=[],check=(v,m)=>{if(!v)throw Error(m)};
      addEventListener('error',e=>{log.push(['reported',e.error?.message||String(e.error)]);e.preventDefault()});
      let subscriber;const source=new Observable(s=>{subscriber=s});
      source.subscribe({next:v=>{log.push(['next',v]);if(v===1)throw Error('next-error')},complete:()=>log.push('complete')});
      const saved=globalThis.reportError;globalThis.reportError=()=>{throw Error('patched reportError')};
      try{subscriber.next(1);log.push(['active',subscriber.active]);subscriber.next(2);subscriber.complete();}finally{globalThis.reportError=saved;}
      new Observable(()=>{throw Error('init-error')}).subscribe({error:e=>log.push(['caught',e.message])});
      new Observable(()=>{throw Error('unhandled')}).subscribe();
      check(JSON.stringify(log)===JSON.stringify([['next',1],['reported','next-error'],['active',true],['next',2],'complete',['caught','init-error'],['reported','unhandled']]),'error delivery '+JSON.stringify(log));
    })()"#,
    );
}

#[test]
fn observable_reentry_counts_and_patched_methods_do_not_change_delivery() {
    with_page(
        r#"(() => {
      const log=[],check=(v,m)=>{if(!v)throw Error(m)};
      let subscriber;const first=new AbortController();const source=new Observable(s=>{subscriber=s});
      source.subscribe(()=>{log.push('first');first.abort()},{signal:first.signal});source.subscribe(()=>log.push('second'));subscriber.next(1);
      check(JSON.stringify(log)==='["first","second"]','observer removal during notify');
      const closes=[];let current,serial=0,stream;stream=new Observable(s=>{const n=++serial;current=s;closes.push(['open',n]);s.addTeardown(()=>{closes.push(['teardown',n,s.active]);s.addTeardown(()=>closes.push(['late',n]));if(n===1){stream.subscribe(v=>closes.push(['new',v]));current.next(8)}})});
      stream.subscribe({complete(){closes.push('complete')}});const before=current;before.complete();closes.push(['after',before.active,current.active]);
      check(JSON.stringify(closes)==='[["open",1],["teardown",1,false],["late",1],["open",2],["new",8],"complete",["after",false,true]]','teardown reentry');
      const nested=[];let nestedSubscriber;const nestedSource=new Observable(s=>{nestedSubscriber=s});
      nestedSource.subscribe(v=>{nested.push('a'+v);if(v===1)nestedSubscriber.next(2)});nestedSource.subscribe(v=>nested.push('b'+v));nestedSubscriber.next(1);
      check(JSON.stringify(nested)==='["a1","a2","b2","b1"]','nested delivery');
      let proxyCalls=0;const proxy=new Proxy(function(){},{apply(){proxyCalls++}});nestedSource.subscribe(proxy);nestedSubscriber.next(3);check(proxyCalls===1,'callable proxy observer');
      const methods=Object.getOwnPropertyDescriptors(Subscriber.prototype),sub=Observable.prototype.subscribe;const values=[];
      try{
        Subscriber.prototype.next=()=>{throw Error('patched next')};Subscriber.prototype.complete=()=>{throw Error('patched complete')};Observable.prototype.subscribe=()=>{throw Error('patched subscribe')};
        const mapped=source.map(v=>v*2);Reflect.apply(sub,mapped,[v=>values.push(v)]);Reflect.apply(methods.next.value,subscriber,[3]);
      }finally{Object.defineProperties(Subscriber.prototype,methods);Observable.prototype.subscribe=sub;}
      check(JSON.stringify(values)==='[6]','captured internal callbacks');
      const order=[];try{source.subscribe({get complete(){order.push('complete');return 1},get error(){order.push('error')}})}catch(e){check(e instanceof TypeError,'callback type');}
      check(JSON.stringify(order)==='["complete"]','dictionary stops after invalid member');
      const count=[];new Observable(s=>{s.next(1);s.complete()}).drop(Infinity).subscribe(v=>count.push(v));
      new Observable(s=>{s.next(2);s.complete()}).drop(-1).subscribe(v=>count.push(v));
      check(JSON.stringify(count)==='[1]','IDL integer values');
      let rejected=false;try{source.drop(1n)}catch(e){rejected=e instanceof TypeError}check(rejected,'BigInt rejected');
    })()"#,
    );
}

#[test]
fn observable_install_preserves_embedder_globals() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    let setup = v8::String::new(scope, "globalThis.Observable = function HostObservable() {}; globalThis.Subscriber = function HostSubscriber() {}; globalThis.savedObservable = Observable; globalThis.savedSubscriber = Subscriber;").unwrap();
    v8::Script::compile(scope, setup, None)
        .unwrap()
        .run(scope)
        .unwrap();
    install_with_html_checked(scope, "<!doctype html><body></body>");
    run_js_checked(scope, "if (Observable !== savedObservable || Subscriber !== savedSubscriber) throw Error('host Observable overwritten')");
    reset();
}

#[test]
fn observable_reinstall_retains_existing_subscriptions() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body></body>");
    run_js_checked(scope, "globalThis.savedObservable = Observable;globalThis.retainedSubscriber=null;globalThis.retainedValues=[];globalThis.retainedStream=new Observable(s=>{retainedSubscriber=s});retainedStream.subscribe(v=>retainedValues.push(v));");
    install_with_html_checked(scope, "<!doctype html><body></body>");
    run_js_checked(scope, "if(Observable!==savedObservable)throw Error('constructor changed');retainedSubscriber.next(7);if(retainedValues.join()!=='7')throw Error('retained subscription lost');let n=0;document.body.when('x').subscribe(()=>n++);document.body.dispatchEvent(new Event('x'));if(n!==1)throw Error('new target delivery lost');");
    reset();
}

#[test]
fn observable_borrowed_methods_report_callback_errors_in_callback_realm() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let parent = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, parent);
    install_with_html_checked(scope, "<!doctype html><body></body>");
    let child = v8::Context::new(scope, Default::default());
    child.set_security_token(parent.get_security_token(scope));
    {
        let scope = &mut v8::ContextScope::new(scope, child);
        install_independent_html_checked(scope, "<!doctype html><body></body>");
    }
    let key = v8::String::new(scope, "child").unwrap();
    parent
        .global(scope)
        .set(scope, key.into(), child.global(scope).into());
    run_js_checked(
        scope,
        r#"(() => {
      const log=[];addEventListener('error',e=>{log.push(['parent',e.error?.message]);e.preventDefault()});
      child.addEventListener('error',e=>{log.push(['child',e.error?.message]);e.preventDefault()});
      let parentSub;const parentSource=new Observable(s=>{parentSub=s});
      parentSource.subscribe(child.Function('throw new Error("child callback")'));parentSub.next(1);
      let childSub;const childSource=new child.Observable(s=>{childSub=s});
      childSource.subscribe(Function('throw new Error("parent callback")'));childSub.next(1);
      let foreignSub;const foreign=new child.Observable(s=>{foreignSub=s});let value;
      Observable.prototype.subscribe.call(foreign,v=>value=v);Subscriber.prototype.next.call(foreignSub,9);
      if(JSON.stringify(log)!=='[["child","child callback"],["parent","parent callback"]]')throw Error('error realm '+JSON.stringify(log));
      if(value!==9 || foreignSub.signal instanceof child.AbortSignal)throw Error('borrowed Subscriber realm');
      log.length=0;
      new Observable(child.Function('throw Error("child source")')).subscribe();
      new child.Observable(Function('throw Error("parent source")')).subscribe();
      let first,second;new Observable(s=>{first=s}).subscribe();first.error(new child.Error('foreign value'));
      new child.Observable(s=>{second=s}).subscribe();second.error(new Error('local value'));
      if(JSON.stringify(log)!=='[["parent","child source"],["child","parent source"],["parent","foreign value"],["parent","local value"]]')throw Error('unhandled realm '+JSON.stringify(log));
      log.length=0;let inspectSource;const foreignError=new child.Error('source foreign');new Observable(s=>{inspectSource=s}).inspect({error:child.Function('throw Error("hook child")')}).subscribe({error:e=>log.push(['observer',e.message])});inspectSource.error(foreignError);
      if(JSON.stringify(log)!=='[["observer","hook child"],["parent","source foreign"]]')throw Error('inspect realm '+JSON.stringify(log));
    })()"#,
    );
    reset();
}

#[test]
fn observable_callback_termination_propagates() {
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    fn mark(_scope: &mut v8::PinScope, _args: v8::FunctionCallbackArguments, _rv: v8::ReturnValue) {
        STARTED.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    STARTED.store(false, std::sync::atomic::Ordering::SeqCst);
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    let watchdog = isolate.thread_safe_handle();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body></body>");
    let global = context.global(scope);
    bind_method(scope, global, "markForTest", mark);
    let code = v8::String::new(scope, "new Observable(s => { s.next(1); globalThis.after = true; }).subscribe(() => { markForTest(); while (true) {} });").unwrap();
    let script = v8::Script::compile(scope, code, None).unwrap();
    let thread = std::thread::spawn(move || {
        for _ in 0..500 {
            if STARTED.load(std::sync::atomic::Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        watchdog.terminate_execution();
    });
    v8::tc_scope!(let scope, scope);
    assert!(script.run(scope).is_none());
    thread.join().unwrap();
    assert!(
        STARTED.load(std::sync::atomic::Ordering::SeqCst),
        "observer callback did not run"
    );
    assert!(scope.is_execution_terminating());
    scope.cancel_terminate_execution();
    run_js_checked(
        scope,
        "if (globalThis.after) throw Error('continued after termination');",
    );
    reset();
}

#[test]
fn observable_snapshot_contexts_keep_private_brands_and_realms() {
    tests::init_v8();
    SNAPSHOT_PATH_FOR_TEST.with(|on| on.set(true));
    let blob = snapshot_blob().expect("snapshot builds");
    let isolate = &mut v8::Isolate::new(blob.create_params());
    v8::scope!(let scope, isolate);
    let parent = v8::Context::new(scope, Default::default());
    {
        let scope = &mut v8::ContextScope::new(scope, parent);
        install_with_html_checked(scope, "<!doctype html><body></body>");
    }
    let child = v8::Context::new(scope, Default::default());
    child.set_security_token(parent.get_security_token(scope));
    {
        let scope = &mut v8::ContextScope::new(scope, child);
        install_independent_html_checked(scope, "<!doctype html><body></body>");
    }
    {
        let scope = &mut v8::ContextScope::new(scope, parent);
        let key = v8::String::new(scope, "child").unwrap();
        parent
            .global(scope)
            .set(scope, key.into(), child.global(scope).into());
        run_js_checked(
            scope,
            r#"(() => {
          const log=[];addEventListener('error',e=>{log.push('parent:'+e.error.message);e.preventDefault()});
          child.addEventListener('error',e=>{log.push('child:'+e.error.message);e.preventDefault()});
          let sub;const source=new child.Observable(s=>{sub=s});
          if(Observable.from(source)!==source)throw Error('foreign Observable identity');
          Observable.prototype.subscribe.call(source,child.Function('throw Error("callback")'));
          Subscriber.prototype.next.call(sub,1);sub.error(new Error('explicit'));
          if(JSON.stringify(log)!=='["child:callback","parent:explicit"]')throw Error('snapshot realm '+JSON.stringify(log));
          let value;new Observable(s=>{s.next(4);s.complete()}).map(v=>v*2).subscribe(v=>value=v);
          if(value!==8)throw Error('snapshot mapping');const flatValues=[];const foreignSource=new child.Observable(s=>{s.next(3);s.complete()});Observable.prototype.flatMap.call(foreignSource,v=>[v,v+1]).subscribe(v=>flatValues.push(v));if(JSON.stringify(flatValues)!=='[3,4]')throw Error('snapshot flatten');let sourceStarted=false,completed=false;new Observable(()=>{sourceStarted=true}).takeUntil(new child.Observable(s=>s.next(1))).subscribe({complete(){completed=true}});if(sourceStarted||!completed)throw Error('snapshot takeUntil');
        })()"#,
        );
        run_js_checked(scope, "globalThis.snapshotTerminalDone=false;globalThis.snapshotTerminalValue=null;const snapshotPromise=Observable.prototype.first.call(new child.Observable(s=>{s.next(9);s.complete()}));if(!(snapshotPromise instanceof Promise))throw Error('wrong Promise realm');snapshotPromise.then(v=>{snapshotTerminalValue=v;snapshotTerminalDone=true},e=>{snapshotTerminalValue=String(e);snapshotTerminalDone=true});");
        run_js_checked(scope, "globalThis.snapshotFromDone=false;globalThis.snapshotFromValue=null;Observable.from(child.Promise.resolve(12)).first().then(v=>{snapshotFromValue=v;snapshotFromDone=true},e=>{snapshotFromValue=String(e);snapshotFromDone=true});globalThis.snapshotSomeDone=false;globalThis.snapshotSomeValue=null;Observable.prototype.some.call(new child.Observable(s=>{s.next(5);s.complete()}),v=>v===5).then(v=>{snapshotSomeValue=v;snapshotSomeDone=true},e=>{snapshotSomeValue=String(e);snapshotSomeDone=true});");
        scope.perform_microtask_checkpoint();
        run_js_checked(scope, "if(!snapshotTerminalDone||snapshotTerminalValue!==9)throw Error('snapshot terminal: '+snapshotTerminalValue);if(!snapshotFromDone||snapshotFromValue!==12)throw Error('snapshot from: '+snapshotFromValue);if(!snapshotSomeDone||snapshotSomeValue!==true)throw Error('snapshot some: '+snapshotSomeValue);");
    }
    SNAPSHOT_PATH_FOR_TEST.with(|on| on.set(false));
    reset();
}

#[test]
fn observable_terminal_methods_match_chrome() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body></body>");
    run_js_checked(
        scope,
        r#"globalThis.terminalDone=false;globalThis.terminalFailure=null;
      (async()=>{
        const check=(v,m)=>{if(!v)throw Error(m)};const eq=(a,b,m)=>check(JSON.stringify(a)===JSON.stringify(b),m+':'+JSON.stringify(a));
        const empty=new Observable(s=>s.complete());
        for(const name of ['first','last']){let e;try{await empty[name]()}catch(x){e=x}check(e instanceof RangeError,'empty '+name)}
        let error;try{await empty.reduce(()=>0)}catch(e){error=e}check(error instanceof TypeError,'empty reduce');
        check(await empty.every(()=>false),'empty every');check(!(await empty.some(()=>true)),'empty some');check(await new Observable(s=>{s.next(1);s.next(2);s.complete()}).some((v,i)=>v===2&&i===1),'some');check(await empty.find(()=>true)===undefined,'empty find');eq(await empty.toArray(),[],'empty array');
        for(const name of ['every','some','find','reduce','forEach']){let promise;try{promise=empty[name]()}catch{throw Error(name+' threw synchronously')}let e;try{await promise}catch(x){e=x}check(e instanceof TypeError,name+' missing');}
        const log=[];const stream=new Observable(s=>{s.addTeardown(()=>log.push('teardown'));for(let i=1;i<=3;i++){log.push(['before',i,s.active]);s.next(i);log.push(['after',i,s.active])}s.complete()});
        check(await stream.find((v,i)=>{log.push(['predicate',v,i]);return v===2})===2,'find value');
        eq(log,[['before',1,true],['predicate',1,0],['after',1,true],['before',2,true],['predicate',2,1],'teardown',['after',2,false],['before',3,false],['after',3,false]],'find teardown');
        const calls=[];check(await new Observable(s=>{s.next('a');s.next('b');s.complete()}).reduce((a,b,i)=>{calls.push([a,b,i]);return a+b})==='ab','reduce');eq(calls,[['a','b',1]],'reduce index');
        const undefinedCalls=[];check(await new Observable(s=>{s.next(4);s.next(7);s.complete()}).reduce((a,v,i)=>{undefinedCalls.push([a,v,i]);return a+v},undefined)===11,'undefined seed');eq(undefinedCalls,[[4,7,1]],'undefined seed index');
        const getterController=new AbortController();let getterReads=0,getterStarted=0;const cold=new Observable(()=>getterStarted++);let getterError;try{await cold.first({get signal(){getterReads++;getterController.abort('getter');return getterController.signal}})}catch(e){getterError=e}check(getterError==='getter'&&getterReads===1&&getterStarted===0,'reentrant signal getter');
        const getterFailure=new Error('bad getter');try{await cold.first({get signal(){throw getterFailure}})}catch(e){getterError=e}check(getterError===getterFailure,'throwing signal getter');
        for(const [name,args] of [['every',[()=>true]],['first',[]],['reduce',[()=>true]]]){let p;try{p=Observable.prototype[name].call({},...args)}catch{throw Error('brand threw synchronously')}let e;try{await p}catch(x){e=x}check(e instanceof TypeError,'brand rejection '+name)}
        const savedPromise=globalThis.Promise,savedAbort=AbortController.prototype.abort,savedApply=Reflect.apply;let poisoned;try{globalThis.Promise=function(){throw Error('poison Promise')};AbortController.prototype.abort=function(){throw Error('poison abort')};Reflect.apply=function(){throw Error('poison apply')};poisoned=new Observable(s=>{s.next(1);s.complete()}).first()}finally{globalThis.Promise=savedPromise;AbortController.prototype.abort=savedAbort;Reflect.apply=savedApply}check(await poisoned===1,'poisoned globals');
        const aborted=new AbortController();aborted.abort('reason');let started=0,rejected;const source=new Observable(()=>started++);try{await source.first({signal:aborted.signal})}catch(e){rejected=e}check(rejected==='reason'&&started===0,'already aborted');
        const active=new AbortController();let current;const pending=new Observable(s=>{current=s});const result=pending.last({signal:active.signal});active.abort('later');try{await result}catch(e){rejected=e}check(rejected==='later'&&!current.active,'later abort');
        const e=new Error('predicate');let observed;const p=new Observable(s=>{s.next(1);observed=s.active}).every(()=>{throw e});try{await p}catch(x){rejected=x}check(rejected===e&&!observed,'predicate error');
        for(const name of ['every','find','first','last','reduce','forEach','toArray']){const d=Object.getOwnPropertyDescriptor(Observable.prototype,name);check(d.enumerable&&d.configurable&&d.writable,'descriptor '+name)}
      })().then(()=>terminalDone=true,e=>{terminalFailure=String(e);terminalDone=true});"#,
    );
    scope.perform_microtask_checkpoint();
    run_js_checked(
        scope,
        "if(!terminalDone||terminalFailure)throw Error('terminal: '+terminalFailure);",
    );
    reset();
}

#[test]
fn observable_from_inputs_match_chrome() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body></body>");
    run_js_checked(
        scope,
        r#"globalThis.fromDone=false;globalThis.fromFailure=null;
      (async()=>{
        const check=(v,m)=>{if(!v)throw Error(m)};const eq=(a,b,m)=>check(JSON.stringify(a)===JSON.stringify(b),m+':'+JSON.stringify(a));
        const source=new Observable(s=>s.complete());check(Observable.from(source)===source,'identity');
        for(const x of [null,1,'abc',Symbol(),{},new Proxy(Promise.resolve(1),{})]){let e;try{Observable.from(x)}catch(x){e=x}check(e instanceof TypeError,'invalid input')}
        const log=[];const input={get [Symbol.asyncIterator](){log.push('get async');return undefined},get [Symbol.iterator](){log.push('get sync');return function(){log.push('call sync');let n=0;return{next(){log.push('next');return n++<2?{value:n,done:false}:{done:true}}}}}};
        const stream=Observable.from(input);log.push('made');eq(await stream.toArray(),[1,2],'iterable values');eq(log,['get async','get sync','made','get sync','call sync','next','next','next'],'iterator getter order');
        const order=[];let calls=0;const stopped={ [Symbol.iterator](){return{next(){if(++calls>10)throw Error('cap');return{get value(){order.push('value');return 2},get done(){order.push('done');return false}}},return(){order.push('return');return {done:true}}}}};
        check(await Observable.from(stopped).first()===2,'first value');eq(order,['value','done','return'],'iterator close');
        const bad=[];let error;try{await Observable.from({[Symbol.iterator](){return{next(){bad.push('next');throw Error('next')},return(){bad.push('return');return {done:true}}}}}).toArray()}catch(e){error=e}check(error?.message==='next','next error');eq(bad,['next'],'no close on next error');
        eq(await Observable.from(Promise.resolve(7)).toArray(),[7],'promise');const poisoned=Promise.resolve(3);let constructorReads=0;Object.defineProperty(poisoned,'constructor',{get(){constructorReads++;throw Error('constructor poison')}});eq(await Observable.from(poisoned).toArray(),[3],'poisoned promise constructor');check(constructorReads===0,'promise constructor read');async function* gen(){yield 8;yield 9}eq(await Observable.from(gen()).toArray(),[8,9],'async iterable');let asyncCount=0,asyncReads=0;const asyncPoison={ [Symbol.asyncIterator](){return{next(){const p=Promise.resolve(asyncCount++?{done:true}:{value:4,done:false});Object.defineProperty(p,'constructor',{get(){asyncReads++;throw Error('poison')}});return p}}}};eq(await Observable.from(asyncPoison).toArray(),[4],'poisoned async next');check(asyncReads===0,'async promise constructor read');
        const errors=[];const errorListener=e=>{errors.push(e.error);e.preventDefault()};addEventListener('error',errorListener);
        try{
          for(const kind of ['throw','primitive']){let n=0;const items={[Symbol.iterator](){return{next(){if(++n>10)throw Error('cap');return{value:1,done:false}},return(){if(kind==='throw')throw Error('return thrown');return 5}}}};check(await Observable.from(items).first()===1,'return resolved');}
          check(errors.length===2&&errors[0].message==='return thrown'&&errors[1] instanceof TypeError,'return errors');
          let rejectPromise;const inputPromise=new Promise((resolve,reject)=>{rejectPromise=reject});const promiseController=new AbortController();let promiseDelivered=false;Observable.from(inputPromise).subscribe(()=>promiseDelivered=true,{signal:promiseController.signal});promiseController.abort();rejectPromise(Error('late promise'));await Promise.resolve();await Promise.resolve();check(!promiseDelivered&&errors.some(e=>e.message==='late promise'),'late promise rejection');
          let rejectNext;const pending={[Symbol.asyncIterator](){return{next(){return new Promise((resolve,reject)=>{rejectNext=reject})},return(){return Promise.resolve({done:true})}}}};const controller=new AbortController();let delivered=false;Observable.from(pending).subscribe(()=>delivered=true,{signal:controller.signal});controller.abort();rejectNext(Error('late next'));await Promise.resolve();await Promise.resolve();check(!delivered&&errors.some(e=>e.message==='late next'),'late async rejection');
        }finally{removeEventListener('error',errorListener)}
        const d=Object.getOwnPropertyDescriptor(Observable,'from');check(d.value.length===1&&d.writable&&d.enumerable&&d.configurable,'descriptor');
      })().then(()=>fromDone=true,e=>{fromFailure=String(e);fromDone=true});"#,
    );
    scope.perform_microtask_checkpoint();
    run_js_checked(
        scope,
        "if(!fromDone||fromFailure)throw Error('Observable.from: '+fromFailure);",
    );
    reset();
}

#[test]
fn observable_flattening_matches_chrome() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body></body>");
    run_js_checked(
        scope,
        r#"globalThis.flattenDone=false;globalThis.flattenFailure=null;
      (async()=>{
        const check=(v,m)=>{if(!v)throw Error(m)};const eq=(a,b,m)=>check(JSON.stringify(a)===JSON.stringify(b),m+':'+JSON.stringify(a));
        let outer,one,two;const log=[];const a=new Observable(s=>{one=s;log.push('one open');s.addTeardown(()=>log.push('one close'))});const b=new Observable(s=>{two=s;log.push('two open');s.addTeardown(()=>log.push('two close'))});const src=new Observable(s=>{outer=s;log.push('outer open');s.addTeardown(()=>log.push('outer close'))});
        src.flatMap((v,i)=>{log.push(['map',v,i]);return v===1?a:b}).subscribe({next:v=>log.push(['next',v]),complete:()=>log.push('done')});outer.next(1);outer.next(2);outer.complete();log.push('outer completed');one.next(10);one.complete();two.next(20);two.complete();
        eq(log,['outer open',['map',1,1],'one open','outer close','outer completed',['next',10],'one close',['map',2,2],'two open',['next',20],'two close','done'],'flat ordering');
        let root;const order=[];const outside=new Observable(s=>{root=s});const inside=new Observable(s=>{s.addTeardown(()=>order.push('old close'))});outside.switchMap(v=>{order.push('map '+v);return v===1?inside:[]}).subscribe(()=>{});root.next(1);root.next(2);eq(order,['map 1','old close','map 2'],'switch order');
        let firstSource,inner;const sw=[];const outerObs=new Observable(s=>{firstSource=s;s.signal.addEventListener('abort',()=>sw.push('outer abort'));s.addTeardown(()=>sw.push('outer tear'))});const innerObs=new Observable(s=>{inner=s;s.signal.addEventListener('abort',()=>sw.push('inner abort'));s.addTeardown(()=>sw.push('inner tear'))});const c=new AbortController();outerObs.switchMap(()=>innerObs).subscribe(()=>{}, {signal:c.signal});firstSource.next(1);c.abort();eq(sw,['outer abort','outer tear','inner abort','inner tear'],'abort order');
        eq(await new Observable(s=>{s.next(1);s.next(2);s.complete()}).flatMap(v=>[v,v+10]).toArray(),[1,11,2,12],'array');eq(await new Observable(s=>{s.next(1);s.complete()}).switchMap(v=>Promise.resolve(v+4)).toArray(),[5],'promise');
        const error=Error('oops'),calls=[];eq(await new Observable(s=>{s.next(1);s.error(error)}).catch(function(e){'use strict';calls.push([e===error,this===undefined,arguments.length]);return [e.message,2]}).toArray(),[1,'oops',2],'catch');eq(calls,[[true,true,1]],'catch args');
        let invalid;try{await new Observable(s=>{s.next(1);s.complete()}).flatMap(()=>1).toArray()}catch(e){invalid=e}check(invalid instanceof TypeError,'invalid mapped input');
        let switchSource;const indexes=[];new Observable(s=>{switchSource=s}).switchMap(function(v,i){'use strict';indexes.push([v,i,this===undefined,arguments.length]);return[v]}).subscribe(()=>{});switchSource.next('a');switchSource.next('b');eq(indexes,[['a',1,true,2],['b',2,true,2]],'switch indexes');
        let recursive;const nested=[];new Observable(s=>{recursive=s}).flatMap((v,i)=>{nested.push(['map',v,i]);if(v===1)recursive.next(2);return[v]}).subscribe(v=>nested.push(['next',v]));recursive.next(1);eq(nested,[['map',1,1],['next',1],['map',2,2],['next',2]],'flat reentry');
        let source3,third,second;const order3=[];const stream3=new Observable(s=>{source3=s});const first3=new Observable(s=>{s.addTeardown(()=>{order3.push('first close');source3.next(3)})});const inner3=new Observable(s=>{third=s;order3.push(['third open',s.active]);s.addTeardown(()=>order3.push('third close'))});const inner2=new Observable(s=>{second=s;order3.push(['second open',s.active]);s.addTeardown(()=>order3.push('second close'))});stream3.switchMap((v,i)=>{order3.push(['map',v,i]);return v===1?first3:v===2?inner2:inner3}).subscribe(v=>order3.push(['next',v]));source3.next(1);source3.next(2);order3.push(['states',third.active,second.active]);third.next(30);second.next(20);
        eq(order3,[['map',1,1],'first close',['map',3,2],['third open',true],['map',2,3],['second open',true],['states',true,true],['next',30],['next',20]],'switch reentry');
        for(const name of ['flatMap','switchMap']){let abortedSource;const abortLog=[],ac=new AbortController();const target=new Observable(s=>abortLog.push(['inner open',s.active]));new Observable(s=>{abortedSource=s;s.addTeardown(()=>abortLog.push('outer close'))})[name](()=>{abortLog.push('map');ac.abort();return target}).subscribe(()=>{},{signal:ac.signal});abortedSource.next(1);eq(abortLog,['map','outer close',['inner open',false]],name+' mapper abort');}
        let sum=0;new Observable(s=>{for(let i=0;i<10000;i++)s.next(i);s.complete()}).flatMap(v=>[v]).subscribe(v=>sum+=v);check(sum===49995000,'long flat stream');
        for(const name of ['flatMap','switchMap','catch']){let e;try{src[name]()}catch(x){e=x}check(e instanceof TypeError,'missing callback '+name)}
      })().then(()=>flattenDone=true,e=>{flattenFailure=String(e);flattenDone=true});"#,
    );
    scope.perform_microtask_checkpoint();
    run_js_checked(
        scope,
        "if(!flattenDone||flattenFailure)throw Error('flatten: '+flattenFailure);",
    );
    reset();
}

#[test]
fn observable_remaining_operators_match_chrome() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body></body>");
    run_js_checked(
        scope,
        r#"globalThis.remainingDone=false;globalThis.remainingFailure=null;
      (async()=>{
        const check=(v,m)=>{if(!v)throw Error(m)};const eq=(a,b,m)=>check(JSON.stringify(a)===JSON.stringify(b),m+':'+JSON.stringify(a));
        const finalLog=[];new Observable(s=>{s.addTeardown(()=>finalLog.push('source teardown'));s.next(1);s.complete()}).finally(()=>finalLog.push('finally')).subscribe({next:v=>finalLog.push(['next',v]),complete:()=>finalLog.push('complete')});eq(finalLog,[['next',1],'source teardown','finally','complete'],'finally order');
        let source;const abortLog=[],ac=new AbortController();new Observable(s=>{source=s;s.addTeardown(()=>abortLog.push('source teardown'))}).finally(()=>abortLog.push('finally')).subscribe(()=>{}, {signal:ac.signal});ac.abort('reason');eq(abortLog,['source teardown','finally'],'finally abort');
        const reads=[],inspectLog=[],hooks={};for(const key of ['subscribe','next','error','complete','abort'])Object.defineProperty(hooks,key,{get(){reads.push(key);return function(v){'use strict';inspectLog.push([key,arguments.length,this===undefined,v?.message??v])}}});new Observable(s=>{s.next(2);s.complete()}).inspect(hooks).subscribe({next:v=>inspectLog.push(['observer',v]),complete:()=>inspectLog.push('observer complete')});eq(reads,['abort','complete','error','next','subscribe'],'inspect getter order');eq(inspectLog,[['subscribe',0,true,null],['next',1,true,2],['observer',2],['complete',0,true,null],'observer complete'],'inspect callbacks');
        const errors=[];const errorListener=e=>{errors.push(e.error?.message);e.preventDefault()};addEventListener('error',errorListener);
        try{for(const hook of ['subscribe','next','complete','error','abort']){const log=[];let current;const controller=new AbortController();const input=new Observable(s=>{current=s;log.push('source open');s.addTeardown(()=>log.push('source teardown'))});const d={};d[hook]=()=>{log.push('hook '+hook);throw Error('err '+hook)};input.inspect(d).subscribe({next:v=>log.push(['next',v]),error:e=>log.push(['error',e.message]),complete:()=>log.push('complete')},{signal:controller.signal});if(current){if(hook==='error')current.error(Error('source error'));else if(hook==='complete')current.complete();else if(hook==='abort')controller.abort();else current.next(1)}
          const expected={subscribe:['hook subscribe',['error','err subscribe']],next:['source open','hook next','source teardown',['error','err next']],complete:['source open','source teardown','hook complete',['error','err complete']],error:['source open','source teardown','hook error',['error','err error']],abort:['source open','hook abort','source teardown']};eq(log,expected[hook],'inspect '+hook);
        }eq(errors,['source error','err abort'],'inspect error reports')}finally{removeEventListener('error',errorListener)}
        const ab=[],subController=new AbortController();new Observable(s=>ab.push(['source open',s.active])).inspect({subscribe(){ab.push('subscribe');subController.abort('stop')},abort(...args){ab.push(['abort',args.length,args[0]])}}).subscribe({}, {signal:subController.signal});eq(ab,['subscribe',['source open',false]],'abort during inspect subscribe');
        let nestedSource;const nested=[];new Observable(s=>{nestedSource=s}).inspect({next(v){nested.push(['hook',v]);if(v===1)nestedSource.next(2)}}).subscribe(v=>nested.push(['next',v]));nestedSource.next(1);eq(nested,[['hook',1],['hook',2],['next',2],['next',1]],'inspect nested next');
        const pre=[],preController=new AbortController();preController.abort('pre');new Observable(s=>pre.push(['source',s.active])).finally(()=>pre.push('finally')).subscribe(()=>{}, {signal:preController.signal});eq(pre,['finally',['source',false]],'finally pre-abort');
        const abortArgs=[],reasonController=new AbortController();new Observable(s=>s.addTeardown(()=>abortArgs.push('source close'))).inspect({abort:function(v){'use strict';abortArgs.push(['abort',arguments.length,this===undefined,v])}}).subscribe(()=>{}, {signal:reasonController.signal});reasonController.abort('reason');eq(abortArgs,[['abort',1,true,'reason'],'source close'],'inspect abort args');
        let errorSource;const nextError=[];new Observable(s=>{errorSource=s;s.addTeardown(()=>nextError.push('source close'))}).inspect({next(){nextError.push('next hook');throw Error('bad next')},abort(){nextError.push('abort hook')}}).subscribe({error:e=>nextError.push(['error',e.message])});errorSource.next(1);eq(nextError,['next hook','source close',['error','bad next']],'inspect next error has no abort hook');
        const sync=[];const notifier=new Observable(s=>{sync.push('notifier open');s.next(1);s.complete()});const upstream=new Observable(s=>{sync.push(['source open',s.active]);s.addTeardown(()=>sync.push('source teardown'))});upstream.takeUntil(notifier).subscribe({complete:()=>sync.push('complete')});eq(sync,['notifier open','complete'],'sync notifier');
        let notify,emit;const live=[];const n=new Observable(s=>{notify=s;live.push('notify open');s.addTeardown(()=>live.push('notify close'))});const u=new Observable(s=>{emit=s;live.push('source open');s.addTeardown(()=>live.push('source close'))});u.takeUntil(n).subscribe({next:v=>live.push(['next',v]),complete:()=>live.push('complete')});emit.next(1);notify.next('stop');eq(live,['notify open','source open',['next',1],'notify close','source close','complete'],'live notifier');
        const empty=new Observable(s=>s.complete());check(!(await empty.some(()=>true)),'empty some');check(typeof empty.inspect(null)==='object','inspect null');let inspectBad;try{empty.inspect(false)}catch(e){inspectBad=e}check(inspectBad instanceof TypeError,'inspect primitive');const names=[];const badHooks={};for(const k of ['abort','complete','error','next','subscribe'])Object.defineProperty(badHooks,k,{get(){names.push(k);return k==='next'?1:undefined}});try{empty.inspect(badHooks)}catch(e){inspectBad=e}eq(names,['abort','complete','error','next'],'inspect invalid getter order');check(inspectBad instanceof TypeError,'inspect invalid hook');const iteratorDescriptor=Object.getOwnPropertyDescriptor(Array.prototype,Symbol.iterator);let checkedInspect;try{Object.defineProperty(Array.prototype,Symbol.iterator,{...iteratorDescriptor,value(){throw Error('poison iterator')}});checkedInspect=empty.inspect({})}finally{Object.defineProperty(Array.prototype,Symbol.iterator,iteratorDescriptor)}check(!!checkedInspect,'poisoned hook conversion');for(const name of ['finally','takeUntil']){let e;try{empty[name]()}catch(x){e=x}check(e instanceof TypeError,'missing '+name)}let bad;try{empty.takeUntil([])}catch(e){bad=e}check(bad instanceof TypeError,'takeUntil rejects iterable');
        for(const [name,length] of [['some',1],['finally',1],['inspect',0],['takeUntil',1]]){const d=Object.getOwnPropertyDescriptor(Observable.prototype,name);check(d.value.length===length&&d.enumerable&&d.configurable&&d.writable,'descriptor '+name)}
      })().then(()=>remainingDone=true,e=>{remainingFailure=String(e);remainingDone=true});"#,
    );
    scope.perform_microtask_checkpoint();
    run_js_checked(
        scope,
        "if(!remainingDone||remainingFailure)throw Error('remaining: '+remainingFailure);",
    );
    reset();
}
