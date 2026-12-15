import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';
import {Element} from '../src/runtime/dom.mjs';

test('hasAttributes tracks lazy, owned and namespaced attributes', () => {
  const {document}=createEnvironment('<body><div data-x="old"></div><span></span></body>');
  const element=document.body.firstElementChild, empty=element.nextElementSibling;
  assert.equal(element.hasAttributes(),true);assert.equal(empty.hasAttributes(),false);assert.equal(element.__attrs,undefined);
  element.removeAttribute('data-x');assert.equal(element.hasAttributes(),false);
  const attr=document.createAttributeNS('urn:x','x:item');element.setAttributeNodeNS(attr);assert.equal(element.hasAttributes(),true);
  element.removeAttributeNode(attr);assert.equal(element.hasAttributes(),false);
});

test('hasAttributes ignores author storage hooks and rejects forged receivers', () => {
  const {document}=createEnvironment('<body><div data-x="old"></div></body>'), element=document.body.firstElementChild;let calls=0;
  for(const name of ['__attrs','__attrIdx','ownerDocument'])Object.defineProperty(element,name,{get(){calls++;throw Error(name);}});
  Object.defineProperty(document,'__buf',{get(){calls++;throw Error('buffer');}});
  assert.equal(element.hasAttributes(),true);
  const proxy=new Proxy(element,{get(){calls++;throw Error('proxy');}});
  for(const receiver of [proxy,{}])assert.throws(()=>Element.prototype.hasAttributes.call(receiver),TypeError);
  assert.equal(calls,0);
});

test('new detached elements report no attributes before rows exist',()=>{
 const {document}=createEnvironment(), element=document.createElement('x');
 assert.equal(element.__attrs,undefined);assert.equal(element.hasAttributes(),false);assert.equal(element.__attrs,undefined);
});
