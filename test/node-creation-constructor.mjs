import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment,getObservableSupport} from '../src/runtime/index.mjs';
import {Node,Document,readDocumentNodeConstructor} from '../src/runtime/dom.mjs';
test('Node constructor identity comes only from private creation state',()=>{
 assert.equal(readDocumentNodeConstructor({}),null);
 assert.equal(readDocumentNodeConstructor(null),null);
 assert.equal(readDocumentNodeConstructor(new Document()),null);
 for(const observable of getObservableSupport().available?[false,true]:[false]){
  const first=createEnvironment('',{observable}),second=createEnvironment('',{observable});
  try{
   const Constructor=first.window.Node;
   assert.equal(readDocumentNodeConstructor(first.document),Constructor);
   assert.equal(readDocumentNodeConstructor(first.document.createElement('p')),null);
   let traps=0;assert.equal(readDocumentNodeConstructor(new Proxy(first.document,{get(){traps++;throw Error('guest')},getPrototypeOf(){traps++;throw Error('guest')}})),null);assert.equal(traps,0);
   assert.equal(Constructor===Node,!observable);
   if(observable)assert.notEqual(readDocumentNodeConstructor(second.document),Constructor);
   first.window.Node=function Fake(){};
   assert.equal(readDocumentNodeConstructor(first.document),Constructor);
  }finally{first.reset();second.reset();}
 }
});
