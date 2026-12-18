import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';
import {Element,Document,DocumentFragment,Node} from '../src/runtime/dom.mjs';
test('private tree argument paths reject forged receivers before guest conversion',()=>{
 const {document}=createEnvironment(),node=document.createElement('x');let calls=0;
 const fake=new Proxy({},{get(){calls++;throw Error('guest');}}),value={toString(){calls++;throw Error('convert');}};
 for(const field of ['append','prepend','before','after','replaceWith','replaceChildren'])assert.throws(()=>Element.prototype[field].call(fake,value),TypeError);
 for(const Type of [Element,Document,DocumentFragment])assert.throws(()=>Type.prototype.moveBefore.call(fake,node,null),TypeError);
 assert.throws(()=>Object.getOwnPropertyDescriptor(Node.prototype,'isConnected').get.call(fake),TypeError);
 assert.equal(calls,0);assert.equal(node.parentNode,null);
});
test('native Attr arguments and empty namespace removals stay private',()=>{
 const {document}=createEnvironment(),element=document.createElement('x'),attr=document.createAttribute('a');let calls=0;
 const fake=new Proxy(attr,{get(){calls++;throw Error('guest');}});
 for(const field of ['setAttributeNode','setAttributeNodeNS'])assert.throws(()=>element[field](fake),TypeError);
 assert.equal(element.__attrs,undefined);element.removeAttributeNS('urn:a','missing');assert.equal(element.hasAttributes(),false);
 attr.nodeValue=null;assert.equal(attr.value,'');assert.equal(calls,0);
 const map=element.attributes;assert.equal('0' in map,false);assert.equal(map.length,0);assert.equal(Object.getOwnPropertyDescriptor(map,'length'),undefined);
 element.setAttributeNode(attr);assert.equal('0' in map,true);assert.equal(map.length,1);assert.equal(Object.getOwnPropertyDescriptor(map,'length'),undefined);
});
test('selection setters initialize fresh control bounds independently',()=>{
 const {document}=createEnvironment();
 for(const [field,value,expected]of [['selectionStart',1,[0,0,'none']],['selectionEnd',1,[0,0,'none']],['selectionDirection','backward',[0,0,'backward']]]){
  const input=document.createElement('input');input[field]=value;
  assert.deepEqual([input.selectionStart,input.selectionEnd,input.selectionDirection],expected);
 }
});
