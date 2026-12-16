import test from 'node:test';import assert from 'node:assert/strict';import vm from 'node:vm';
import {createEnvironment}from'../src/runtime/index.mjs';import{installDocumentExecutionHost}from'../harness/dom-wpt/npm-document-execution-host.mjs';
const attach=env=>installDocumentExecutionHost(env,{execute:source=>vm.compileFunction(source,['document'])(env.document),compileHandler:(source,node,document,window)=>vm.compileFunction('with(window){with(document){with(this){'+source+'}}}', ['event','window','document']).bind(node,undefined,window,document)});
test('document host runs newly inserted template script once and keeps parser fragments inert',()=>{
 const env=createEnvironment('<!doctype html><body><b></b><template><script>document.querySelector("b").remove()</script></template>');
 try{
  const inert=env.document.createElement('script');inert.textContent='throw Error("should stay inert")';env.document.body.append(inert); // No embedder yet.
  const host=attach(env),fragment=env.document.querySelector('template').content.cloneNode(true);
  env.document.body.append(fragment);assert.equal(env.document.querySelector('b'),null);assert.equal(host.counts.scripts,1);
  const script=env.document.body.lastChild;script.remove();env.document.body.append(script);assert.equal(host.counts.scripts,1);
  const box=env.document.createElement('div');env.document.body.append(box);box.innerHTML='<script>throw Error("innerHTML script ran")</script>';assert.equal(host.counts.scripts,1);const parsedScript=box.firstChild;env.document.body.append(parsedScript);assert.equal(host.counts.scripts,1);
  const clone=script.cloneNode(true);env.document.body.append(clone);assert.equal(host.counts.scripts,1);
  host.dispose();
 }finally{env.reset();}
});
test('content handler scope honors Element unscopables and replacement',()=>{
 const env=createEnvironment('<!doctype html><div></div>');
 const host=installDocumentExecutionHost(env,{execute:()=>{},compileHandler:(source,node,document,window)=>{const compiled=vm.compileFunction('with(window){with(document){with(this){'+source+'}}}', ['event','window','document']);return function(event){return compiled.call(this,event,window,document);};}});
 try{const div=env.document.querySelector('div');env.window.remove='global';env.window.result=null;div.setAttribute('onclick','window.result=[remove,this.remove]');div.dispatchEvent(new env.window.Event('click'));assert.equal(env.window.result[0],'global');assert.equal(typeof env.window.result[1],'function');div.setAttribute('onclick','window.result="new"');div.dispatchEvent(new env.window.Event('click'));assert.equal(env.window.result,'new');div.removeAttribute('onclick');env.window.result='clear';div.dispatchEvent(new env.window.Event('click'));assert.equal(env.window.result,'clear');}
 finally{host.dispose();env.reset();}
});
test('ChildNode removal and unscopables stay on their actual interfaces',()=>{
 const env=createEnvironment();try{
  const {Node,Element,CharacterData,DocumentType,Document,DocumentFragment}=env.window;
  assert.equal(Object.hasOwn(Node.prototype,'remove'),false);assert.equal('remove' in env.document,false);assert.equal('remove' in env.document.createDocumentFragment(),false);
  for(const Type of [Element,CharacterData,DocumentType]){assert.equal(Object.hasOwn(Type.prototype,'remove'),true);assert.equal(Type.prototype[Symbol.unscopables].remove,true);}
  for(const Type of [Element,Document,DocumentFragment])assert.equal(Type.prototype[Symbol.unscopables].append,true);
  const descriptor=Object.getOwnPropertyDescriptor(Element.prototype,Symbol.unscopables);assert.equal(descriptor.writable,false);assert.equal(descriptor.enumerable,false);assert.equal(descriptor.configurable,true);assert.equal(Object.getPrototypeOf(descriptor.value),null);
 }finally{env.reset();}
});
