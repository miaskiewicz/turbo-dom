import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';
import {probe} from './fixtures/document-position-attributes.mjs';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';

test('document position uses attribute owner/order and private iterative ancestry (Chrome)',()=>{
 const {document}=createEnvironment('<!doctype html><body>');
 const expected=JSON.parse(readFileSync(new URL('./fixtures/document-position-attributes.chrome.json',import.meta.url)));
 const source=readFileSync(new URL('./fixtures/document-position-attributes.mjs',import.meta.url));
 assert.equal(createHash('sha256').update(source).digest('hex'),expected.probeSha256);
 assert.equal(expected.version,'158.0.8127.88');
 assert.deepEqual(probe(document),expected.result);
});

test('namespace, replacement, detached and foreign-document attrs retain position rules',()=>{
 const {document,window}=createEnvironment('<!doctype html><body>');
 const element=document.createElement('div');
 element.setAttributeNS('urn:a','a:x','1');element.setAttributeNS('urn:b','b:x','2');
 const a=element.getAttributeNodeNS('urn:a','x'),b=element.getAttributeNodeNS('urn:b','x');
 assert.equal(a.compareDocumentPosition(b),36);
 const replacement=document.createAttributeNS('urn:a','c:x');
 element.setAttributeNodeNS(replacement);
 assert.equal(replacement.compareDocumentPosition(b),36);
 const disconnected=a.compareDocumentPosition(replacement);
 assert.equal(disconnected&33,33);assert.equal(disconnected^replacement.compareDocumentPosition(a),6);
 assert.equal(a.compareDocumentPosition(a),0);
 const other=document.implementation.createHTMLDocument('');
 const outsider=other.createAttribute('other');
 const foreign=outsider.compareDocumentPosition(a);
 assert.equal(foreign&33,33);assert.equal(foreign^a.compareDocumentPosition(outsider),6);
 other.adoptNode(b);assert.equal(b.ownerElement,null);
 const value=b.compareDocumentPosition(replacement);
 assert.equal(value&33,33);assert.equal(value^replacement.compareDocumentPosition(b),6);
 const xml=new window.DOMParser().parseFromString('<r z="1" a="2"><c/></r>','application/xml');
 const root=xml.documentElement,z=root.getAttributeNode('z'),attr=root.getAttributeNode('a');
 assert.equal(z.compareDocumentPosition(attr),36);
 assert.equal(attr.compareDocumentPosition(root.firstChild),4);
 assert.equal(xml.compareDocumentPosition(attr),20);
});

test('document position ignores inherited array indices and patched WeakMap methods',()=>{
 const {document}=createEnvironment('<!doctype html><body>');
 const root=document.createElement('main'),a=document.createElement('div'),b=document.createElement('div'),child=document.createElement('span');
 root.append(a,b);a.append(child);a.setAttribute('x','1');a.setAttribute('y','2');
 const x=a.getAttributeNode('x'),y=a.getAttributeNode('y'),other=document.createElement('p');
 let calls=0,contains,sibling,attribute,disconnected,reverse;
 const get=WeakMap.prototype.get,set=WeakMap.prototype.set;
 const prior=Object.getOwnPropertyDescriptor(Array.prototype,'0');
 try {
  Object.defineProperty(Array.prototype,'0',{configurable:true,set(){calls++;throw Error('guest array index');}});
  WeakMap.prototype.get=WeakMap.prototype.set=function(){calls++;throw Error('guest WeakMap');};
  contains=a.compareDocumentPosition(child);sibling=a.compareDocumentPosition(b);attribute=x.compareDocumentPosition(y);
  disconnected=x.compareDocumentPosition(other);reverse=other.compareDocumentPosition(x);
 } finally {
  WeakMap.prototype.get=get;WeakMap.prototype.set=set;
  if(prior)Object.defineProperty(Array.prototype,'0',prior);else delete Array.prototype[0];
 }
 assert.deepEqual([contains,sibling,attribute,calls],[20,4,36,0]);
 assert.equal(disconnected&33,33);assert.equal(disconnected^reverse,6);
});
