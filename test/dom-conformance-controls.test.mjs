import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import {createEnvironment} from '../src/runtime/index.mjs';
const oracle=JSON.parse(readFileSync(new URL('../harness/dom-wpt/oracles/attr-prefix-chrome-158.json',import.meta.url),'utf8'));
const source=readFileSync(new URL('../crates/turbo-dom-browser-env/src/attr_prefix_chrome_probe.js',import.meta.url),'utf8');
const keys=[...source.matchAll(/([A-Za-z]+):JSON\.parse\(JSON\.stringify\(/g)];
const facets=['order','lifecycle','methods','old','observer','adoptAfter','collision','priority','namespaceOnly','cssPriority','priorityObserver'];
for(const key of facets)test(`attribute ${key} matches pinned Chrome surface`,()=>{
 const index=keys.findIndex(match=>match[1]===key),start=keys[index].index+key.length+1,end=index+1<keys.length ? keys[index+1].index-1 : source.lastIndexOf('})');
 const {document,window}=createEnvironment(), value=runInNewContext(source.slice(start,end),{document,MutationObserver:window.MutationObserver,XMLSerializer:window.XMLSerializer,DOMParser:window.DOMParser});
 assert.deepEqual(JSON.parse(JSON.stringify(value)),oracle.surface[key]);
});
test('spec attributes use tree-order lookup and replace slot prefix independently',()=>{
 const {document}=createEnvironment(undefined,{domConformance:'spec'}), element=document.createElement('x');
 element.setAttributeNS('urn:a','p:x','namespaced');const plain=document.createAttribute('p:x');plain.value='plain';element.setAttributeNode(plain);
 assert.equal(element.attributes.length,2);assert.equal(element.getAttribute('p:x'),'namespaced');assert.equal(element.getAttributeNode('p:x').namespaceURI,'urn:a');
 element.setAttribute('p:x','changed');assert.equal(element.getAttributeNS('urn:a','x'),'changed');element.removeAttribute('p:x');assert.equal(element.getAttribute('p:x'),'plain');
 const fresh=document.createElement('x');fresh.setAttributeNS('urn:a','p:x','old');const replacement=document.createAttributeNS('urn:a','q:x');replacement.value='new';const old=fresh.setAttributeNodeNS(replacement);
 assert.equal(old.name,'p:x');assert.equal(fresh.getAttribute('p:x'),null);assert.equal(fresh.getAttribute('q:x'),'new');assert.equal(replacement.name,'q:x');
});
test('attribute mode remains private and inherited by document factories',()=>{
 assert.throws(()=>createEnvironment(undefined,{domConformance:'unknown'}),TypeError);
 const {document}=createEnvironment(undefined,{domConformance:'spec'});
 for(const doc of [document.cloneNode(),document.implementation.createHTMLDocument(''),document.implementation.createDocument(null,'root')]) {
  const element=doc.createElement('x');element.setAttributeNS('urn:a','p:x','first');const plain=doc.createAttribute('p:x');plain.value='second';element.setAttributeNode(plain);
  assert.equal(element.getAttribute('p:x'),'first');
 }
});

test('foreign attribute selector case matches the complete pinned Chrome surface',()=>{
 const fixture=JSON.parse(readFileSync(new URL('../harness/dom-wpt/oracles/svg-selector-case-chrome-158.json',import.meta.url),'utf8'));
 const probe=readFileSync(new URL('../crates/turbo-dom-browser-env/src/svg_selector_case_probe.js',import.meta.url),'utf8');
 const {document,window}=createEnvironment(), value=runInNewContext(probe,{document,DOMParser:window.DOMParser,getComputedStyle:window.getComputedStyle});
 assert.deepEqual(JSON.parse(JSON.stringify(value)),fixture.surface);
});
test('spec foreign selector names remain exact through document adoption',()=>{
 const {document}=createEnvironment(undefined,{domConformance:'spec'}), element=document.createElementNS('http://www.w3.org/2000/svg','svg');element.setAttribute('viewBox','Upper');
 assert.equal(element.matches('[viewBox="Upper"]'),true);assert.equal(element.matches('[viewbox]'),false);assert.equal(element.matches('[*|viewbox]'),false);
 const other=createEnvironment().document;other.body.append(other.adoptNode(element));assert.equal(element.matches('[viewbox="Upper"]'),true);document.body.append(document.adoptNode(element));assert.equal(element.matches('[viewbox]'),false);
});

test('qualified lookup metadata matches the pin in HTML and XML documents', () => {
  const key='htmlXmlPriority', index=keys.findIndex(match=>match[1]===key), start=keys[index].index+key.length+1, end=keys[index+1].index-1;
  const {document,window}=createEnvironment(), value=runInNewContext(source.slice(start,end),{document,DOMParser:window.DOMParser});
  // The XMLSerializer namespace-fixup gap is outside the registered attribute controls.
  assert.deepEqual(JSON.parse(JSON.stringify(value)).map(row=>row.slice(0,-1)),oracle.surface[key].map(row=>row.slice(0,-1)));
});

test('Attr attachment reads private metadata and policy', () => {
  const chrome=createEnvironment().document, spec=createEnvironment(undefined,{domConformance:'spec'}).document;
  spec.__domConformance='chrome-158';
  const owner=spec.createElement('x');owner.setAttributeNS('urn:a','p:x','old');
  Object.defineProperty(owner,'ownerDocument',{value:chrome});
  const incoming=spec.createAttributeNS('urn:a','q:x');incoming.value='new';
  let calls=0;
  for(const name of ['name','localName','namespaceURI','ownerElement','value'])Object.defineProperty(incoming,name,{get(){calls++;throw new Error('guest Attr getter');}});
  owner.setAttributeNode(incoming);
  assert.equal(owner.getAttribute('p:x'),null);assert.equal(owner.getAttribute('q:x'),'new');assert.equal(calls,0);
});

test('Attr attachment ignores accessor metadata on diagnostic copies', () => {
  const {document}=createEnvironment(), owner=document.createElement('x');owner.setAttributeNS('urn:a','p:x','old');
  const attr=owner.getAttributeNodeNS('urn:a','x'), row=owner.__attrs[0];owner.removeAttributeNode(attr);
  let calls=0;Object.defineProperty(row,'prefix',{get(){calls++;return 'p';},set(){calls++;}});
  const target=document.createElement('y');target.setAttributeNode(attr);assert.equal(target.getAttribute('p:x'),'old');assert.equal(calls,0);
});

test('cold private Attr metadata and missing namespace ignore guest getters',()=>{
  const {document}=createEnvironment(),owner=document.createElement('x');owner.setAttributeNS('urn:a','p:x','old');
  const replacement=document.createAttributeNS('urn:a','q:x');replacement.value='new';let calls=0;
  Object.defineProperty(owner.__attrs[0],'prefix',{get(){calls++;return 'p';},configurable:true});
  owner.setAttributeNodeNS(replacement);assert.equal(owner.getAttribute('p:x'),'new');assert.equal(calls,0);
  const plain=document.createElement('x');plain.setAttribute('a','value');
  const prior=Object.getOwnPropertyDescriptor(Object.prototype,'namespace');
  Object.defineProperty(Object.prototype,'namespace',{configurable:true,get(){calls++;throw new Error('inherited namespace');}});
  try {assert.equal(plain.getAttribute('a'),'value');assert.equal(plain.getAttributeNode('a').namespaceURI,null);assert.equal(calls,0);}
  finally {if(prior)Object.defineProperty(Object.prototype,'namespace',prior);else delete Object.prototype.namespace;}
});
test('diagnostic non-string fields cannot change cold Attr metadata',()=>{
  const {document}=createEnvironment();
  for(const [key,value,name]of[['namespace',{},'x'],['prefix',0,'x'],['name',undefined,'p:undefined']]){
    const owner=document.createElement('x');owner.setAttribute('x','old');const row=owner.__attrs[0];
    if(key==='name')row.prefix='p';row[key]=value;
    const attr=owner.getAttributeNode('x');assert.equal(attr.name,'x');assert.equal(attr.namespaceURI,null);assert.equal(attr.value,'old');if(name!=='x')assert.equal(owner.getAttributeNode(name),null);
  }
});
