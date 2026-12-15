import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';
const read=path=>readFileSync(new URL('../'+path,import.meta.url));
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const oracle=JSON.parse(read('test/fixtures/dom-conformance-scope-chrome158.json'));
const probe=(0,eval)(read(oracle.probe.path).toString());

test('scope control has the pinned browser, collector, and exact probe identity',()=>{
  const pin=JSON.parse(read('scripts/agent/chrome-oracle-pin.json'));
  assert.equal(oracle.chromeVersion,pin.version);assert.equal(oracle.chromeExecutableSha256,pin.executable_sha256);
  assert.equal(sha(read(oracle.collector.path)),oracle.collector.sha256);assert.equal(sha(read(oracle.probe.path)),oracle.probe.sha256);
});
test('Window, signals, static factories and MessagePort use their own environment policy',()=>{
  for(const mode of ['chrome-158','spec']){
    const env=createEnvironment('<body>',{domConformance:mode}),other=createEnvironment('<body>',{domConformance:mode});
    const result=probe(env.window,other.document);
    assert.deepEqual(result.template,oracle.surface.template);
    assert.deepEqual(result.orders,mode==='spec' ? oracle.surface.orders.map(([name])=>[name,['capturing','bubbling']]) : oracle.surface.orders);
  }
});
test('materialized and lazy nested template adoption uses target policy and retains creation origin',()=>{
  for(const shared of [false,true])for(const fromSpec of [false,true]){
    const a=createEnvironment('<body>',{domConformance:fromSpec?'spec':'chrome-158'});
    const b=createEnvironment(shared?'<body>':'<body><b></b>',{domConformance:fromSpec?'chrome-158':'spec'});
    const template=a.document.createElement('template');template.innerHTML='<i>old</i><template><b>nested</b></template>';
    const content=template.content,old=content.ownerDocument,nested=content.querySelector('template').content;
    b.document.adoptNode(template);
    assert.equal(content.ownerDocument===old,false);assert.equal(content.ownerDocument===b.document,false);
    assert.equal(nested.ownerDocument,content.ownerDocument);
    const check=doc=>fromSpec?assert.throws(()=>doc.createProcessingInstruction('\ufffd',''),{name:'InvalidCharacterError'}):assert.equal(doc.createProcessingInstruction('\ufffd','').target,'\ufffd');
    check(content.ownerDocument);check(nested.ownerDocument);
    content.append('new');assert.equal(content.lastChild instanceof a.window.Text,true);assert.equal(content.lastChild.ownerDocument,content.ownerDocument);
    const lazy=a.document.createElement('template');b.document.adoptNode(lazy);check(lazy.content.ownerDocument);
  }
});
test('HTML and XHTML parser templates inherit policy before eager inflation',()=>{
  for(const mode of ['chrome-158','spec'])for(const [type,source] of [['text/html','<template><i/></template>'],['application/xhtml+xml','<html xmlns="http://www.w3.org/1999/xhtml"><body><template><i/></template></body></html>']]){
    const env=createEnvironment('<body>',{domConformance:mode}),doc=new env.window.DOMParser().parseFromString(source,type);
    const template=doc.querySelector('template'),inert=template.content.ownerDocument;
    assert.equal(template.content.firstChild.ownerDocument,inert);
    if(mode==='spec')assert.equal(inert.createProcessingInstruction('\ufffd','').target,'\ufffd');else assert.throws(()=>inert.createProcessingInstruction('\ufffd',''),{name:'InvalidCharacterError'});
  }
});
test('spec target stop flags clear across dispatch and signal factories keep isolated descriptors',()=>{
  const spec=createEnvironment('<body>',{domConformance:'spec'}).window,chrome=createEnvironment().window;
  for(const target of [spec,new spec.EventTarget(),new spec.AbortController().signal,spec.AbortSignal.any([]),new spec.MessagePort()]){
    const order=[],event=new spec.Event('repeat');
    target.addEventListener('repeat',()=>order.push('bubble'));
    target.addEventListener('repeat',event=>{order.push('capture');event.stopImmediatePropagation();},{capture:true,once:true});
    target.dispatchEvent(event);target.dispatchEvent(event);assert.deepEqual(order,['capture','bubble']);
  }
  for(const name of ['abort','timeout','any'])assert.equal(Object.getOwnPropertyDescriptor(spec.AbortSignal,name).value,spec.AbortSignal[name]);
  for(const name of ['AbortSignal','AbortController'])assert.deepEqual(Reflect.ownKeys(spec[name].prototype),Reflect.ownKeys(chrome[name].prototype));
  Object.freeze(spec.EventTarget);Object.freeze(spec.AbortSignal);Object.freeze(spec.AbortController);
  assert.equal(Object.isFrozen(chrome.EventTarget),false);assert.equal(new spec.AbortController().signal instanceof spec.EventTarget,true);
  assert.equal(Object.isFrozen(chrome.AbortSignal),false);assert.equal(Object.isFrozen(chrome.AbortController),false);
  assert.equal(new spec.AbortController().signal instanceof spec.AbortSignal,true);
  assert.equal(spec.AbortSignal.abort().constructor,spec.AbortSignal);
  assert.throws(()=>new spec.AbortSignal(),TypeError);
  assert.equal(spec.AbortSignal.name,'AbortSignal');assert.equal(spec.AbortController.name,'AbortController');
});
test('spec signal binding bypasses guest controller getters and keeps native Request cancellation',()=>{
  const {window}=createEnvironment('<body>',{domConformance:'spec'}),proto=window.AbortController.prototype;
  const base=Object.getPrototypeOf(proto),descriptor=Object.getOwnPropertyDescriptor(base,'signal');let calls=0;
  Object.defineProperty(proto,'signal',{configurable:true,get(){calls++;throw new Error('guest signal getter');}});
  const controller=new window.AbortController(),signal=Reflect.apply(descriptor.get,controller,[]);delete proto.signal;
  assert.equal(calls,0);
  const reason={},request=new Request('https://example.test/',{signal});controller.abort(reason);
  assert.equal(request.signal.aborted,true);assert.equal(request.signal.reason,reason);
});
