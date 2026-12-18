import {test}from'node:test';
import assert from'node:assert/strict';
import{readFileSync}from'node:fs';
import{createHash}from'node:crypto';
import{runInNewContext}from'node:vm';
import{createEnvironment}from'../src/runtime/index.mjs';
import * as runtime from'../src/runtime/index.mjs';
import{createDefaultCssCapture}from'../src/runtime/css-default-capture.mjs';
import{loadNativeCss}from'./opt-in-helpers/native.mjs';
const xmlns='http://www.w3.org/2000/xmlns/',xml='http://www.w3.org/XML/1998/namespace';
const names=[['dir','HTMLDirectoryElement'],['font','HTMLFontElement'],['frame','HTMLFrameElement'],['frameset','HTMLFrameSetElement'],['param','HTMLParamElement'],['unknown','HTMLUnknownElement']];
const source=readFileSync(new URL('../scripts/legacy-clone-node-probe.js',import.meta.url),'utf8'),probe=runInNewContext(source),control=JSON.parse(readFileSync(new URL('./fixtures/legacy-clone-node-chrome158-v1.json',import.meta.url)));
for(const mode of ['chrome-158','spec']){
 test(`real legacy constructors and clone surface match Chrome158 in ${mode}`,()=>{
  assert.equal(control.probeSha256,createHash('sha256').update(source).digest('hex'));assert.equal(control.browser,'158.0.8127.88');
  const a=createEnvironment(undefined,{domConformance:mode}),b=createEnvironment(undefined,{domConformance:mode});
  assert.deepEqual(JSON.parse(JSON.stringify(probe(a.window,b.window))),control.result);
 });
 test(`clone internals ignore owned and parsed guest metadata in ${mode}`,()=>{
  for(const parsed of [false,true]){
   const {document,window}=createEnvironment(parsed?'<font><unknown></unknown></font>':undefined,{domConformance:mode}),font=parsed?document.querySelector('font'):document.createElement('font');
   if(!parsed)font.append(document.createElement('unknown'));
   const child=font.firstChild;let calls=0;
   for(const node of [font,child])for(const key of ['localName','__ns','namespaceURI','ownerDocument','__prefix','__clone','__children','nodeType'])Object.defineProperty(node,key,{configurable:true,get(){calls++;throw Error(key);}});
   const copy=window.Node.prototype.cloneNode.call(font,true);
   assert.equal(Object.getPrototypeOf(copy),window.HTMLFontElement.prototype);assert.equal(Object.getPrototypeOf(copy.firstChild),window.HTMLUnknownElement.prototype);assert.equal(calls,0);
   const imported=document.importNode(font,true);assert.equal(Object.getPrototypeOf(imported.firstChild),window.HTMLUnknownElement.prototype);assert.equal(calls,0);
  }
 });
 test(`legacy factory identity survives adoption, globals and lazy access in ${mode}`,()=>{
  const a=createEnvironment('<font><unknown></unknown></font>',{domConformance:mode}),b=createEnvironment(undefined,{domConformance:mode}),font=a.document.querySelector('font'),Type=a.window.HTMLFontElement;
  const child=font.firstChild,prototype=Object.create(a.window.HTMLElement.prototype);Object.setPrototypeOf(child,prototype);assert.equal(font.childNodes[0],child);assert.equal(Object.getPrototypeOf(child),prototype);
  b.document.adoptNode(font);assert.equal(Object.getPrototypeOf(font),Type.prototype);
  let calls=0;a.window.HTMLFontElement=new Proxy(function(){},{get(){calls++;throw Error('global constructor');}});
  const clone=font.cloneNode(true);assert.equal(Object.getPrototypeOf(clone),Type.prototype);assert.equal(clone.ownerDocument,b.document);assert.equal(Object.getPrototypeOf(clone.firstChild),a.window.HTMLUnknownElement.prototype);assert.equal(calls,0);
  assert.equal(Object.getPrototypeOf(b.document.importNode(font)),b.window.HTMLFontElement.prototype);
 });
 test(`forged legacy receivers and proxies cannot enter clone state in ${mode}`,()=>{
  const {document,window}=createEnvironment(undefined,{domConformance:mode});let traps=0;
  const proxy=new Proxy(document.createElement('font'),{get(){traps++;throw Error('trap');},getPrototypeOf(){traps++;throw Error('trap');}});
  for(const receiver of [proxy,{},...names.map(([,name])=>Object.create(window[name].prototype))])assert.throws(()=>Reflect.apply(window.Node.prototype.cloneNode,receiver,[]),TypeError);
  assert.equal(traps,0);
  const host=document.createElement('div'),shadow=host.attachShadow({mode:'open'});assert.throws(()=>shadow.cloneNode(),{name:'NotSupportedError'});
 });
 test(`all parser paths retain foreign reserved attribute namespaces in ${mode}`,()=>{
  const markup='<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="urn:xlink" xml:lang="en"><use xlink:href="#x"/></svg><math><mi xml:lang="en">x</mi></math>';
  const {document}=createEnvironment(markup,{domConformance:mode});
  const holder=document.createElement('div');holder.innerHTML=markup;
  for(const svg of [document.querySelector('svg'),holder.firstElementChild])for(const node of [svg,svg.cloneNode(true)]){
   assert.equal(node.getAttributeNodeNS(xmlns,'xmlns').value,'http://www.w3.org/2000/svg');assert.equal(node.getAttributeNodeNS(xmlns,'xlink').value,'urn:xlink');assert.equal(node.getAttributeNodeNS(xml,'lang').value,'en');assert.equal(node.firstChild.getAttributeNodeNS('http://www.w3.org/1999/xlink','href').value,'#x');
  }
  assert.equal(document.querySelector('mi').cloneNode().getAttributeNodeNS(xml,'lang').value,'en');
  const plain=document.createElement('div');plain.innerHTML='<i xmlns="plain" xmlns:xlink="raw" xml:lang="raw"></i>';
  for(const attr of plain.firstChild.attributes)assert.equal(attr.namespaceURI,null);
 });
}
test('new native legacy prototypes are trusted only with genuine engine backing',()=>{
 const {document,window}=createEnvironment('<dir></dir><font></font><param>'),capture=createDefaultCssCapture(),policy=JSON.parse(loadNativeCss().cssRuntimePolicyV1()).snapshot;
 for(const [tag]of names){document.body.append(document.createElement(tag));assert.doesNotThrow(()=>capture.capture(document,policy));}
 const text=document.createTextNode('text');document.body.append(text);Object.setPrototypeOf(text,window.HTMLFontElement.prototype);assert.throws(()=>capture.capture(document,policy),/node kind mismatch/);document.body.removeChild(text);
 Object.defineProperty(window.HTMLFontElement.prototype,'guest',{value:1,configurable:true});assert.throws(()=>capture.capture(document,policy),/unknown native prototype/);delete window.HTMLFontElement.prototype.guest;
});

test('canonical internal legacy exports also reject public construction',()=>{for(const [,name]of names)assert.throws(()=>new runtime[name](),TypeError);});
test('native clone class selection does not call replaced string or regex helpers',()=>{
 const {document,window}=createEnvironment(),source=document.createElement('x-legacy-unknown'),oldIndex=String.prototype.indexOf,oldExec=RegExp.prototype.exec;let calls=0,copy;
 try{String.prototype.indexOf=function(){calls++;throw Error('indexOf')};RegExp.prototype.exec=function(){calls++;throw Error('exec')};copy=window.Node.prototype.cloneNode.call(source,true);}
 finally{String.prototype.indexOf=oldIndex;RegExp.prototype.exec=oldExec;}
 assert.equal(calls,0);assert.equal(copy.localName,'x-legacy-unknown');assert.notEqual(copy,source);
});

for(const mode of ['chrome-158','spec'])test(`prefixed clones do not invoke prototype storage setters in ${mode}`,()=>{
 const {document,window}=createEnvironment(undefined,{domConformance:mode});
 const nodes=[document.createElementNS('http://www.w3.org/1999/xhtml','p:font'),document.createElementNS('http://www.w3.org/2000/svg','s:g'),document.createElementNS('urn:test','u:item')];
 const previous=Object.getOwnPropertyDescriptor(window.Element.prototype,'__prefix');let calls=0;
 Object.defineProperty(window.Element.prototype,'__prefix',{__proto__:null,configurable:true,set(){calls++;throw Error('guest prefix setter');}});
 try{
  for(const node of nodes)for(const copy of [node.cloneNode(true),document.importNode(node,true)]) {
   assert.equal(copy.prefix,node.prefix);assert.equal(copy.namespaceURI,node.namespaceURI);
   assert.deepEqual(Object.getOwnPropertyDescriptor(copy,'__prefix'),{value:node.prefix,writable:true,enumerable:true,configurable:true});
  }
 }finally{if(previous)Object.defineProperty(window.Element.prototype,'__prefix',previous);else delete window.Element.prototype.__prefix;}
 assert.equal(calls,0);
});
test('canonical legacy exports use genuine private brands without weakening window identity',()=>{
 const a=createEnvironment(),b=createEnvironment();let traps=0;
 for(const [tag,name]of names){
  const node=a.document.createElement(tag),other=b.document.createElement(tag),proxy=new Proxy(node,{getPrototypeOf(){traps++;throw Error('prototype')}});
  assert.ok(node instanceof runtime[name]);assert.ok(other instanceof runtime[name]);assert.ok(node instanceof a.window[name]);assert.equal(node instanceof b.window[name],false);
  assert.equal(Object.create(a.window[name].prototype) instanceof runtime[name],false);assert.equal(proxy instanceof runtime[name],false);
  class Derived extends runtime[name] {}assert.ok(Object.create(Derived.prototype) instanceof Derived);assert.equal(Object.create(Derived.prototype) instanceof runtime[name],false);
 }
 assert.equal(traps,0);
});
test('prefix and descriptor getter poison matches fresh pinned Chrome control',()=>{
 const probe=readFileSync(new URL('../scripts/legacy-clone-prefix-probe.js',import.meta.url),'utf8'),control=JSON.parse(readFileSync(new URL('./fixtures/legacy-clone-prefix-chrome158-v1.json',import.meta.url)));
 assert.equal(createHash('sha256').update(probe).digest('hex'),control.probeSha256);
 for(const mode of ['chrome-158','spec']){
  const {window}=createEnvironment(undefined,{domConformance:mode});
  const actual=new Function('globalThis','return '+probe)(window);assert.deepEqual(actual,control.result);
 }
});
