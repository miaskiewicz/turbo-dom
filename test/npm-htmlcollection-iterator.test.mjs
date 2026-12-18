import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createEnvironment} from '../src/runtime/index.mjs';

test('HTMLCollection iteration and named methods match Chrome',()=>{
 const expected=JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-htmlcollection-iterator/htmlcollection-iterator-chrome.json',import.meta.url),'utf8')).result;
 const {document}=createEnvironment(),root=document.createElement('div');root.innerHTML='<i id="one"></i><i id="two"></i>';const c=root.children,n=root.childNodes,keys=['forEach','entries','keys','values'],before=keys.map(k=>[k,k in c,typeof c[k]]),symbols=[Symbol.iterator in c,Symbol.iterator in n];
 const it=c[Symbol.iterator](),first=it.next().value.id;root.appendChild(document.createElement('i'));root.lastChild.id='three';const rest=[...it].map(x=>x.id);root.firstChild.id='forEach';
 const named=c.forEach===root.firstChild,descriptor=Object.getOwnPropertyDescriptor(c,'forEach'),own=Object.getOwnPropertyNames(c).includes('forEach');
 const attrEl=document.createElement('div');attrEl.setAttribute('a','1');attrEl.setAttribute('b','2');const removed=[];for(const attr of attrEl.attributes){removed.push(attr.name);attrEl.removeAttributeNode(attr)}const remaining=attrEl.getAttributeNames();
 root.children[1].id='values';const valuesDescriptor=Object.getOwnPropertyDescriptor(c,'values');
 assert.deepEqual({removed,remaining,before,symbols,first,rest,named,namedIn:'forEach' in c,own,enumerable:descriptor?.enumerable,valuesNamed:c.values===root.children[1],valuesIn:'values' in c,valuesOwn:Object.getOwnPropertyNames(c).includes('values'),valuesEnumerable:valuesDescriptor?.enumerable,iteratorIsFunction:typeof c[Symbol.iterator]==='function',iteratorIdentity:c[Symbol.iterator]===Array.prototype.values,iteratorStable:c[Symbol.iterator]===c[Symbol.iterator],borrowed:[...c[Symbol.iterator].call({0:'a',length:1})],nodeMethods:keys.map(k=>[k,k in n,typeof n[k]])},expected);
});

test('NodeList and NamedNodeMap remain live iterable collections',()=>{
 const {document}=createEnvironment(),root=document.createElement('div');root.innerHTML='<i></i><b></b>';
 const list=root.childNodes;assert.equal(list.noSuchProp,undefined);const it=list[Symbol.iterator]();assert.equal(it.next().value.localName,'i');root.append(document.createElement('u'));assert.deepEqual([...it].map(x=>x.localName),['b','u']);
 assert.deepEqual([...list.keys()],[0,1,2]);assert.equal([...list.values()].length,3);assert.equal([...list.entries()][1][0],1);let count=0;list.forEach(()=>count++);assert.equal(count,3);
 root.setAttribute('a','1');const attrs=root.attributes;assert.equal(Symbol.iterator in attrs,true);assert.deepEqual([...attrs].map(x=>x.name),['a']);
});

test('collection membership and named descriptors ignore poisoned includes',()=>{
 const {document}=createEnvironment(),root=document.createElement('div');root.innerHTML='<i id="values"></i>';const c=root.children,n=root.childNodes;let calls=0;
 const old=Array.prototype.includes;try {Array.prototype.includes=function(){calls++;throw Error('poisoned')};assert.equal('entries' in n,true);assert.equal('values' in c,true);assert.equal(Object.getOwnPropertyDescriptor(c,'values').value,root.firstChild);} finally {Array.prototype.includes=old;}
 assert.equal(calls,0);
});


test('NamedNodeMap exposes iteration but no NodeList methods',()=>{
 const {document}=createEnvironment(), element=document.createElement('i');
 element.setAttribute('a','1');const attributes=element.attributes;
 for(const name of ['forEach','entries','keys','values']) {
  assert.equal(attributes[name],undefined,name);assert.equal(name in attributes,false,name);
 }
 assert.deepEqual([...attributes].map(attr=>attr.name),['a']);
});
