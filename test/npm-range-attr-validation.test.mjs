import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createEnvironment} from '../src/runtime/index.mjs';

test('Range Attr errors and mutation order match Chrome',()=>{
 const expected=JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-range-attr-validation/range-attr-chrome.json',import.meta.url),'utf8')).result;
 const {document}=createEnvironment(),out=[];
 for(const kind of ['insert-attr-root','surround-attr-root','insert-attr-node','surround-attr-node']){const attr=document.createAttribute('a'),r=document.createRange(),root=document.createElement('div'),text=document.createTextNode('ab'),wrap=document.createElement('span');root.append(text);wrap.innerHTML='<b>keep</b>';if(kind.includes('attr-root'))r.selectNodeContents(attr);else r.setStart(text,1);let name;try{if(kind.startsWith('insert'))r.insertNode(kind==='insert-attr-node'?attr:wrap);else r.surroundContents(kind==='surround-attr-node'?attr:wrap)}catch(e){name=e.name}out.push({kind,name,root:root.innerHTML,wrap:wrap.innerHTML,attr:attr.value});}
 const attr=document.createAttribute('a'),r=document.createRange();r.selectNodeContents(attr);const argumentErrors=[];
 for(const f of [()=>r.insertNode(),()=>r.insertNode(null),()=>r.insertNode({}),()=>r.insertNode(new Proxy(document.createElement('i'),{})),()=>r.surroundContents(),()=>r.surroundContents(null)])try{f();argumentErrors.push(null)}catch(e){argumentErrors.push(e.name)}
 const container=document.createElement('div');container.innerHTML='<i>a</i><b>b</b>';const partial=document.createRange();partial.setStart(container.firstChild.firstChild,0);partial.setEnd(container.lastChild.firstChild,1);let partialError;try{partial.surroundContents(attr)}catch(e){partialError=e.name}
 assert.deepEqual({out,argumentErrors,partialError,partialTree:container.innerHTML},expected);
});

test('Range Attr insertion does not read a poisoned nodeType',()=>{
 const {document}=createEnvironment(),root=document.createElement('div'),text=document.createTextNode('ab'),attr=document.createAttribute('a'),r=document.createRange();root.append(text);r.setStart(text,1);let calls=0;
 Object.defineProperty(attr,'nodeType',{get(){calls++;throw Error('guest getter')}});
 assert.throws(()=>r.insertNode(attr),{name:'HierarchyRequestError'});assert.equal(calls,0);assert.equal(root.childNodes.length,1);assert.equal(text.data,'ab');
});
