import {test}from'node:test';
import assert from'node:assert/strict';
import {createEnvironment}from'../../src/runtime/index.mjs';
import {nodeClassListObserver,NODE_CLASSLIST_OBSERVER_ORDER}from'./node-classlist-observer.mjs';
async function actual(mode,action){const env=createEnvironment(undefined,{domConformance:mode}),saved=[];try{
 for(const[key,value]of Object.entries({document:env.document,window:env.window,self:env.window,MutationObserver:env.window.MutationObserver,queueMicrotask:env.window.queueMicrotask})){
  saved.push([key,Object.getOwnPropertyDescriptor(globalThis,key)]);Object.defineProperty(globalThis,key,{value,writable:true,configurable:true});
 }
 return await action(env);
}finally{for(const[key,descriptor]of saved){if(descriptor)Object.defineProperty(globalThis,key,descriptor);else delete globalThis[key]}env.reset()}}
for(const mode of ['chrome','spec'])test(`classList provider control observes real Node jobs in ${mode}`,()=>actual(mode,async env=>{
 let callbacks=0;const proof=await nodeClassListObserver(env,globalThis,()=>{callbacks++});assert.equal(callbacks,1);assert.deepEqual(proof.order,NODE_CLASSLIST_OBSERVER_ORDER);assert.equal(proof.recordArrayRealm,'node-main');
}));
test('provider aliases and synchronous fake queues reject',()=>actual('chrome',async env=>{
 const old=globalThis.MutationObserver;globalThis.MutationObserver=class{};await assert.rejects(nodeClassListObserver(env,globalThis),/bindings changed/);globalThis.MutationObserver=old;
 const queue=env.window.queueMicrotask;try{globalThis.queueMicrotask=env.window.queueMicrotask=fn=>fn();await assert.rejects(nodeClassListObserver(env,globalThis),/delivery changed/)}finally{globalThis.queueMicrotask=env.window.queueMicrotask=queue}
}));
