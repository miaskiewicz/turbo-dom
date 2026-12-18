import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createEnvironment} from '../src/runtime/index.mjs';

test('Window interface deletion is local and reassignment is an expando',()=>{
  const expected=JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-window-interface-delete/window-interface-chrome.json',import.meta.url),'utf8')).result;
  const first=createEnvironment(), second=createEnvironment(), w=first.window, child=second.window;
  try {
    const rows=['Event','Node','DocumentFragment','NodeList'].map(name=>{
      const before=Object.getOwnPropertyDescriptor(w,name), value=w[name], enumerable=Object.keys(w).includes(name), deleted=delete w[name];
      const after=[name in w,w[name]===undefined,Object.hasOwn(w,name),Object.keys(w).includes(name),child[name]!==undefined];
      w[name]=123;const reassigned=[w[name],Object.hasOwn(w,name),Object.keys(w).includes(name)];
      delete w[name];Object.defineProperty(w,name,{value,configurable:true,writable:true,enumerable:false});
      return [name,[before.configurable,before.enumerable,before.writable],enumerable,deleted,after,reassigned];
    });
    assert.deepEqual(rows,expected);
    Object.defineProperty(w,'Event',{value:7,configurable:false});
    assert.equal(Reflect.deleteProperty(w,'Event'),false);assert.equal(w.Event,7);
  } finally {first.reset();second.reset();}
});

test('deleted globals do not call replaced Set methods',()=>{
  const env=createEnvironment(),w=env.window,has=Set.prototype.has,add=Set.prototype.add;let calls=0;
  try {
    Set.prototype.has=Set.prototype.add=function(){calls++;throw Error('guest')};
    assert.equal(delete w.Node,true);assert.equal(w.Node,undefined);assert.equal('Node' in w,false);
    assert.equal(Object.getOwnPropertyDescriptor(w,'Node'),undefined);assert.equal(calls,0);
  } finally {Set.prototype.has=has;Set.prototype.add=add;env.reset();}
});

test('DocumentFragment descriptors keep their flags on writes and definitions',()=>{
 const expected=JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-window-interface-delete/window-fragment-descriptor-chrome.json',import.meta.url),'utf8')).result;
 const rows=[];
 for(const op of ['assign','define','lock']) {
  const env=createEnvironment(),w=env.window;
  try {
   if(op==='assign') w.DocumentFragment=3;
   else if(op==='define') Object.defineProperty(w,'DocumentFragment',{value:4});
   else Object.defineProperty(w,'DocumentFragment',{writable:false});
   const d=Object.getOwnPropertyDescriptor(w,'DocumentFragment');
   rows.push([op,typeof d.value==='function'?'function':d.value,d.writable,d.enumerable,d.configurable]);
  } finally {env.reset();}
 }
 assert.deepEqual(rows,expected);
});

test('Window remains extensible and fixed interface descriptors obey proxy invariants',()=>{
 const expected=JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-window-interface-delete/window-interface-invariants-chrome.json',import.meta.url),'utf8')).result;
 const rows=[];
 for(const op of ['preventExtensions','seal','freeze']) {
  const env=createEnvironment();try {try {Object[op](env.window);rows.push([op,'ok']);}catch(error){rows.push([op,error.name]);}} finally {env.reset();}
 }
 const env=createEnvironment(),w=env.window;
 try {
  rows.push(['reflect',Reflect.preventExtensions(w)]);
  Object.defineProperty(w,'DocumentFragment',{configurable:false});
  const d=Object.getOwnPropertyDescriptor(w,'DocumentFragment');
  rows.push(['fixed',d.enumerable,d.configurable,Reflect.deleteProperty(w,'DocumentFragment')]);
  const before=typeof w.toString,deleted=delete w.toString,after=typeof w.toString;
  rows.push(['inherited',before,deleted,after]);
  assert.deepEqual(rows,expected);
  const other=createEnvironment();try {
   assert.equal(Reflect.defineProperty(other.window,'DocumentFragment',{configurable:false}),true);
   assert.equal(Object.getOwnPropertyDescriptor(other.window,'DocumentFragment').enumerable,false);
   assert.equal(Reflect.deleteProperty(other.window,'DocumentFragment'),false);
  } finally {other.reset();}
 } finally {env.reset();}
});
