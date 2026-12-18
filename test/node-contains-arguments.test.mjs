import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Document, Node } from '../src/runtime/dom.mjs';

test('Node.contains validates its receiver and nullable Node argument like Chrome 158',()=>{
 const doc=new Document(),element=doc.createElement('x'),foreign=new Document().createElement('y');doc.appendChild(element);
 for(const receiver of [doc,element]){
  assert.throws(()=>receiver.contains(),TypeError);
  assert.equal(receiver.contains(undefined),false);assert.equal(receiver.contains(null),false);
  for(const value of [9,{},new Proxy(element,{})])assert.throws(()=>receiver.contains(value),TypeError);
  assert.equal(receiver.contains(foreign),false);
 }
 assert.equal(doc.contains(element),true);assert.equal(element.contains(element),true);
 assert.throws(()=>Node.prototype.contains.call({},null),TypeError);
});

test('Node.contains avoids guest parent getters and stops forged cycles',()=>{
 const doc=new Document(),element=doc.createElement('x'),child=doc.createElement('y');doc.appendChild(element);element.appendChild(child);
 let calls=0;Object.defineProperty(child,'parentNode',{configurable:true,get(){calls++;throw Error('guest')}});
 assert.equal(doc.contains(child),true);assert.equal(calls,0);
 const a=doc.createElement('a'),b=doc.createElement('b');Object.defineProperty(a,'parentNode',{value:b});Object.defineProperty(b,'parentNode',{value:a});
 assert.equal(doc.contains(a),false);
});
