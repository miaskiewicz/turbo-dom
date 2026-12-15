import test from 'node:test';
import assert from 'node:assert/strict';
import {Document} from '../src/runtime/dom.mjs';

test('namespace lookup does not invoke inherited attribute-storage setters', () => {
  const doc=new Document(),element=doc.createElement('x'),prototype=Object.getPrototypeOf(element),old=Object.getOwnPropertyDescriptor(prototype,'__attrs');let calls=0,result;
  delete element.__attrs;
  try {Object.defineProperty(prototype,'__attrs',{configurable:true,set(){calls++;throw Error('guest');}});result=element.lookupNamespaceURI(null);}
  finally {if(old)Object.defineProperty(prototype,'__attrs',old);else delete prototype.__attrs;}
  assert.equal(result,null);assert.equal(calls,0);
});
test('namespace lookup refuses accessor and locked attribute storage without calls',()=>{
  const doc=new Document();let calls=0;
  const accessor=doc.createElement('x');Object.defineProperty(accessor,'__attrs',{configurable:true,get(){calls++;throw Error('guest');}});
  assert.throws(()=>accessor.lookupNamespaceURI(null),TypeError);
  const locked=doc.createElement('x');Object.defineProperty(locked,'__attrs',{value:undefined,writable:false,configurable:true});
  assert.throws(()=>locked.lookupNamespaceURI(null),TypeError);
  const writable=doc.createElement('x');Object.defineProperty(writable,'__attrs',{value:undefined,writable:true,configurable:false});
  assert.equal(writable.lookupNamespaceURI(null),null);assert.equal(Object.getOwnPropertyDescriptor(writable,'__attrs').configurable,false);assert.equal(calls,0);
});
