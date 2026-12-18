import {test} from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';
import {EventTarget,isWindowEventTarget,isEventTarget,readWindowCurrentEvent,installEventExceptionReporter} from '../src/runtime/events.mjs';
const probe=readFileSync(new URL('../scripts/event-dispatch-probe.js',import.meta.url),'utf8');
const oracle=JSON.parse(readFileSync(new URL('./fixtures/event-dispatch-chrome158-v1.json',import.meta.url),'utf8'));
const normalized=value=>JSON.parse(JSON.stringify(value));
for(const mode of ['chrome-158','spec'])test(`supported event dispatch facets match pinned Chrome controls in ${mode}`,()=>{
 assert.equal(createHash('sha256').update(probe).digest('hex'),oracle.probeSha256);
 assert.equal(oracle.executableSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
 const env=createEnvironment('<!doctype html><body>',{domConformance:mode}),w=env.window;
 try {const actual=vm.runInNewContext(probe,{window:w,document:env.document,Event:w.Event,EventTarget:w.EventTarget,MouseEvent:w.MouseEvent,Error});const value=normalized(actual);for(const field of ['shadowHidden','failure','canceledTypeChange'])assert.deepEqual(value[field],oracle.result[field],field);assert.deepEqual(value.methods,[false,false,false]);assert.equal(value.inherited,false);assert.deepEqual(value.current,mode==='spec'||typeof w.Observable==='function'?oracle.result.current:[false,false,false,true]);}
 finally{env.reset();}
});
test('current event stays private, replaceable, nested and local to its Window',()=>{
 const a=createEnvironment(),b=createEnvironment(),w=a.window;
 try {
  const target=a.document.createElement('i'),outer=new w.Event('outer'),inner=new w.Event('inner');
  let replaced=false;const seen=[];
  target.addEventListener('inner',()=>{seen.push(w.event===(replaced?'replaced':inner),b.window.event===undefined);});
  target.addEventListener('outer',()=>{seen.push(w.event===(replaced?'replaced':outer));target.dispatchEvent(inner);seen.push(w.event===(replaced?'replaced':outer));});
  target.dispatchEvent(outer);assert.deepEqual(seen,[true,true,true,true]);assert.equal(w.event,undefined);
  const descriptor=Object.getOwnPropertyDescriptor(w,'event');assert.throws(()=>descriptor.get.call({}),TypeError);assert.throws(()=>descriptor.set.call({},'fake'),TypeError);assert.throws(()=>readWindowCurrentEvent({}),TypeError);
  replaced=true;seen.length=0;w.event='replaced';target.dispatchEvent(outer);assert.deepEqual(seen,[true,true,true,true]);assert.equal(w.event,'replaced');
 }finally{a.reset();b.reset();}
});
test('event constructors keep genuine scoped hooks and explicit opt-out identity',()=>{
 for(const mode of ['chrome-158','spec'])for(const observable of [undefined,false]){
  const env=createEnvironment('',{domConformance:mode,...(observable===false?{observable}:{})}),w=env.window;
  try {
   assert.equal(w.EventTarget.prototype.constructor,w.EventTarget);
   assert.equal(w.document.createElement('div') instanceof w.HTMLDivElement,true);
   assert.equal(w.document.createElement('input') instanceof w.HTMLDivElement,false);
   assert.throws(()=>new w.HTMLDivElement(),TypeError);assert.throws(()=>w.HTMLDivElement(),TypeError);
   if(mode==='chrome-158'&&observable===false)assert.equal(w.EventTarget,EventTarget);
   if(typeof w.Observable==='function')assert.notEqual(w.EventTarget,EventTarget);
   const nodeTargetPrototype=Object.getPrototypeOf(w.Node.prototype);
   assert.equal(nodeTargetPrototype,typeof w.Observable==='function'?w.EventTarget.prototype:EventTarget.prototype);
   let hits=0;const original=nodeTargetPrototype.addEventListener;
   try {nodeTargetPrototype.addEventListener=function(...args){hits++;return original.apply(this,args);};env.document.body.addEventListener('x',()=>{});assert.equal(hits,1);}
   finally{nodeTargetPrototype.addEventListener=original;}
   let traps=0;const fake=new Proxy({},{get(){traps++;throw Error('guest');}});
   for(const name of ['addEventListener','removeEventListener','dispatchEvent'])assert.throws(()=>EventTarget.prototype[name].call(fake,'x',()=>{}),TypeError);
   assert.equal(traps,0);
   class Child extends w.EventTarget{}const target=new Child();assert.ok(target instanceof Child);assert.ok(target instanceof w.EventTarget);assert.ok(isEventTarget(target));
   const port=new w.MessagePort(),channel=new w.MessageChannel();
   try{for(const value of [port,channel.port1,channel.port2]){
    assert.ok(value instanceof w.MessagePort);assert.ok(isEventTarget(value));
    const order=[];value.addEventListener('policy',()=>order.push('bubble'));value.addEventListener('policy',()=>order.push('capture'),true);
    value.dispatchEvent(new w.Event('policy'));assert.deepEqual(order,mode==='spec'?['capture','bubble']:['bubble','capture']);
    assert.equal(typeof value.when,typeof w.Observable==='function'?'function':'undefined');
   }}finally{port.close();channel.port1.close();channel.port2.close();}
  }finally{env.reset();}
 }
 assert.throws(()=>installEventExceptionReporter(()=>{}),TypeError);
});
test('listener errors report exact objects without escaping and later listeners still run',()=>{
 const env=createEnvironment(),w=env.window,t=env.document.createElement('i'),marker=Error('listener-control'),events=[];
 try {
  w.addEventListener('error',e=>{events.push([e.error,e.isTrusted,w.event===e]);e.preventDefault();});
  t.addEventListener('x',()=>{throw marker;});let after=0;t.addEventListener('x',()=>after++);
  assert.doesNotThrow(()=>t.dispatchEvent(new w.Event('x')));assert.deepEqual(events,[[marker,true,true]]);assert.equal(after,1);assert.equal(w.event,undefined);
  const raw=new EventTarget();raw.addEventListener('x',()=>{throw marker;});assert.throws(()=>raw.dispatchEvent(new w.Event('x')),e=>e===marker);
 }finally{env.reset();}
});
test('current-event visibility does not read public shadow flags or root methods',()=>{
 const env=createEnvironment(),w=env.window,node=env.document.createElement('i');env.document.body.appendChild(node);
 let hits=0,seen=false;const event=new w.Event('private-root');
 try {
  Object.defineProperty(env.document,'__isShadowRoot',{get(){hits++;throw Error('guest shadow flag');}});
  Object.defineProperty(node,'getRootNode',{get(){hits++;throw Error('guest root method');}});
  node.addEventListener(event.type,()=>{seen=w.event===event;});
  assert.doesNotThrow(()=>node.dispatchEvent(event));assert.equal(seen,true);assert.equal(hits,0);assert.equal(w.event,undefined);
 }finally{env.reset();}
});
test('borrowed event descriptors use the genuine receiver Window',()=>{
 const a=createEnvironment(),b=createEnvironment(),descriptor=Object.getOwnPropertyDescriptor(a.window,'event');
 try {
  assert.equal(descriptor.get.call(b.window),undefined);
  let value;const event=new b.window.Event('borrow');b.document.addEventListener('borrow',()=>{value=descriptor.get.call(b.window);});b.document.dispatchEvent(event);assert.equal(value,event);
  const source=readFileSync(new URL('../scripts/event-borrowed-window-probe.js',import.meta.url),'utf8');
  const control=JSON.parse(readFileSync(new URL('./fixtures/event-borrowed-window-chrome158-v1.json',import.meta.url),'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'),control.probeSha256);
  assert.equal(control.executableSha256,oracle.executableSha256);assert.deepEqual(normalized(vm.runInNewContext(source,{window:a.window,secondWindow:b.window})),control.result);
  let hits=0;const fake=new Proxy(b.window,{get(){hits++;throw Error('guest');}});assert.throws(()=>descriptor.get.call(fake),TypeError);assert.throws(()=>descriptor.set.call(fake,'fake'),TypeError);assert.equal(hits,0);
 }finally{a.reset();b.reset();}
});

test('canceled activation reads private current type after listeners',{concurrency:false},()=>{
 for(const mode of ['chrome-158','spec'])for(const kind of ['checkbox','radio']){
  const env=createEnvironment('',{domConformance:mode}),input=env.document.createElement('input');env.document.body.appendChild(input);input.type=kind;
  let hits=0;
  try {
   input.onclick=event=>{input.setAttribute('type','date');Object.defineProperty(input,'type',{get(){hits++;throw Error('guest type');}});event.preventDefault();};
   assert.doesNotThrow(()=>input.dispatchEvent(new env.window.MouseEvent('click',{cancelable:true})));assert.equal(input.checked,true);assert.equal(hits,0);
  }finally{env.reset();}
 }
});
