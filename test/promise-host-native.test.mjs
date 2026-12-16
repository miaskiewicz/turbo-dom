import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import vm from 'node:vm';
import {AsyncLocalStorage} from 'node:async_hooks';
import {promiseHost} from '../src/runtime/promise-host.mjs';
const host=promiseHost(),plan=JSON.parse(readFileSync(new URL('../native-promise/inventory.json',import.meta.url)));
const native={skip:host.available?false:`Native reaction unavailable: ${host.reason}`};

test('required native Promise probe matches the pinned runtime and actual runner target',()=>{
  if(process.env.TURBO_DOM_PROMISE_HOST_REQUIRED==='1'){
    assert.equal(host.available,true,JSON.stringify(host));
    assert.equal(process.versions.modules,plan.nodeAbi);assert.equal(process.versions.node,plan.nodeVersion);assert.equal(process.versions.v8,plan.v8Version);assert.equal(process.config.variables.v8_enable_pointer_compression,plan.pointerCompression);assert.equal(process.config.variables.v8_enable_sandbox,plan.sandbox);
  }
  if(!host.available)return;
  assert.equal(host.backend,'public-v8-promise-then');
  if(process.env.TURBO_DOM_PROMISE_HOST_EXPECTED_TARGET)assert.equal(host.target,process.env.TURBO_DOM_PROMISE_HOST_EXPECTED_TARGET);
});

test('native attachment ignores sealed Promise constructor, species and then accessors',native,async()=>{
  const reads=[];
  for(const field of ['constructor','species']){
    const value={field},promise=Promise.resolve(value);
    Object.defineProperty(promise,'then',{get(){reads.push('then');throw Error('then')}});
    Object.defineProperty(promise,'constructor',field==='constructor'?{get(){reads.push(field);throw Error(field)}}:{value:{get [Symbol.species](){reads.push(field);throw Error(field)}}});
    Object.freeze(promise);
    assert.equal(await new Promise((resolve,reject)=>{host.react(promise,resolve,reject);}),value);
  }
  assert.deepEqual(reads,[]);
});

test('native attachment accepts actual foreign promises and rejects fake brands without traps',native,async()=>{
  const context=vm.createContext({}),promise=vm.runInContext(`Object.defineProperty(Promise.resolve({foreign:true}),'constructor',{get(){throw Error('constructor')}})`,context);
  const value=await new Promise((resolve,reject)=>{host.react(promise,resolve,reject);});
  assert.equal(Object.getPrototypeOf(value),vm.runInContext('Object.prototype',context));
  let traps=0;const proxy=new Proxy(Promise.resolve(),{get(){traps++;throw Error('trap')}});
  for(const fake of [{then(){}},Object.create(Promise.prototype),proxy])assert.throws(()=>host.react(fake,()=>{},()=>{}),TypeError);
  assert.equal(traps,0);
});

test('native reactions preserve rejection identity and asynchronous registration order',native,async()=>{
  const reason=Error('native'),seen=[];let resolve;
  const pending=new Promise(done=>{resolve=done;});
  const derived=host.react(pending,value=>{seen.push(value);return 'derived';},()=>assert.fail('rejected'));
  resolve('reaction');queueMicrotask(()=>seen.push('queued'));assert.deepEqual(seen,[]);
  assert.equal(await derived,'derived');assert.deepEqual(seen,['reaction','queued']);
  const rejected=host.react(Promise.reject(reason),()=>assert.fail('fulfilled'),error=>{assert.equal(error,reason);return 'handled';});
  assert.equal(await rejected,'handled');
});

test('native callbacks retain actual AsyncLocalStorage registration context',native,async()=>{
  const context=new AsyncLocalStorage();
  const result=context.run({request:'registered'},()=>host.react(Promise.resolve(1),()=>context.getStore(),()=>assert.fail('rejected')));
  assert.deepEqual(await result,{request:'registered'});assert.equal(context.getStore(),undefined);
});
