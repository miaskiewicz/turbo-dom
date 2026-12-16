import nodeTest from 'node:test';
import {getObservableSupport} from '../src/runtime/index.mjs';
const observableSupport=getObservableSupport();
const test=(name,fn)=>nodeTest(name,{skip:observableSupport.available?false:`Observable host unavailable: ${observableSupport.reason}`},fn);
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createEnvironment } from '../src/runtime/index.mjs';

const nativeSignalWhen=Object.getOwnPropertyDescriptor(globalThis.AbortSignal.prototype,'when');
const nativeTargetWhen=Object.getOwnPropertyDescriptor(globalThis.EventTarget.prototype,'when');
const runtime = new URL('../src/runtime/index.mjs', import.meta.url).href;

test('Observable observer, source and late errors reach the originating window', () => {
  const first=createEnvironment(undefined,{observable:true}).window,second=createEnvironment(undefined,{observable:true}).window,received=[[],[]];
  for(const [index,window] of [first,second].entries())window.addEventListener('error',event=>{
    assert.equal(event instanceof window.ErrorEvent,true);assert.equal(event.target,window);
    assert.equal(event.isTrusted,true);assert.equal(event.cancelable,true);assert.equal(event.bubbles,false);
    received[index].push(event.error);event.preventDefault();
  });
  const errors=[Error('observer'),Error('source'),Error('late')];let sink;
  new first.Observable(s=>{sink=s;}).subscribe(()=>{throw errors[0]});
  sink.next(1);sink.error(errors[1]);sink.error(errors[2]);
  assert.deepEqual(received,[errors,[]]);
});

test('ErrorEvent has branded readonly fields and converts its dictionary once', () => {
  const {window:w}=createEnvironment(undefined,{observable:true}),error={};
  const blank=new w.ErrorEvent('error');
  assert.deepEqual([blank.message,blank.filename,blank.lineno,blank.colno,blank.error],['','',0,0,null]);
  const seen=[],init={};
  for(const [key,value] of Object.entries({colno:-1,error,filename:12,lineno:2.9,message:'boom'}))Object.defineProperty(init,key,{get(){seen.push(key);return value;}});
  const event=new w.ErrorEvent('error',init);
  assert.deepEqual(seen,['colno','error','filename','lineno','message']);
  assert.deepEqual([event.message,event.filename,event.lineno,event.colno,event.error],['boom','12',2,4294967295,error]);
  assert.equal(Object.prototype.toString.call(event),'[object ErrorEvent]');
  assert.throws(()=>{event.error=null},TypeError);
  assert.throws(()=>new w.ErrorEvent(),TypeError);
  assert.throws(()=>new w.ErrorEvent('error',{message:Symbol()}),TypeError);
  for(const key of ['message','filename','lineno','colno','error'])assert.throws(()=>Object.getOwnPropertyDescriptor(w.ErrorEvent.prototype,key).get.call({}),TypeError);
  assert.equal(new w.ErrorEvent('error',null).message,'');
});

test('window.onerror gets legacy arguments and can cancel default reporting', () => {
  const {window:w}=createEnvironment(undefined,{observable:true}),error=Error('onerror');let calls=0;
  w.onerror=function(message,filename,line,column,value){calls++;assert.equal(this,w);assert.equal(value,error);assert.equal(message,'Uncaught Error: onerror');assert.equal(filename,'');assert.equal(line,0);assert.equal(column,0);return true;};
  const first=w.onerror;w.reportError(error);assert.equal(calls,1);
  w.onerror=()=>true;assert.notEqual(w.onerror,first);w.reportError(error);assert.equal(calls,1);
  w.onerror=null;assert.equal(w.onerror,null);
  assert.throws(()=>w.reportError(),TypeError);
});

test('global reportError handles unhandled, nested, unprintable and throwing-listener errors', () => {
  const result=spawnSync(process.execPath,['--input-type=module','-e',`
    const logs=[];console.error=value=>logs.push(value);
    const {createEnvironment}=await import(${JSON.stringify(runtime)});const w=createEnvironment(undefined,{observable:true}).window;
    const raw={toString(){throw Error('toString')}};w.reportError(raw);
    const listener=e=>{e.preventDefault();w.reportError('nested');};w.addEventListener('error',listener);w.reportError('outer');w.removeEventListener('error',listener);
    w.addEventListener('error',()=>{throw Error('listener')});
    w.addEventListener('error',event=>{event.preventDefault();logs.push('continued');});w.reportError('last');
    process.stdout.write(JSON.stringify([logs[0]===raw,logs[1],logs[2],logs[3].message]));
  `],{encoding:'utf8'});
  assert.equal(result.status,0,result.stderr);assert.deepEqual(JSON.parse(result.stdout),[true,'nested','continued','listener']);
});

test('async iterator completion skips value while synchronous completion preserves value access', async () => {
  const {window:w}=createEnvironment(undefined,{observable:true});
  let asyncReads=0,syncReads=0;
  const asyncInput={[Symbol.asyncIterator](){return {next(){return Promise.resolve({done:true,get value(){asyncReads++;throw Error('value')}})}}}};
  assert.deepEqual(await w.Observable.from(asyncInput).toArray(),[]);assert.equal(asyncReads,0);
  const syncInput={[Symbol.iterator](){return {next(){return {done:true,get value(){syncReads++;throw Error('value')}}}}}};
  await assert.rejects(w.Observable.from(syncInput).toArray(),/value/);assert.equal(syncReads,1);
});

test('pre-aborted from subscriptions skip iterator protocols for sync and async inputs', () => {
  const {window:w}=createEnvironment(undefined,{observable:true}),signal=w.AbortSignal.abort();
  for(const key of [Symbol.iterator,Symbol.asyncIterator]){
    let calls=0;const input={[key](){calls++;throw Error('must not run');}};
    w.Observable.from(input).subscribe(null,{signal});assert.equal(calls,0);
  }
});

test('native external signals retain their actual private abort reason', async () => {
  const {window:w}=createEnvironment(undefined,{observable:true}),reason=Error('native'),controller=new globalThis.AbortController();
  controller.abort(reason);const signal=controller.signal;
  Object.defineProperty(signal,'reason',{get(){throw Error('guest reason')}});
  await assert.rejects(w.Observable.from([1]).first({signal}),error=>error===reason);
  let called=false;new w.Observable(s=>{called=true;assert.equal(s.active,false);assert.equal(s.signal.reason,reason);}).subscribe(null,{signal});assert.equal(called,true);
  const live=new globalThis.AbortController();let sink;
  const pending=new w.Observable(s=>{sink=s;}).last({signal:live.signal});live.abort(reason);
  await assert.rejects(pending,error=>error===reason);assert.equal(sink.signal.reason,reason);
});

test('rooted Observables weakly retain idle subscribers and reporters do not root windows', () => {
  const result=spawnSync(process.execPath,['--expose-gc','--input-type=module','-e',`
    const logs=[];console.error=error=>logs.push(error?.message??error);
    const {createEnvironment}=await import(${JSON.stringify(runtime)});
    let subscriber,windowRef;const keep=createEnvironment(undefined,{observable:true}).window;const source=new keep.Observable(s=>{subscriber=new WeakRef(s)});source.subscribe(()=>{});
    const report=(()=>{const w=createEnvironment(undefined,{observable:true}).window;windowRef=new WeakRef(w);return w.reportError;})();
    let liveSink,liveRef;const liveSource=(()=>{const w=createEnvironment(undefined,{observable:true}).window;liveRef=new WeakRef(w);return new w.Observable(s=>{liveSink=s});})();liveSource.subscribe(()=>{});
    let control;(()=>{control=new WeakRef({})})();
    for(let i=0;i<20;i++){await new Promise(r=>setImmediate(r));global.gc();}
    report('gone');liveSink.error(Error('live-observable-error'));process.stdout.write(JSON.stringify([!!subscriber.deref(),!!windowRef.deref(),!!control.deref(),!!source,!!liveRef.deref(),!!liveSource,logs]));
  `],{encoding:'utf8'});
  assert.equal(result.status,0,result.stderr);assert.deepEqual(JSON.parse(result.stdout),[false,false,false,true,false,true,['gone','live-observable-error']]);
});

// Scoped constructors own real prototypes. Defaults keep the shared interfaces.
test('EventTarget keeps actual constructor, prototype and subclass semantics', () => {
  const first=createEnvironment(undefined,{observable:true}).window,second=createEnvironment(undefined,{observable:true}).window;
  const target=new first.EventTarget();
  assert.notEqual(first.EventTarget,second.EventTarget);
  assert.equal(new first.EventTarget() instanceof second.EventTarget,false);
  assert.equal(target.constructor,first.EventTarget);
  assert.equal(first.EventTarget.prototype.constructor,first.EventTarget);
  assert.equal(Object.getPrototypeOf(target),first.EventTarget.prototype);
  assert.equal(first.document.createElement('i') instanceof first.EventTarget,true);
  class Child extends first.EventTarget {} const child=new Child();
  assert.equal(child.constructor,Child);assert.equal(child instanceof Child,true);
  assert.equal(target instanceof Child,false);assert.equal(child instanceof first.EventTarget,true);
  assert.equal(Object.create(first.EventTarget.prototype) instanceof first.EventTarget,true);
  Object.setPrototypeOf(target,null);assert.equal(target instanceof first.EventTarget,false);
});

test('pre-aborted Promise subscriptions report rejection as a global error', async () => {
  const {window:w}=createEnvironment(undefined,{observable:true}),error=Error('aborted promise'),received=[];
  w.addEventListener('error',event=>{received.push(event.error);event.preventDefault();});
  w.Observable.from(Promise.reject(error)).subscribe(null,{signal:w.AbortSignal.abort()});
  await new Promise(resolve=>setImmediate(resolve));assert.deepEqual(received,[error]);
});

test('reported trusted error events lose trust on author window redispatch', () => {
  const {window:w}=createEnvironment(undefined,{observable:true});let saved;
  w.addEventListener('error',event=>{saved=event;event.preventDefault();},{once:true});w.reportError('first');assert.equal(saved.isTrusted,true);
  w.addEventListener('error',event=>{assert.equal(event.isTrusted,false);event.preventDefault();});w.dispatchEvent(saved);
});

test('error reporting contains failing host output and hostile event mutations', () => {
  const result=spawnSync(process.execPath,['--input-type=module','-e',`
    let logs=0;console.error=()=>{logs++;throw Error('output');};
    const {createEnvironment}=await import(${JSON.stringify(runtime)});const w=createEnvironment(undefined,{observable:true}).window;
    w.reportError('first');
    w.addEventListener('error',event=>{Object.defineProperty(event,'eventPhase',{get(){return 2},set(){throw Error('mutation')}});});
    w.reportError('second');process.stdout.write(String(logs));
  `],{encoding:'utf8'});
  assert.equal(result.status,0,result.stderr);assert.equal(result.stdout,'2');
});

test('borrowed scoped when preserves its genuine creation-window error origin after adoption', () => {
  const first=createEnvironment(undefined,{observable:true,domConformance:'spec'}).window,node=first.document.createElement('i'),second=createEnvironment(undefined,{observable:true}).window;
  second.document.adoptNode(node);let ownerReads=0;Object.defineProperty(node,'ownerDocument',{get(){ownerReads++;throw Error('shadow owner')}});
  const error=Error('node'),received=[[],[]];
  for(const [index,window] of [first,second].entries())window.addEventListener('error',event=>{received[index].push(event.error);event.preventDefault();});
  assert.equal(node.when,first.EventTarget.prototype.when);
  const observable=first.EventTarget.prototype.when.call(node,'x');assert.equal(observable instanceof first.Observable,true);
  observable.subscribe(()=>{throw error});
  node.dispatchEvent(new first.Event('x'));assert.deepEqual(received,[[error],[]]);assert.equal(ownerReads,0);
  assert.throws(()=>node.ownerDocument,/shadow owner/);
});

test('when keeps method metadata and rejects prototype-only fake targets', () => {
  const {window:w}=createEnvironment(undefined,{observable:true,domConformance:'spec'}),method=w.EventTarget.prototype.when;
  assert.equal(method.name,'when');assert.equal(method.length,1);assert.equal(w.when.name,'when');assert.equal(w.when.length,1);
  assert.equal(Object.hasOwn(method,'prototype'),false);assert.throws(()=>new method('x'),TypeError);
  const fake=Object.create(w.EventTarget.prototype);assert.equal(fake instanceof w.EventTarget,true);
  assert.throws(()=>method.call(fake,'x'),TypeError);
});

test('standalone target keeps genuine reactions after its Window is collected', () => {
  const result=spawnSync(process.execPath,['--expose-gc','--input-type=module','-e',`
    const errors=[];console.error=value=>errors.push(value);
    const {createEnvironment}=await import(${JSON.stringify(runtime)});let weak;
    const target=(()=>{const w=createEnvironment(undefined,{observable:true}).window;weak=new WeakRef(w);return new w.EventTarget();})();
    let control;(()=>{control=new WeakRef({})})();
    for(let i=0;i<20;i++){await new Promise(r=>setImmediate(r));global.gc();}
    const scoped=createEnvironment(undefined,{observable:true,domConformance:'spec'}).window;
    let calls=0;
    scoped.EventTarget.prototype.when.call(target,'x').subscribe(()=>{calls++;throw 'collected-target-error'});
    target.dispatchEvent(new scoped.Event('x'));
    process.stdout.write(JSON.stringify([!!weak.deref(),!!control.deref(),calls,errors]));
  `],{encoding:'utf8'});
  assert.equal(result.status,0,result.stderr);assert.deepEqual(JSON.parse(result.stdout),[false,false,1,['collected-target-error']]);
});

test('runtime AbortSignals expose when without modifying native Node signal prototypes', async () => {
  const {window:w}=createEnvironment(undefined,{observable:true,domConformance:'spec'}),controller=new w.AbortController(),signal=controller.signal;
  const result=signal.when('abort').first();controller.abort('reason');
  const event=await result;assert.equal(event.target,signal);assert.equal(event.isTrusted,true);assert.equal(signal.reason,'reason');
  assert.deepEqual(Object.getOwnPropertyDescriptor(globalThis.AbortSignal.prototype,'when'),nativeSignalWhen);
  assert.deepEqual(Object.getOwnPropertyDescriptor(globalThis.EventTarget.prototype,'when'),nativeTargetWhen);
});

test('scoped targets and signals keep private spec-window origin after another window is created', () => {
  const first=createEnvironment(undefined,{domConformance:'spec',observable:true}).window;
  const target=new first.EventTarget(),controller=new first.AbortController();
  const second=createEnvironment(undefined,{observable:true}).window,received=[[],[]],error=Error('scope');
  for(const [index,window] of [first,second].entries())window.addEventListener('error',event=>{received[index].push(event.error);event.preventDefault();});
  const fromTarget=target.when('x'),fromSignal=controller.signal.when('abort');
  assert.equal(fromTarget instanceof first.Observable,true);assert.equal(fromSignal instanceof first.Observable,true);
  fromTarget.subscribe(()=>{throw error});fromSignal.subscribe(()=>{throw error});
  target.dispatchEvent(new first.Event('x'));controller.abort();assert.deepEqual(received,[[error,error],[]]);
  assert.equal(target.constructor,first.EventTarget);assert.equal(controller.constructor,first.AbortController);
});


test('borrowed and extracted Window.when keep real receiver semantics',()=>{
  const {window:w}=createEnvironment(undefined,{observable:true,domConformance:'spec'}),target=new w.EventTarget(),events=[];
  assert.equal(w.when,w.EventTarget.prototype.when);
  for(const fake of [{},Object.create(w.EventTarget.prototype)])assert.throws(()=>w.when.call(fake,'x'),TypeError);
  w.when.call(target,'x').subscribe(event=>events.push(event.target));
  target.dispatchEvent(new w.Event('x'));w.dispatchEvent(new w.Event('x'));assert.deepEqual(events,[target]);
  const extracted=w.when;
  for(const receiver of [null,undefined]){
    const controller=new w.AbortController();let seen;
    extracted.call(receiver,'fallback').subscribe(event=>{seen=event.target;},{signal:controller.signal});
    w.dispatchEvent(new w.Event('fallback'));assert.equal(seen,w);controller.abort();
  }
});


test('reportError keeps raw exception values and genuine nonconstructable Window receivers',()=>{
  const first=createEnvironment(undefined,{observable:true}).window,second=createEnvironment(undefined,{observable:true}).window;
  const received=[[],[]];
  for(const [index,window] of [first,second].entries())window.addEventListener('error',event=>{received[index].push(event.error);event.preventDefault();});
  const operation=first.reportError;
  assert.equal(operation.name,'reportError');assert.equal(operation.length,1);assert.equal(Object.hasOwn(operation,'prototype'),false);
  assert.throws(()=>new operation('new'),TypeError);assert.throws(()=>operation(),TypeError);
  let traps=0;const proxy=new Proxy(first,{get(){traps++;throw Error('trap')}});
  for(const fake of [{},new first.EventTarget(),Object.create(first),proxy])assert.throws(()=>operation.call(fake,'fake'),TypeError);
  assert.equal(traps,0);
  const values=[undefined,null,false,0,-0,NaN,1n,Symbol('raw'),{}];
  for(const value of values)operation.call(first,value);
  assert.equal(received[0].length,values.length);
  for(const [index,value] of values.entries())assert.equal(Object.is(received[0][index],value),true);
  assert.equal(new first.ErrorEvent('error',{error:undefined}).error,null);
  operation.call(second,'second');operation.call(null,'null');operation.call(undefined,'undefined');
  assert.deepEqual(received[1],['second']);assert.deepEqual(received[0].slice(-2),['null','undefined']);
});

test('internal Window reporters reject forged installation and preserve public constructor failures',async()=>{
  const {installErrorReporting,windowErrorReporter}=await import('../src/runtime/error-reporting.mjs');
  const {window:w}=createEnvironment(undefined,{observable:true});
  for(const fake of [{},new w.EventTarget()]){
    assert.throws(()=>installErrorReporting(fake,{}),TypeError);assert.throws(()=>windowErrorReporter(fake),TypeError);
  }
  const result=spawnSync(process.execPath,['--input-type=module','-e',`
    const logs=[];console.error=error=>logs.push(error);
    const {createEnvironment}=await import(${JSON.stringify(runtime)});const w=createEnvironment(undefined,{observable:true}).window;
    Object.defineProperty(w.ErrorEvent.prototype,'type',{set(){throw Error('constructor failure')}});
    w.reportError('original');process.stdout.write(JSON.stringify(logs));
  `],{encoding:'utf8'});
  assert.equal(result.status,0,result.stderr);assert.deepEqual(JSON.parse(result.stdout),['original']);
});
