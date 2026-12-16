import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {spawnSync} from 'node:child_process';
import {installGlobals} from '../src/environment/install.mjs';
import {createEnvironment} from '../src/runtime/index.mjs';
import {bindInstalledWindowReporter} from '../src/runtime/error-reporting.mjs';

function observe(window) {
  const errors=[];
  window.addEventListener('error',event=>{assert.equal(event.target,window);assert.equal(event.isTrusted,true);errors.push(event.error);event.preventDefault();});
  return errors;
}

test('reported engine errors carry real source positions',{skip:typeof Error.isError!=='function'},()=>{
  const env=createEnvironment(),events=[];
  env.window.addEventListener('error',event=>{events.push(event);event.preventDefault();});
  try{
    const error=new Error('authored source');
    env.window.reportError(error);
    assert.equal(events[0].error,error);
    assert.match(events[0].filename,/error-reporting-installed\.test\.mjs$/);
    assert.ok(events[0].lineno>0);assert.ok(events[0].colno>0);
  }finally{env.reset();}
});

test('error source inspection never invokes guest stack accessors or proxy traps',()=>{
  const env=createEnvironment(),events=[];
  env.window.addEventListener('error',event=>{events.push(event);event.preventDefault();});
  try{
    const error=new Error('authored source');
    let reads=0;
    Object.defineProperty(error,'stack',{get(){reads++;throw Error('guest stack');}});
    env.window.reportError(error);
    assert.equal(reads,0);assert.equal(events[0].lineno,0);assert.equal(events[0].colno,0);
    const proxy=new Proxy(error,{getOwnPropertyDescriptor(){reads++;throw Error('guest descriptor');}});
    env.window.reportError(proxy);assert.equal(reads,0);assert.equal(events[1].error,proxy);assert.equal(events[1].lineno,0);
  }finally{env.reset();}
});

test('default installed reportError maps its exact target and rejects forged receivers',()=>{
  const target={},session=installGlobals(target),errors=observe(session.window),operation=target.reportError;
  try{
    assert.equal(target.window,target);assert.equal(target.document.defaultView,target);
    assert.equal(operation.name,'reportError');assert.equal(operation.length,1);assert.equal(Object.hasOwn(operation,'prototype'),false);
    target.reportError(undefined);target.window.reportError('window');operation('bare');operation.call(null,'null');
    assert.deepEqual(errors,[undefined,'window','bare','null']);
    let traps=0;const proxy=new Proxy(target,{get(){traps++;throw Error('trap')}});
    for(const fake of [{window:target},Object.create(target),proxy])assert.throws(()=>operation.call(fake,'fake'),TypeError);
    assert.equal(traps,0);assert.throws(()=>new operation('new'),TypeError);assert.equal(errors.length,4);
  }finally{session.teardown();}
  assert.deepEqual(Reflect.ownKeys(target),[]);assert.equal(Object.hasOwn(target,'reportError'),false);assert.throws(()=>operation.call(target,'removed'),TypeError);
});

test('installed reporter nesting, cross-borrowing and repeated teardown restore exact descriptors',()=>{
  const target={},original=()=>{},descriptor={value:original,writable:false,enumerable:false,configurable:true};
  Object.defineProperty(target,'reportError',descriptor);
  const first=installGlobals(target),one=observe(first.window),old=target.reportError;
  const second=installGlobals(target),two=observe(second.window);
  old.call(target,'second');assert.deepEqual(two,['second']);assert.deepEqual(one,[]);
  second.teardown();target.reportError('first');assert.deepEqual(one,['first']);
  first.teardown();assert.deepEqual(Object.getOwnPropertyDescriptor(target,'reportError'),descriptor);
  assert.throws(()=>old.call(target,'removed'),TypeError);
  const third=installGlobals(target),three=observe(third.window);
  try{first.teardown();assert.equal(target.window,target);old.call(target,'third');assert.deepEqual(three,['third']);}
  finally{third.teardown();}
  assert.deepEqual(Object.getOwnPropertyDescriptor(target,'reportError'),descriptor);
});

test('genuine contextified sandbox and actual VM global get exact installed receiver mappings',()=>{
  for(const actual of [false,true]){
    const sandbox=vm.createContext({}),global=vm.runInContext('this',sandbox),target=actual?global:sandbox;
    const intrinsic=vm.runInContext('TypeError',sandbox),session=installGlobals(target),errors=observe(session.window),operation=target.reportError;
    try{
      assert.equal(vm.runInContext('window===globalThis',sandbox),true);
      vm.runInContext("reportError('bare'); window.reportError(undefined); globalThis.reportError('global'); reportError.call(globalThis,'explicit');",sandbox);
      assert.deepEqual(errors,['bare',undefined,'global','explicit']);assert.equal(vm.runInContext('TypeError',sandbox),intrinsic);
      assert.notEqual(intrinsic,TypeError);assert.throws(()=>operation.call(vm.runInContext('({})',sandbox),'fake'),TypeError);
    }finally{session.teardown();}
    assert.throws(()=>operation.call(target,'removed'),TypeError);assert.throws(()=>operation.call(global,'removed'),TypeError);
  }
});

test('private installed receiver stack skips released entries without admitting fake source windows',()=>{
  const first=createEnvironment().window,second=createEnvironment().window,target={},one=observe(first),two=observe(second);
  for(const source of [{},target])assert.throws(()=>bindInstalledWindowReporter(source,target),TypeError);
  for(const receiver of [null,1,()=>{}])assert.throws(()=>bindInstalledWindowReporter(first,receiver),TypeError);
  const releaseOne=bindInstalledWindowReporter(first,target),releaseTwo=bindInstalledWindowReporter(second,target);
  releaseOne();first.reportError.call(target,'two');assert.deepEqual(two,['two']);assert.deepEqual(one,[]);
  releaseTwo();releaseOne();assert.throws(()=>first.reportError.call(target,'removed'),TypeError);
});

test('failed global installation never admits its partial target as a Window receiver',()=>{
  const target={};Object.defineProperty(target,'__turboDom',{value:'locked',configurable:false});
  assert.throws(()=>installGlobals(target),TypeError);
  assert.throws(()=>target.reportError.call(target,'partial'),TypeError);
});


test('teardown aliases and held reporter operations do not root their backing Window',()=>{
  const installer=new URL('../src/environment/install.mjs',import.meta.url).href;
  const result=spawnSync(process.execPath,['--expose-gc','--input-type=module','-e',`
    const logs=[];console.error=error=>logs.push(error);
    const {installGlobals}=await import(${JSON.stringify(installer)});const target={};let operation,windowRef;
    (()=>{const session=installGlobals(target);windowRef=new WeakRef(session.window);operation=target.reportError;session.teardown();})();
    let control;(()=>{control=new WeakRef({})})();
    for(let i=0;i<20;i++){await new Promise(resolve=>setImmediate(resolve));global.gc();}
    let removed=false;try{operation.call(target,'removed')}catch(error){removed=error.name==='TypeError'}
    operation('gone');process.stdout.write(JSON.stringify({retained:!!windowRef.deref(),control:!!control.deref(),removed,logs}));
  `],{encoding:'utf8'});
  assert.equal(result.status,0,result.stderr);assert.deepEqual(JSON.parse(result.stdout),{retained:false,control:false,removed:true,logs:['gone']});
});


test('VM global discovery does not drain queued guest jobs before DOM installation',()=>{
  let resolve;const pending=new Promise(done=>{resolve=done;}),timeline=[];
  const sandbox=vm.createContext({pending,timeline},{microtaskMode:'afterEvaluate'});
  vm.runInContext("pending.then(()=>timeline.push(typeof document))",sandbox);
  resolve();
  const session=installGlobals(sandbox);
  try{
    assert.deepEqual(timeline,[]);
    vm.runInContext('void 0',sandbox);
    assert.deepEqual(timeline,['object']);
    const errors=observe(session.window);
    vm.runInContext("globalThis.reportError('after install')",sandbox);
    assert.deepEqual(errors,['after install']);
  }finally{session.teardown();}
});

test('VM receiver discovery ignores guest global getters and disabled guest code generation',()=>{
  const stats={reads:0},sandbox=vm.createContext({stats},{codeGeneration:{strings:false,wasm:false},microtaskMode:'afterEvaluate'});
  const define=vm.compileFunction("for(const name of ['window','globalThis'])Object.defineProperty(this,name,{configurable:true,get(){stats.reads++;throw Error('guest global getter')}})",[],{parsingContext:sandbox});
  define();
  const original=Object.getOwnPropertyDescriptor(sandbox,'window'),session=installGlobals(sandbox),errors=observe(session.window);
  try{
    const report=vm.compileFunction("reportError.call(this,undefined)",[],{parsingContext:sandbox});report();
    assert.deepEqual(errors,[undefined]);assert.equal(stats.reads,0);
  }finally{session.teardown();}
  assert.deepEqual(Object.getOwnPropertyDescriptor(sandbox,'window'),original);assert.equal(stats.reads,0);
});
