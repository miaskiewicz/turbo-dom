import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {createEnvironment,getObservableSupport} from '../src/runtime/index.mjs';
const options=[{parser:'native'},{parser:'native',observable:false},{parser:'wasm'}];
if(getObservableSupport().available)options.push({parser:'wasm',observable:true});
for(const domConformance of ['chrome-158','spec'])for(const mode of options)test(`global inventory keeps non-enumerable fragment constructor ${domConformance} ${JSON.stringify(mode)}`,()=>{
 const env=createEnvironment('',{...mode,domConformance}),w=env.window;
 try{
  assert.equal(typeof w.DocumentFragment,'function');
  assert.equal(Object.getOwnPropertyDescriptor(w,'DocumentFragment').enumerable,false);
  assert.equal(Object.keys(w).includes('DocumentFragment'),false);
  assert.equal(env.globalKeys.filter(name=>name==='DocumentFragment').length,1);
  const sandbox={};for(const name of env.globalKeys)if(typeof name==='string')sandbox[name]=w[name];
  const context=vm.createContext(sandbox),fragment=vm.runInContext('new DocumentFragment()',context);
  assert.equal(fragment.ownerDocument,env.document);assert.equal(fragment instanceof w.DocumentFragment,true);
  assert.equal(typeof fragment.when,typeof w.Observable==='function'?'function':'undefined');
  const children=fragment.children;assert.equal(children,fragment.children);assert.equal(children.length,0);
  const element=env.document.createElement('i');fragment.append(element);assert.equal(fragment.children,children);assert.equal(children[0],element);
  assert.equal(fragment.cloneNode(true).firstChild.localName,'i');
  class FragmentSubclass extends w.DocumentFragment {}
  const subclass=new FragmentSubclass();
  assert.equal(subclass.ownerDocument,env.document);
  assert.equal(subclass instanceof FragmentSubclass,true);
  assert.equal(subclass instanceof w.DocumentFragment,true);
  assert.equal(Object.getPrototypeOf(subclass),FragmentSubclass.prototype);
  subclass.append(env.document.createElement('span'));
  assert.equal(subclass.firstChild.ownerDocument,env.document);
 }finally{env.reset();}
});
