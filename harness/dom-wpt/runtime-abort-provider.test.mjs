import { test } from 'node:test';
import assert from 'node:assert/strict';
import { validRuntimeAbortProvider } from './runtime-abort-provider.mjs';
import { AbortController, AbortSignal } from '../../src/runtime/abort.mjs';
import { Event, EventTarget } from '../../src/runtime/events.mjs';
const provider = { AbortController, AbortSignal, Event, DOMException: globalThis.DOMException };
test('provider proof accepts real runtime algorithms', () => assert.equal(validRuntimeAbortProvider(provider), true));
test('provider proof rejects host, fake and broken delivery', () => {
  assert.equal(validRuntimeAbortProvider(globalThis), false);
  assert.equal(validRuntimeAbortProvider({...provider, AbortController:class {}}), false);
  assert.equal(validRuntimeAbortProvider({...provider, Event:class {}}), false);
  assert.equal(validRuntimeAbortProvider({...provider, AbortSignal:class extends AbortSignal {}}), false);
});

import {createEnvironment} from '../../src/runtime/index.mjs';
test('provider proof accepts isolated genuine Windows in both modes',()=>{
 const chrome=createEnvironment('<body>'),spec=createEnvironment('<body>',{domConformance:'spec'}),other=createEnvironment('<body>',{domConformance:'spec'});
 assert.notEqual(spec.window.AbortController,other.window.AbortController);
 for(const env of [chrome,spec,other,spec,chrome])assert.equal(validRuntimeAbortProvider(env.window),true);
 assert.equal(provider.AbortController,AbortController);assert.equal(provider.AbortSignal,AbortSignal);
});
test('scoped proof rejects raw, host, fake and broken algorithm substitutions',()=>{
 const env=createEnvironment('<body>',{domConformance:'spec'}),w=env.window,C=w.AbortController,S=w.AbortSignal;
 for(const [name,value] of [['AbortController',AbortController],['AbortSignal',AbortSignal],['AbortController',globalThis.AbortController],['AbortSignal',globalThis.AbortSignal],['AbortController',class {}],['AbortSignal',class extends S {}]]) {
  const original=w[name];w[name]=value;assert.equal(validRuntimeAbortProvider(w),false,name);w[name]=original;
 }
 assert.equal(validRuntimeAbortProvider(w),true);
 const abort=C.prototype.abort;C.prototype.abort=function(){};assert.equal(validRuntimeAbortProvider(w),false);C.prototype.abort=abort;
 const any=S.any;S.any=()=>Object.create(S.prototype);assert.equal(validRuntimeAbortProvider(w),false);S.any=any;
 S.any=signals=>S.abort('wrong reason');assert.equal(validRuntimeAbortProvider(w),false);S.any=any;
 const oldEvent=w.Event;w.Event=class {};assert.equal(validRuntimeAbortProvider(w),false);w.Event=oldEvent;
 assert.equal(validRuntimeAbortProvider(w),true);
});

test('provider proof rejects broken abort removal ordering and native cancellation',()=>{
 const env=createEnvironment('<body>',{domConformance:'spec'}),w=env.window;
 const add=EventTarget.prototype.addEventListener;
 try {
  EventTarget.prototype.addEventListener=function(type,callback){return add.call(this,type,callback,false)};
  assert.equal(validRuntimeAbortProvider(w),false,'listener removal must precede abort listeners');
 } finally {EventTarget.prototype.addEventListener=add;}
 const abort=globalThis.AbortController.prototype.abort;
 try {
  globalThis.AbortController.prototype.abort=function(){};
  assert.equal(validRuntimeAbortProvider(w),false,'runtime flags cannot substitute for native Request cancellation');
 } finally {globalThis.AbortController.prototype.abort=abort;}
 assert.equal(validRuntimeAbortProvider(w),true);
 assert.equal(validRuntimeAbortProvider({...provider,AbortController:w.AbortController,AbortSignal:w.AbortSignal}),false,'scoped constructors need a genuine Window owner');
});

test('provider proof rejects an immediately aborted timeout substitute',()=>{
 const env=createEnvironment('<body>',{domConformance:'spec'}),S=env.window.AbortSignal,timeout=S.timeout;
 try {S.timeout=()=>S.abort('wrong immediate timeout');assert.equal(validRuntimeAbortProvider(env.window),false);}
 finally {S.timeout=timeout;}
 assert.equal(validRuntimeAbortProvider(env.window),true);
});
test('real scoped timers start pending then abort native Request with the exact TimeoutError',async()=>{
 const nativeAborted=Object.getOwnPropertyDescriptor(globalThis.AbortSignal.prototype,'aborted').get;
 const nativeReason=Object.getOwnPropertyDescriptor(globalThis.AbortSignal.prototype,'reason').get;
 const runtimeAborted=Object.getOwnPropertyDescriptor(AbortSignal.prototype,'aborted').get;
 const runtimeReason=Object.getOwnPropertyDescriptor(AbortSignal.prototype,'reason').get;
 for(const mode of ['chrome-158','spec']) {
  const env=createEnvironment('<body>',{domConformance:mode}),signal=env.window.AbortSignal.timeout(0),request=new Request('http://wpt.test/provider-timeout',{signal});
  assert.equal(runtimeAborted.call(signal),false);assert.equal(nativeAborted.call(signal),false);
  assert.equal(runtimeReason.call(signal),undefined);assert.equal(nativeReason.call(signal),undefined);
  await new Promise((resolve,reject)=>{
   const deadline=setTimeout(()=>reject(Error('real timeout did not fire')),2000);
   signal.addEventListener('abort',()=>{
    clearTimeout(deadline);
    try {
     const reason=runtimeReason.call(signal);
     assert.equal(runtimeAborted.call(signal),true);assert.equal(nativeAborted.call(signal),true);
     assert.ok(reason instanceof DOMException);assert.equal(reason.name,'TimeoutError');
     assert.equal(nativeReason.call(signal),reason);assert.equal(request.signal.aborted,true);assert.equal(request.signal.reason,reason);resolve();
    } catch(error){reject(error);}
   },{once:true});
  });
 }
});
