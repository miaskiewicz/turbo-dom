import {validWindowHost,CHANNEL_SOURCE,CHANNEL_PROVIDER} from './cohorts/npm-window-events.mjs';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../../src/runtime/index.mjs';
import {validRuntimeChannelProvider,captureRuntimeChannelBindings,installRuntimeChannelBindings} from './runtime-channel-provider.mjs';
const env=mode=>createEnvironment('<body>',{domConformance:mode});
test('isolated channel providers prove private ports, policy and queued delivery',async()=>{
 for(const mode of ['chrome-158','spec']) {
  const a=env(mode),b=env(mode);
  assert.equal(await validRuntimeChannelProvider(a,b),true);
  assert.equal(await validRuntimeChannelProvider(a,a),false);
  assert.equal(await validRuntimeChannelProvider(a,{...a}),false);
  assert.equal(await validRuntimeChannelProvider(a,env(mode==='spec'?'chrome-158':'spec')),false);
 }
 assert.notEqual(env('spec').window.MessageChannel,env('spec').window.MessageChannel);
});
test('provider rejects fake, host, foreign-policy and swapped public pairs',async()=>{
 const a=env('spec'),b=env('spec'),C=a.window.MessageChannel;
 for(const replacement of [class {},globalThis.MessageChannel,env('chrome-158').window.MessageChannel,
  class {constructor(){return {port1:new a.window.EventTarget(),port2:new a.window.EventTarget()}}},
  class {constructor(){const c=new C();c.port1=c.port2;return c}}]) {
  a.window.MessageChannel=replacement;
  assert.equal(await validRuntimeChannelProvider(a,b),false);
 }
 a.window.MessageChannel=C;
 assert.equal(await validRuntimeChannelProvider({...a,globalKeys:[]},b),false);
 assert.equal(await validRuntimeChannelProvider({window:{...a.window},globalKeys:a.globalKeys},b),false);
 assert.equal(await validRuntimeChannelProvider(a,b),true);
});
test('provider rejects absent, synchronous and wrong-data message delivery',async()=>{
 const a=env('spec'),b=env('spec'),P=a.window.MessagePort.prototype,original=P.postMessage;
 try {
  for(const broken of [function(){},function(data){this.__other.onmessage?.({data})},function(data){setTimeout(()=>this.__other.onmessage?.({data}),0)},function(){original.call(this,{wrong:true})},function(){throw Error('broken port')}]) {
   P.postMessage=broken;assert.equal(await validRuntimeChannelProvider(a,b),false);
  }
 } finally {P.postMessage=original;}
 assert.equal(await validRuntimeChannelProvider(a,b),true);
});

test('public port setters cannot stamp relabeled EventTargets as private ports',async()=>{
 for(const mode of ['chrome-158','spec']) {
  const a=env(mode),b=env(mode),P=a.window.MessageChannel.prototype;
  try {
   for(const name of ['port1','port2'])Object.defineProperty(P,name,{configurable:true,set(){
    const fake=new a.window.EventTarget();Object.setPrototypeOf(fake,a.window.MessagePort.prototype);
    Object.defineProperty(this,name,{value:fake,writable:true,configurable:true});
   }});
   assert.equal(await validRuntimeChannelProvider(a,b),false);
  } finally {delete P.port1;delete P.port2;}
  assert.equal(await validRuntimeChannelProvider(a,b),true);
 }
});

test('manual callbacks cannot fake a genuine in-flight message dispatch',async()=>{
 for(const mode of ['chrome-158','spec'])for(const kind of ['plain','fresh','stale','different']) {
  const a=env(mode),b=env(mode),P=a.window.MessagePort.prototype,original=P.postMessage;
  try {
   P.postMessage=function(data){const other=this.__other;setTimeout(()=>{
    if(kind==='different') {
     const first=new a.window.Event('message');first.data=data;other.onmessage?.(first);
     const next=new a.window.Event('message');next.data=data;other.dispatchEvent(next);return;
    }
    let event;
    if(kind==='plain')event={data,target:other,currentTarget:other};
    else {
     event=new a.window.Event('old-proof');
     if(kind==='stale')other.dispatchEvent(event);
     event.type='message';event.data=data;event.currentTarget=other;
     event.composedPath=()=>[other];Object.defineProperty(event,'target',{value:other});
    }
    other.onmessage?.(event);
    for(const row of other.__listeners?.get('message')||[])row.callback.call(other,event);
   },0)};
   assert.equal(await validRuntimeChannelProvider(a,b),false,mode+':'+kind);
  } finally {P.postMessage=original;}
  assert.equal(await validRuntimeChannelProvider(a,b),true);
 }
});

test('provider pins trusted port and EventTarget methods before behavioral proof',async()=>{
 for(const mode of ['chrome-158','spec']) {
  const a=env(mode),b=env(mode),P=a.window.MessagePort.prototype,original=P.postMessage;
  try {
   P.postMessage=function(data){const other=this.__other;setTimeout(()=>{
    const event=new a.window.Event('message');event.data=data;other.onmessage?.(event);event.type='outside-proof';
    other.addEventListener('outside-proof',()=>{event.type='message';for(const row of other.__listeners?.get('message')||[])row.callback.call(other,event)},{once:true});
    other.dispatchEvent(event);
   },0)};
   assert.equal(await validRuntimeChannelProvider(a,b),false);
  } finally {P.postMessage=original;}
  for(const name of ['addEventListener','removeEventListener','dispatchEvent']) {
   const target=Object.getPrototypeOf(P),method=target[name];
   try {target[name]=function(...args){return method.apply(this,args)};assert.equal(await validRuntimeChannelProvider(a,b),false,name);}
   finally {target[name]=method;}
   try {Object.defineProperty(P,name,{value:method,configurable:true});assert.equal(await validRuntimeChannelProvider(a,b),false,name+' shadow');}
   finally {delete P[name];}
  }
  const C=a.window.MessageChannel;
  try {a.window.MessageChannel=class {constructor(){const c=new C();c.port1.postMessage=original;return c}};assert.equal(await validRuntimeChannelProvider(a,b),false);}
  finally {a.window.MessageChannel=C;}
  assert.equal(await validRuntimeChannelProvider(a,b),true);
 }
});

test('provider rejects sampled-good fake constructors and relabeled MessagePort globals',async()=>{
 for(const mode of ['chrome-158','spec']) {
  const a=env(mode),b=env(mode),C=a.window.MessageChannel,P=a.window.MessagePort;
  let calls=0;
  try {
   a.window.MessageChannel=class {constructor(){return calls++===0 ? new C() : {port1:{},port2:{}}}};
   assert.equal(await validRuntimeChannelProvider(a,b),false);assert.equal(calls,0);
   a.window.MessageChannel=C;
   a.window.MessagePort=function FakePort(){};a.window.MessagePort.prototype=P.prototype;
   assert.equal(await validRuntimeChannelProvider(a,b),false);
  } finally {a.window.MessageChannel=C;a.window.MessagePort=P;}
  assert.equal(await validRuntimeChannelProvider(a,b),true);
 }
});

test('provider rejects a genuine port constructor with a conditional fake superclass',async()=>{
 for(const mode of ['chrome-158','spec']) {
  const a=env(mode),b=env(mode),P=a.window.MessagePort,original=Object.getPrototypeOf(P);
  let calls=0;
  try {
   Object.setPrototypeOf(P,function(){return ++calls<=4 ? Reflect.construct(original,[],new.target) : Object.create(new.target.prototype)});
   assert.equal(await validRuntimeChannelProvider(a,b),false);assert.equal(calls,0);
  } finally {Object.setPrototypeOf(P,original);}
  assert.equal(await validRuntimeChannelProvider(a,b),true);
 }
});

test('scoped channel proof rejects borrowed genuine roots and metadata-only aliases',async()=>{
 for(const mode of ['chrome-158','spec']) {
  const a=env(mode),b=env(mode),other=env(mode),saved={EventTarget:a.window.EventTarget,MessagePort:a.window.MessagePort,MessageChannel:a.window.MessageChannel};
  if(typeof a.window.Observable!=='function')continue;
  try {
   for(const name of Object.keys(saved))a.window[name]=other.window[name];
   assert.equal(await validRuntimeChannelProvider(a,b),false);
  } finally {for(const [name,value] of Object.entries(saved))a.window[name]=value;}
  assert.equal(await validRuntimeChannelProvider(a,b),true);
 }
});

test('scoped channel proof rejects foreign private ports after genuine prototype reparenting',async()=>{
 for(const mode of ['chrome-158','spec']){
  const a=env(mode),b=env(mode),other=env(mode),P=other.window.MessagePort,oldParent=Object.getPrototypeOf(P),oldPrototypeParent=Object.getPrototypeOf(P.prototype),savedPort=a.window.MessagePort,savedChannel=a.window.MessageChannel;
  if(typeof a.window.Observable!=='function')continue;
  try{a.window.MessagePort=P;a.window.MessageChannel=other.window.MessageChannel;Object.setPrototypeOf(P,a.window.EventTarget);Object.setPrototypeOf(P.prototype,a.window.EventTarget.prototype);assert.equal(await validRuntimeChannelProvider(a,b),false);}
  finally{a.window.MessagePort=savedPort;a.window.MessageChannel=savedChannel;Object.setPrototypeOf(P,oldParent);Object.setPrototypeOf(P.prototype,oldPrototypeParent);}
  assert.equal(await validRuntimeChannelProvider(a,b),true);
 }
});

test('channel execution uses the same canonical data bindings as its proof',async()=>{
 for(const mode of ['chrome-158','spec']){
  const a=env(mode),b=env(mode),C=a.window.MessageChannel;
  let reads=0;
  Object.defineProperty(a.window,'MessageChannel',{configurable:true,get(){reads++;return reads===1?class Fake{}:C;}});
  assert.equal(captureRuntimeChannelBindings(a),null);
  assert.equal(await validRuntimeChannelProvider(a,b),false);
  assert.equal(reads,0);
  Object.defineProperty(a.window,'MessageChannel',{value:C,writable:true,configurable:true});
  const bindings=captureRuntimeChannelBindings(a),sandbox={};
  assert.equal(installRuntimeChannelBindings(bindings,sandbox),true);
  assert.equal(await validRuntimeChannelProvider(a,b,bindings,sandbox),true);
  sandbox.MessageChannel=class Fake{};
  assert.equal(await validRuntimeChannelProvider(a,b,bindings,sandbox),false);
  assert.equal(installRuntimeChannelBindings({...bindings},sandbox),false);
  assert.equal(installRuntimeChannelBindings(bindings,sandbox),true);
  a.window.MessageChannel=class Fake{};
  assert.equal(installRuntimeChannelBindings(bindings,{}),false);
  assert.equal(await validRuntimeChannelProvider(a,b,bindings,sandbox),false);
  a.window.MessageChannel=C;
  const pending=validRuntimeChannelProvider(a,b,bindings,sandbox);
  sandbox.MessageChannel=class LateFake{};
  assert.equal(await pending,false);
 }
});

test('channel consumer rejects the historical unpinned binding receipt',()=>{
 const row={file:CHANNEL_SOURCE,windowHost:{model:'split-vm-global-real-window',messageChannelProvider:'npm-runtime-message-channel'}};
 assert.equal(validWindowHost('npm',row),false);
 row.windowHost.messageChannelProvider=CHANNEL_PROVIDER;
 assert.equal(validWindowHost('npm',row),true);
});
