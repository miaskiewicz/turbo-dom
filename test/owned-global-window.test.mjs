import test from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
const root=new URL('../',import.meta.url);
function child(source) {
  const run=spawnSync(process.execPath,['--input-type=module','-e',source],{cwd:root,encoding:'utf8',timeout:10000});
  assert.equal(run.status,0,run.stderr||run.stdout);
  return JSON.parse(run.stdout);
}
const imports=`import assert from 'node:assert/strict';
import {createEnvironment} from './src/runtime/index.mjs';
import {withOwnedGlobalWindow} from './src/runtime/owned-global-window.mjs';
import {EventTarget as RawTarget,isWindowEventTarget,eventCreationWindow,ownEventRealmGlobal,originalEventTargetOperations} from './src/runtime/events.mjs';
function sameDescriptors(expected){const actual=Object.getOwnPropertyDescriptors(globalThis);assert.deepEqual(Reflect.ownKeys(actual),Reflect.ownKeys(expected));for(const key of Reflect.ownKeys(expected)){assert.deepEqual(Reflect.ownKeys(actual[key]),Reflect.ownKeys(expected[key]));for(const field of Reflect.ownKeys(expected[key]))assert.equal(Object.is(actual[key][field],expected[key][field]),true,String(key)+'.'+field);}}`;
for(const mode of ['chrome-158','spec'])test('owned global has real Window and unchanged Node prototypes: '+mode,()=>{
  const result=child(imports+`
const before=Object.getOwnPropertyDescriptors(globalThis),prototype=Object.getPrototypeOf(globalThis);
const originalTarget=RawTarget,originalMethod=RawTarget.prototype.addEventListener;
const lease=withOwnedGlobalWindow(()=>createEnvironment('<!doctype html><body><i></i>',{domConformance:${JSON.stringify(mode)}}));
const {environment:env}=lease,w=env.window;
assert.equal(w,globalThis);assert.equal(Function('return this')(),w);assert.equal(w.document.defaultView,w);
assert.equal(Object.getPrototypeOf(w),Window.prototype);assert.equal(Object.getPrototypeOf(Window.prototype),RawTarget.prototype);
assert.equal(EventTarget,originalTarget);assert.equal(EventTarget.prototype.constructor,EventTarget);
assert.equal(Object.getPrototypeOf(Node.prototype),RawTarget.prototype);assert.equal(w.addEventListener,originalMethod);
assert.deepEqual(originalEventTargetOperations(),{__proto__:null,add:w.addEventListener,remove:w.removeEventListener,dispatch:w.dispatchEvent});
assert.equal(w.removeEventListener,RawTarget.prototype.removeEventListener);assert.equal(w.dispatchEvent,RawTarget.prototype.dispatchEvent);
w.name='owned-name';assert.equal(w.name,'owned-name');
assert.equal(w instanceof Window,true);assert.throws(()=>new Window,TypeError);
let count=0,current;const marker=new Event('owned'),target=new EventTarget;
assert.equal(eventCreationWindow(target),w);
target.addEventListener('owned',{get handleEvent(){current=w.event;return ()=>count++}});target.dispatchEvent(marker);
assert.equal(current,marker);assert.equal(count,1);assert.equal(w.event,undefined);
let seen;w.addEventListener.call(null,'nullish',function(event){seen=[this,event.currentTarget,event.composedPath().at(-1)]});
document.body.dispatchEvent(new Event('nullish',{bubbles:true}));assert.deepEqual(seen,[w,w,w]);
let custom;w.addEventListener.call(document.body,'custom',function(){custom=this});document.body.dispatchEvent(new Event('custom'));assert.equal(custom,document.body);
let patch=0;RawTarget.prototype.addEventListener=function(...args){patch++;return Reflect.apply(originalMethod,this,args)};
document.body.addEventListener('prototype-hook',()=>{});RawTarget.prototype.addEventListener=originalMethod;assert.equal(patch,1);
assert.throws(()=>createEnvironment('<!doctype html>',{domConformance:${JSON.stringify(mode==='spec'?'chrome-158':'spec')}}),TypeError);
assert.throws(()=>withOwnedGlobalWindow(()=>{}),TypeError);assert.throws(()=>ownEventRealmGlobal(w,env.document),TypeError);
const documentRef=env.document;globalThis.__ownedAdded=1;lease.close();lease.close();
assert.equal(isWindowEventTarget(w),false);assert.equal(eventCreationWindow(target),undefined);assert.equal(documentRef.defaultView,null);
assert.equal(Object.getPrototypeOf(globalThis),prototype);sameDescriptors(before);
assert.throws(()=>createEnvironment(),TypeError);assert.throws(()=>withOwnedGlobalWindow(()=>{}),TypeError);
console.log(JSON.stringify({ok:true}));`);
  assert.deepEqual(result,{ok:true});
});
test('ordinary Window graph cannot become an owned global',()=>{
  assert.deepEqual(child(imports+`
const chrome=createEnvironment('<!doctype html>',{domConformance:'chrome-158'}),spec=createEnvironment('<!doctype html>',{domConformance:'spec'});
assert.throws(()=>withOwnedGlobalWindow(()=>createEnvironment()),TypeError);
assert.notEqual(chrome.window,globalThis);assert.notEqual(spec.window,globalThis);
assert.equal(eventCreationWindow(new chrome.window.EventTarget),chrome.window.Observable?chrome.window:undefined);
assert.equal(eventCreationWindow(new spec.window.EventTarget),spec.window);
assert.equal(isWindowEventTarget(globalThis),false);console.log(JSON.stringify({ok:true}));`),{ok:true});
});
test('owned Window setup errors restore state and reserve the isolate',()=>{
  for(const kind of ['wrong-result','nested-create','blocked-property'])assert.deepEqual(child(imports+`
const before=Object.getOwnPropertyDescriptors(globalThis),prototype=Object.getPrototypeOf(globalThis);
${kind==='blocked-property'?"Object.defineProperty(globalThis,'document',{value:1,configurable:false});":''}
let ref;
assert.throws(()=>withOwnedGlobalWindow(()=>{ref=createEnvironment();${kind==='wrong-result'?'return {};':kind==='nested-create'?'createEnvironment();return ref;':'return ref;'}}),TypeError);
assert.equal(isWindowEventTarget(globalThis),false);assert.equal(Object.getPrototypeOf(globalThis),prototype);
${kind!=='blocked-property'?'sameDescriptors(before);':"assert.equal(globalThis.document,1);"}
assert.throws(()=>createEnvironment(),TypeError);console.log(JSON.stringify({ok:true}));`),{ok:true});
});
test('owned Window cleanup uses captured descriptors and intrinsics',()=>{
  assert.deepEqual(child(imports+`
const before=Object.getOwnPropertyDescriptors(globalThis),prototype=Object.getPrototypeOf(globalThis),define=Object.defineProperty;
const lease=withOwnedGlobalWindow(()=>createEnvironment());let hooks=0;
for(const key of ['get','set','value','writable'])define(Object.prototype,key,{__proto__:null,configurable:true,get(){hooks++;throw Error('guest descriptor')}});
globalThis.TypeError=function(){hooks++;throw Error('guest TypeError')};globalThis.__ownedAdded=1;
try{lease.close()}finally{for(const key of ['get','set','value','writable'])delete Object.prototype[key];}
assert.equal(hooks,0);assert.equal(isWindowEventTarget(globalThis),false);assert.equal(Object.getPrototypeOf(globalThis),prototype);
sameDescriptors(before);console.log(JSON.stringify({ok:true}));`),{ok:true});
});
test('irreversible author changes fail cleanup closed',()=>{
  assert.deepEqual(child(imports+`
const NativeTypeError=TypeError,lease=withOwnedGlobalWindow(()=>createEnvironment()),doc=document;
Object.defineProperty(globalThis,'__ownedBlocked',{value:1,configurable:false});
Object.defineProperty(globalThis,'TypeError',{value:function fake(){},configurable:false});
Object.defineProperty(doc,'defaultView',{value:globalThis,configurable:false});Object.preventExtensions(globalThis);
assert.throws(()=>lease.close(),NativeTypeError);assert.equal(isWindowEventTarget(globalThis),false);
assert.throws(()=>createEnvironment(),NativeTypeError);console.log(JSON.stringify({ok:true}));`),{ok:true});
});

test('owned Window rolls back an error after private registration',()=>{
  assert.deepEqual(child(imports+`
const before=Object.getOwnPropertyDescriptors(globalThis),prototype=Object.getPrototypeOf(globalThis);
const define=Object.defineProperty,marker=new Error('setup sentinel');let registered=false;
Object.defineProperty=function(target,key,descriptor){if(key==='onerror'){registered=isWindowEventTarget(globalThis);throw marker;}return define(target,key,descriptor)};
try{assert.throws(()=>withOwnedGlobalWindow(()=>createEnvironment()),error=>error===marker)}finally{Object.defineProperty=define;}
assert.equal(registered,true);assert.equal(isWindowEventTarget(globalThis),false);assert.equal(Object.getPrototypeOf(globalThis),prototype);sameDescriptors(before);
assert.throws(()=>createEnvironment(),TypeError);console.log(JSON.stringify({ok:true}));`),{ok:true});
});
test('owned Window rejects invalid and reentered factory requests',()=>{
  assert.deepEqual(child(imports+`
assert.throws(()=>withOwnedGlobalWindow(null),TypeError);
assert.throws(()=>withOwnedGlobalWindow(()=>({})),TypeError);
assert.throws(()=>withOwnedGlobalWindow(()=>withOwnedGlobalWindow(()=>({}))),TypeError);
assert.throws(()=>withOwnedGlobalWindow(()=>createEnvironment({toString(){return createEnvironment()}})),TypeError);
assert.throws(()=>ownEventRealmGlobal({},{}),TypeError);
const lease=withOwnedGlobalWindow(()=>createEnvironment());lease.close();console.log(JSON.stringify({ok:true}));`),{ok:true});
});
