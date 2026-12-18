import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';
import {Element,readPrivateElementAttributes,readPrivateTreeParent,privateBaseChildren,readPrivateElementPlainAttribute} from '../src/runtime/dom.mjs';

test('public attribute projections cannot change engine rows or Attr identity', () => {
  const {document} = createEnvironment('<body><div id="safe" data-x="old"></div></body>');
  const element=document.body.firstElementChild, attr=element.getAttributeNode('data-x');
  element.__attrs[0].value='fake'; element.__attrs[1].value='fake'; element.__attrs.length=0;
  assert.equal(element.id,'safe'); assert.equal(attr.value,'old');
  const rows=readPrivateElementAttributes(element); assert.throws(()=>{rows[1].value='fake';},TypeError); assert.throws(()=>{rows.length=0;},TypeError);
  assert.equal(element.getAttributeNode('data-x'),attr);
  element.setAttribute('data-x','new');
  assert.equal(attr.value,'new'); assert.equal(attr.ownerElement,element); assert.equal(rows[1].value,'old'); assert.notEqual(readPrivateElementAttributes(element),rows);
});

test('attribute mutation and base lifecycle skip public storage accessors', () => {
  const {document}=createEnvironment('<head></head><body></body>',{url:'https://example.test/a'});
  const base=document.createElement('base'); let calls=0;
  Object.defineProperty(base,'__attrs',{configurable:true,get(){calls++;throw Error('attrs');},set(){calls++;throw Error('attrs');}});
  base.setAttribute('href','/safe/'); document.head.append(base);
  assert.equal(document.baseURI,'https://example.test/safe/');
  assert.equal(base.getAttribute('href'),'/safe/');
  base.removeAttribute('href'); assert.equal(base.hasAttribute('href'),false);
  assert.equal(calls,0);
});

test('private attribute arrays never reach replaced Array methods', () => {
  const {document}=createEnvironment('<body><div data-a="a" data-b="b"></div></body>');
  const element=document.body.firstElementChild, original={}; let calls=0, names;
  for(const key of ['find','findIndex','map','filter','push','splice']) original[key]=Object.getOwnPropertyDescriptor(Array.prototype,key);
  try {
    for(const key of Object.keys(original)) Object.defineProperty(Array.prototype,key,{...original[key],value(){calls++;throw Error(key);}});
    element.setAttribute('data-a','A'); element.setAttributeNS('urn:x','x:item','v');
    element.removeAttributeNS('urn:x','item'); element.removeAttribute('data-b');
    names=element.getAttributeNames();
  } finally { for(const key of Object.keys(original)) Object.defineProperty(Array.prototype,key,original[key]); }
  assert.deepEqual(names,['data-a']); assert.equal(calls,0);
});

test('custom-element attribute reactions use private values after public hooks change', () => {
  const {document,window}=createEnvironment('<body><x-safe data-x="old"></x-safe></body>');
  const element=document.body.firstElementChild, events=[]; let calls=0;
  class Safe extends window.HTMLElement {
    static observedAttributes=['data-x'];
    constructor(){super();Object.defineProperty(this,'getAttribute',{get(){calls++;throw Error('get');}});Object.defineProperty(this,'getAttributeNS',{get(){calls++;throw Error('getNS');}});}
    attributeChangedCallback(name,old,value){events.push([name,old,value]);}
  }
  window.customElements.define('x-safe',Safe);
  element.setAttribute('data-x','new');
  assert.deepEqual(events,[['data-x',null,'old'],['data-x','old','new']]);assert.equal(calls,0);
});

test('Attr insertion, value changes and removal ignore shadowed Attr metadata', () => {
  const {document,window}=createEnvironment(), element=document.createElement('div'), attr=document.createAttribute('data-x');
  attr.value='old'; let calls=0;
  for(const key of ['ownerElement','name','localName','namespaceURI','value'])Object.defineProperty(attr,key,{get(){calls++;throw Error(key);}});
  element.setAttributeNode(attr);assert.equal(element.getAttribute('data-x'),'old');
  Object.getOwnPropertyDescriptor(window.Attr.prototype,'value').set.call(attr,'new');
  assert.equal(element.getAttribute('data-x'),'new');
  assert.equal(element.removeAttributeNode(attr),attr);assert.equal(element.hasAttribute('data-x'),false);assert.equal(calls,0);
});

test('Attr value conversion can detach its source before the write', () => {
  const {document}=createEnvironment(), element=document.createElement('div');element.setAttribute('data-x','old');
  const attr=element.getAttributeNode('data-x');
  attr.value={toString(){element.removeAttributeNode(attr);element.setAttribute('data-x','replacement');return'new';}};
  assert.equal(attr.ownerElement,null);assert.equal(attr.value,'new');assert.equal(element.getAttribute('data-x'),'replacement');
});

test('attribute name conversion can adopt before native reads and writes', () => {
  const first=createEnvironment().document,second=createEnvironment().document,element=first.createElement('div');
  element.setAttribute('data-x','old');
  const name={toString(){second.adoptNode(element);return'data-x';}};
  element.setAttribute(name,'new');assert.equal(element.ownerDocument,second);assert.equal(element.getAttribute('data-x'),'new');
  Object.defineProperty(element,'ownerDocument',{get(){throw Error('owner');}});Object.defineProperty(element,'__ns',{get(){throw Error('ns');}});
  assert.equal(element.getAttributeNode('DATA-X').value,'new');element.removeAttribute('DATA-X');assert.equal(element.hasAttribute('data-x'),false);
});

test('native attribute methods reject forged receivers before converting caller data', () => {
  const {document}=createEnvironment(), element=document.createElement('div');let calls=0;
  const hostile={toString(){calls++;throw Error('conversion');}}, proxy=new Proxy(element,{get(){calls++;throw Error('proxy');}});
  for(const name of ['getAttributeNS','hasAttributeNS','setAttributeNS','removeAttributeNS','getAttributeNodeNS','getAttributeNode','removeAttribute']) {
    const method=Element.prototype[name];
    for(const receiver of [{},proxy])assert.throws(()=>Reflect.apply(method,receiver,[hostile,hostile,hostile]),TypeError);
    assert.throws(()=>Reflect.apply(method,element,[]),TypeError);
  }
  assert.throws(()=>Element.prototype.removeAttributeNode.call(proxy,document.createAttribute('a')),TypeError);
  assert.equal(calls,0);
});

test('removeAttribute removes only the first same-qualified namespace row', () => {
  const {document,window}=createEnvironment(), element=document.createElement('div');
  element.setAttributeNS('urn:a','p:x','first');element.setAttributeNS('urn:b','p:x','second');
  const first=element.getAttributeNodeNS('urn:a','x'), second=element.getAttributeNodeNS('urn:b','x'), before=readPrivateElementAttributes(element);
  const observer=new window.MutationObserver(()=>{});observer.observe(element,{attributes:true,attributeOldValue:true});
  element.removeAttribute('p:x');
  assert.equal(first.ownerElement,null);assert.equal(second.ownerElement,element);assert.equal(element.getAttributeNode('p:x'),second);assert.equal(element.getAttribute('p:x'),'second');
  assert.equal(before.length,2);assert.equal(readPrivateElementAttributes(element).length,1);
  assert.deepEqual(observer.takeRecords().map(record=>[record.attributeName,record.attributeNamespace,record.oldValue]),[['x','urn:a','first']]);
  element.removeAttribute('p:x');assert.equal(element.hasAttributes(),false);assert.equal(second.ownerElement,null);
});

test('namespaced type attributes cannot change native text selection state', () => {
  const {document}=createEnvironment(), element=document.createElement('input');
  element.value='abcd';element.selectionStart=2;element.selectionEnd=3;
  element.setAttributeNS('urn:x','type','checkbox');assert.equal(element.selectionStart,2);assert.equal(element.selectionEnd,3);
  element.setAttribute('type','radio');assert.equal(element.getAttributeNS('urn:x','type'),'radio');assert.equal(element.selectionStart,2);assert.equal(element.selectionEnd,3);
  element.removeAttribute('type');assert.equal(element.selectionStart,2);assert.equal(element.selectionEnd,3);
});

test('private validity reader seam ignores public parent, child and attribute slots', () => {
  const {document}=createEnvironment('<body><fieldset><input required></fieldset></body>'), fieldset=document.body.firstElementChild, input=fieldset.firstElementChild;let calls=0;
  Object.defineProperty(input,'parentNode',{value:null});Object.defineProperty(input,'__attrs',{value:[]});Object.defineProperty(fieldset,'__kids',{get(){calls++;throw Error('children');}});
  assert.equal(readPrivateTreeParent(input),fieldset);assert.equal(readPrivateElementPlainAttribute(input,'required'),'');
  const children=privateBaseChildren(fieldset);assert.equal(children[0],input);assert.equal(Object.isFrozen(children),true);
  const proxy=new Proxy(input,{get(){calls++;throw Error('proxy');}});assert.throws(()=>readPrivateTreeParent(proxy),TypeError);assert.equal(calls,0);
});

test('attribute node methods reject forged receivers before inspecting an owned Attr',()=>{
 const {document}=createEnvironment(), element=document.createElement('div'), attr=document.createAttribute('a');element.setAttributeNode(attr);let calls=0;
 const proxy=new Proxy(element,{get(){calls++;throw Error('proxy');}});
 for(const name of ['setAttributeNode','setAttributeNodeNS']) for(const receiver of [proxy,{}]) assert.throws(()=>Reflect.apply(Element.prototype[name],receiver,[attr]),TypeError);
 assert.equal(attr.ownerElement,element);assert.equal(calls,0);
});
test('untrusted nested parser attribute cells are checked before publication',()=>{
 const {document}=createEnvironment();let calls=0;
 for(const key of ['name','value','prefix','namespace']) {
  const row={name:'href',value:'/safe/',prefix:'',namespace:null};Object.defineProperty(row,key,{get(){calls++;throw Error('getter');}});
  assert.throws(()=>document.__inflateNested({nodeType:1,tag:'base',namespace:'',attrs:[row],children:[]}),TypeError);
 }
 for(const [key,value] of [['name',3],['value',{toString(){calls++;return'/bad/';}}],['prefix',{}],['namespace',3]]) {
  const row={name:'href',value:'/safe/',prefix:'',namespace:null};row[key]=value;
  assert.throws(()=>document.__inflateNested({nodeType:1,tag:'base',namespace:'',attrs:[row],children:[]}),TypeError);
 }
 assert.equal(calls,0);assert.equal(document.head.childNodes.length,0);
});

test('folded private attribute reads remain ASCII-only and skip namespace rows',()=>{
 const {document}=createEnvironment(), element=document.createElementNS('http://www.w3.org/2000/svg','svg');
 element.setAttributeNS('urn:a','v:ViewBox','foreign');element.setAttribute('ViewBox','plain');element.setAttribute('İ','unicode');
 assert.equal(readPrivateElementPlainAttribute(element,'viewbox',true),'plain');
 assert.equal(readPrivateElementPlainAttribute(element,'viewBox',true),'plain');
 assert.equal(readPrivateElementPlainAttribute(element,'ViewBox',false),'plain');
 assert.equal(readPrivateElementPlainAttribute(element,'viewboz',true),null);
 assert.equal(readPrivateElementPlainAttribute(element,'viewboxes',true),null);
 assert.equal(readPrivateElementPlainAttribute(element,'i',true),null);
 assert.equal(readPrivateElementPlainAttribute(element,'İ',true),'unicode');
});

test('private NamedNodeMap callbacks preserve identity and bypass shadowed Element methods',()=>{
 const {document}=createEnvironment(), element=document.createElement('x'), map=element.attributes;let calls=0;
 for(const field of ['getAttributeNode','getAttributeNodeNS','setAttributeNode','setAttributeNodeNS','removeAttributeNode'])Object.defineProperty(element,field,{get(){calls++;throw Error(field);}});
 const plain=document.createAttribute('a');plain.value='A';const foreign=document.createAttributeNS('urn:a','p:x');foreign.value='B';
 assert.equal(map.setNamedItem(plain),null);assert.equal(map.setNamedItemNS(foreign),null);assert.equal(element.attributes,map);
 assert.equal(map.getNamedItem('a'),plain);assert.equal(map.getNamedItemNS('urn:a','x'),foreign);
 assert.equal(map.removeNamedItem('a'),plain);assert.equal(plain.ownerElement,null);assert.equal(map.removeNamedItemNS('urn:a','x'),foreign);assert.equal(foreign.ownerElement,null);
 assert.throws(()=>map.removeNamedItem('missing'),{name:'NotFoundError'});assert.throws(()=>map.removeNamedItemNS('urn:a','missing'),{name:'NotFoundError'});
 assert.equal(map.item(0),null);assert.equal(map.getNamedItem('missing'),null);assert.equal(map.getNamedItemNS('urn:a','missing'),null);assert.equal(calls,0);
});
