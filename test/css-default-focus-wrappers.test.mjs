import test from 'node:test';
import assert from 'node:assert/strict';
import {installGlobals} from '../src/environment/install.mjs';
import {createEnvironment} from '../src/runtime/index.mjs';
import {nativeCssTextRealmPrototype} from '../src/runtime/dom.mjs';

function setup(){
 const env=createEnvironment('<style>input{color:red}</style><input>',{cssBackend:'rust'});
 return{...env,input:env.document.querySelector('input'),prototype:env.window.HTMLElement.prototype};
}
test('Rust CSS remains usable after real user-event focus wrappers',async()=>{
 const {env,teardown}=installGlobals(globalThis,{cssBackend:'rust'});
 try{
  const {default:userEvent}=await import('@testing-library/user-event');
  const input=env.document.createElement('input');env.document.body.append(input);
  await userEvent.setup().type(input,'abc');
  assert.equal(input.value,'abc');
  assert.doesNotThrow(()=>env.window.getComputedStyle(input).pointerEvents);
 }finally{teardown();env.reset();}
});
test('CSS focus-wrapper certification never invokes focus, blur or symbol getters',()=>{
 const {window,input,prototype}=setup();let calls=0;
 const trap=()=>{calls++;throw Error('must not run');};
 const before=Object.getOwnPropertyDescriptors(prototype),symbol=Symbol('third-party hook');
 try{
  for(const key of ['focus','blur',symbol])Object.defineProperty(prototype,key,{configurable:true,get:trap});
  assert.equal(window.getComputedStyle(input).color,'rgb(255, 0, 0)');
  assert.equal(calls,0);
  // CSS certification does not certify the modified realm for other consumers.
  assert.equal(nativeCssTextRealmPrototype(prototype),null);
 }finally{
  Object.defineProperties(prototype,before);delete prototype[symbol];
 }
});
test('focus-wrapper allowance still rejects structural overrides without reading getters',()=>{
 for(const field of ['ownerDocument','parentNode','localName','__kids']){
  const {window,input,prototype}=setup();let calls=0;
  Object.defineProperty(prototype,field,{configurable:true,get(){calls++;throw Error('must not run');}});
  try{assert.throws(()=>window.getComputedStyle(input),/unknown|overridden|CSS/);assert.equal(calls,0);}
  finally{delete prototype[field];}
 }
});
test('focus-wrapper allowance keeps prototype ancestry and unrelated descriptors exact',()=>{
 for(const field of ['constructor','inert','extraStringField']){
  const {window,input,prototype}=setup(),original=Object.getOwnPropertyDescriptor(prototype,field);let calls=0;
  Object.defineProperty(prototype,field,{configurable:true,get(){calls++;throw Error('must not run');}});
  try{assert.throws(()=>window.getComputedStyle(input),/unknown|CSS/);assert.equal(calls,0);}
  finally{if(original)Object.defineProperty(prototype,field,original);else delete prototype[field];}
 }
 const {window,input,prototype}=setup(),parent=Object.getPrototypeOf(prototype);let calls=0;
 const unknown=new Proxy(parent,{getPrototypeOf(){calls++;throw Error('must not run');},getOwnPropertyDescriptor(){calls++;throw Error('must not run');}});
 Object.setPrototypeOf(prototype,unknown);
 try{assert.throws(()=>window.getComputedStyle(input),/unknown|CSS/);assert.equal(calls,0);}
 finally{Object.setPrototypeOf(prototype,parent);}
});

test('CSS focus allowance never certifies a modified realm for strict consumers',()=>{
 const {window,input,prototype}=setup();
 const original=Object.getOwnPropertyDescriptor(prototype,'focus');
 const canonical=nativeCssTextRealmPrototype(prototype);
 assert.notEqual(canonical,null);
 Object.defineProperty(prototype,'focus',{...original,value(){throw Error('must not run');}});
 try{
  assert.equal(nativeCssTextRealmPrototype(prototype),null);
  assert.equal(window.getComputedStyle(input).color,'rgb(255, 0, 0)');
  assert.equal(nativeCssTextRealmPrototype(prototype),null);
 }finally{Object.defineProperty(prototype,'focus',original);}
 assert.equal(nativeCssTextRealmPrototype(prototype),canonical);
});
test('CSS focus allowance applies only to HTMLElement realm prototypes',()=>{
 const {window,input}=setup(),prototype=window.Element.prototype;
 Object.defineProperty(prototype,'focus',{configurable:true,value(){throw Error('must not run');}});
 try{
  assert.equal(nativeCssTextRealmPrototype(prototype),null);
  assert.throws(()=>window.getComputedStyle(input),/unknown|CSS/);
 }finally{delete prototype.focus;}
});
