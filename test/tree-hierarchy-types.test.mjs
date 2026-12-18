import {test} from 'node:test';
import assert from 'node:assert/strict';
import {Document} from '../src/runtime/dom.mjs';

test('doctype insertion outside a document fails atomically without reading page nodeType',()=>{
 const doc=new Document().implementation.createHTMLDocument('x'),type=doc.doctype,parent=doc.createElement('p'),old=doc.createElement('old'),frag=doc.createDocumentFragment();
 parent.append(old);let reads=0;Object.defineProperty(type,'nodeType',{get(){reads++;throw Error('page getter')}});
 const operations=[()=>parent.append(type),()=>frag.append(type),()=>parent.replaceChildren(type),()=>parent.replaceChild(type,old),()=>parent.insertBefore(type,old)];
 for(const operation of operations)assert.throws(operation,{name:'HierarchyRequestError'});
 assert.equal(reads,0);assert.equal(parent.firstChild,old);assert.equal(old.parentNode,parent);assert.equal(frag.childNodes.length,0);assert.equal(type.parentNode,doc);
});
