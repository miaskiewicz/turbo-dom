import {test} from 'node:test';
import assert from 'node:assert/strict';
import {Document} from '../src/runtime/dom.mjs';

test('CharacterData rejects children before reference checks without reading nodeType',()=>{
 const doc=new Document().implementation.createDocument(null,'root',null),parents=[doc.createTextNode('a'),doc.createComment('b'),doc.createProcessingInstruction('x','y')],child=doc.createElement('span'),ref=doc.createElement('i');
 let reads=0;Object.defineProperty(parents[0],'nodeType',{get(){reads++;throw Error('page')}});
 for(const parent of parents){
  assert.throws(()=>parent.appendChild(child),{name:'HierarchyRequestError'});
  assert.throws(()=>parent.insertBefore(child,ref),{name:'HierarchyRequestError'});
  assert.throws(()=>parent.appendChild(null),TypeError);
  assert.throws(()=>parent.insertBefore(child),TypeError);
  assert.throws(()=>parent.insertBefore(child,{}),TypeError);
 }
 assert.equal(reads,0);assert.equal(child.parentNode,null);
});
