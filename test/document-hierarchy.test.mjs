import {test} from 'node:test';
import assert from 'node:assert/strict';
import {Document} from '../src/runtime/dom.mjs';

test('document hierarchy validates prospective children before mutation',()=>{
 const doc=new Document(),type=doc.implementation.createDocumentType('html','',''),root=doc.createElement('html');doc.append(type,root);
 assert.deepEqual([...doc.childNodes],[type,root]);
 const extra=doc.createElement('extra'),text=doc.createTextNode('x'),fragment=doc.createDocumentFragment();fragment.append(extra,doc.createElement('second'));
 for(const operation of [()=>doc.append(text),()=>doc.append(fragment),()=>doc.append(type),()=>doc.replaceChildren(doc.createElement('a'),doc.createElement('b'))])assert.throws(operation,{name:'HierarchyRequestError'});
 assert.deepEqual([...doc.childNodes],[type,root]);assert.equal(text.parentNode,null);assert.equal(fragment.childNodes.length,0);
 const direct=doc.createDocumentFragment();direct.append(doc.createElement('one'),doc.createElement('two'));
 assert.throws(()=>doc.insertBefore(direct,null),{name:'HierarchyRequestError'});assert.equal(direct.childNodes.length,2);
 assert.throws(()=>doc.insertBefore(root,root),{name:'HierarchyRequestError'});assert.deepEqual([...doc.childNodes],[type,root]);
 const replacement=doc.createDocumentFragment(),next=doc.createElement('new');replacement.append(next);assert.equal(doc.replaceChild(replacement,root),root);assert.deepEqual([...doc.childNodes],[type,next]);assert.equal(replacement.childNodes.length,0);
});
test('document hierarchy ignores page-overridden nodeType getters',()=>{
 const doc=new Document(),root=doc.createElement('root'),text=doc.createTextNode('x');let reads=0;
 Object.defineProperty(root,'nodeType',{get(){reads++;throw Error('nodeType')}});Object.defineProperty(text,'nodeType',{get(){reads++;throw Error('nodeType')}});
 assert.throws(()=>doc.append(text),{name:'HierarchyRequestError'});doc.append(root);assert.equal(doc.firstChild,root);assert.equal(reads,0);
});

test('document variadic conversion moves inputs before failed validation, as Chrome does',()=>{
 const doc=new Document(),type=doc.implementation.createDocumentType('html','',''),root=doc.createElement('root');doc.append(type,root);
 assert.throws(()=>doc.append(root,'x'),{name:'HierarchyRequestError'});assert.equal(root.parentNode,null);assert.deepEqual([...doc.childNodes],[type]);
 doc.append(root);assert.throws(()=>doc.replaceChildren(root),{name:'HierarchyRequestError'});assert.equal(root.parentNode,doc);
 doc.replaceChildren(type,root);assert.deepEqual([...doc.childNodes],[type,root]);
});

test('document insertBefore handles required and nullable reference arguments',()=>{
 const doc=new Document(),root=doc.createElement('root');
 assert.throws(()=>doc.insertBefore(root),TypeError);assert.throws(()=>doc.insertBefore(null,null),TypeError);assert.throws(()=>doc.insertBefore(root,{}),TypeError);
 assert.equal(doc.insertBefore(root,undefined),root);assert.equal(doc.firstChild,root);
});

test('document insertion resolves references and does not trust a forged parent',()=>{
 const doc=new Document(),type=doc.implementation.createDocumentType('html','',''),root=doc.createElement('root'),first=doc.createComment('first');doc.append(first,type,root);
 const second=doc.createComment('second');doc.insertBefore(second,type);assert.deepEqual([...doc.childNodes],[first,second,type,root]);
 const third=doc.createComment('third');type.before(third);assert.deepEqual([...doc.childNodes],[first,second,third,type,root]);
 const foreign=doc.createElement('foreign'),before=doc.createComment('x');Object.defineProperty(foreign,'parentNode',{value:doc,configurable:true});
 assert.throws(()=>doc.insertBefore(before,foreign),{name:'NotFoundError'});assert.equal(before.parentNode,null);
});

test('document prepend inserts a doctype before an existing root',()=>{
 const doc=new Document(),root=doc.createElement('root'),type=doc.implementation.createDocumentType('html','','');doc.append(root);doc.prepend(type);
 assert.deepEqual([...doc.childNodes],[type,root]);const extra=doc.createElement('extra');assert.throws(()=>doc.prepend(extra),{name:'HierarchyRequestError'});assert.equal(extra.parentNode,null);
});

test('document self insertion validates before consulting page sibling getters',()=>{
 const doc=new Document(),root=doc.createElement('root');doc.append(root);let reads=0;
 Object.defineProperty(root,'nextSibling',{get(){reads++;throw Error('page getter')}});
 assert.throws(()=>doc.insertBefore(root,root),{name:'HierarchyRequestError'});assert.equal(doc.replaceChild(root,root),root);assert.equal(reads,0);assert.equal(doc.firstChild,root);
 const comment=doc.createComment('x');doc.insertBefore(comment,root);Object.defineProperty(comment,'nextSibling',{get(){reads++;throw Error('page getter')}});
 assert.equal(doc.insertBefore(comment,comment),comment);assert.equal(reads,0);assert.deepEqual([...doc.childNodes],[comment,root]);
});

test('doctype cannot have children and missing references throw NotFoundError',()=>{
 const doc=new Document(),type=doc.implementation.createDocumentType('html','',''),root=doc.createElement('root'),ref=doc.createElement('foreign');doc.append(type,root);
 assert.throws(()=>type.insertBefore(root,ref),{name:'HierarchyRequestError'});
 assert.throws(()=>root.insertBefore(doc.createElement('x'),ref),{name:'NotFoundError'});
 assert.throws(()=>root.replaceChild(doc.createElement('x'),ref),{name:'NotFoundError'});
});

test('Document insertion treats ShadowRoot as a fragment, as in Chrome 158',()=>{
 for(const mode of ['append','appendMulti','prepend','replaceChildren','insertBefore','replaceChild','emptyInsert']){
  const doc=new Document(),root=doc.createElement('root');if(mode!=='emptyInsert')doc.append(root);
  const host=doc.createElement('div'),shadow=host.attachShadow({mode:'open'}),child=doc.createElement('x');shadow.append(child);
  if(mode==='append')assert.throws(()=>doc.append(shadow),{name:'HierarchyRequestError'});
  if(mode==='appendMulti')assert.throws(()=>doc.append(shadow,doc.createComment('x')),{name:'HierarchyRequestError'});
  if(mode==='prepend')assert.throws(()=>doc.prepend(shadow),{name:'HierarchyRequestError'});
  if(mode==='replaceChildren')assert.throws(()=>doc.replaceChildren(shadow),{name:'HierarchyRequestError'});
  if(mode==='insertBefore')assert.throws(()=>doc.insertBefore(shadow,null),{name:'HierarchyRequestError'});
  if(mode==='replaceChild')assert.equal(doc.replaceChild(shadow,root),root);
  if(mode==='emptyInsert')assert.equal(doc.insertBefore(shadow,null),shadow);
  assert.equal(shadow.childNodes.length,mode==='insertBefore'?1:0);
  assert.equal(child.parentNode===shadow,mode==='insertBefore');
 }
});

test('document insertion validates before adopting a foreign element',()=>{
 const source=new Document(),target=new Document(),root=source.createElement('root'),existing=target.createElement('existing');source.append(root);target.append(existing);
 assert.throws(()=>target.append(root),{name:'HierarchyRequestError'});assert.equal(root.parentNode,source);assert.equal(root.ownerDocument,source);assert.equal(target.firstChild,existing);
 target.removeChild(existing);target.append(root);assert.equal(root.parentNode,target);assert.equal(root.ownerDocument,target);assert.equal(source.firstChild,null);
});
