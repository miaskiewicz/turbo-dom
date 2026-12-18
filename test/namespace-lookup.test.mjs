import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Document, Node } from '../src/runtime/dom.mjs';

const XMLNS='http://www.w3.org/2000/xmlns/';
function fixture() {
  const doc = new Document().implementation.createDocument('urn:a','a:root');
  const root=doc.documentElement;root.setAttributeNS(XMLNS,'xmlns:q','urn:q');
  const child=doc.createElementNS(null,'child');root.appendChild(child);
  child.setAttributeNS(XMLNS,'xmlns:q','urn:other');
  return {doc,root,child,attr:root.getAttributeNodeNS(XMLNS,'q')};
}
test('namespace lookup follows declarations and node ownership like Chrome 158',()=>{
 const {doc,root,child,attr}=fixture(),text=doc.createTextNode('x');child.appendChild(text);
 assert.equal(root.lookupNamespaceURI('xml'),'http://www.w3.org/XML/1998/namespace');
 assert.equal(root.lookupNamespaceURI('xmlns'),XMLNS);
 assert.equal(child.lookupNamespaceURI('q'),'urn:other');
 assert.equal(child.lookupPrefix('urn:q'),'q');
 assert.equal(root.lookupPrefix('urn:a'),'a');
 assert.equal(attr.lookupNamespaceURI('q'),'urn:q');
 assert.equal(text.lookupNamespaceURI('q'),'urn:other');
 assert.equal(doc.lookupPrefix('urn:q'),'q');
 assert.equal(doc.createDocumentFragment().lookupNamespaceURI('xml'),null);
 const empty=doc.implementation.createDocument(null, null);assert.equal(empty.lookupNamespaceURI('q'),null);
 const detached=doc.createElement('x');detached.setAttributeNS(XMLNS,'xmlns:z','urn:z');
 const detachedAttr=detached.getAttributeNodeNS(XMLNS,'z');detached.removeAttributeNode(detachedAttr);
 assert.equal(detachedAttr.lookupNamespaceURI('z'),null);
 assert.equal(child.isDefaultNamespace(null),true);
 child.setAttributeNS(XMLNS,'xmlns','urn:default');
 assert.equal(child.lookupNamespaceURI(null),'urn:default');
 assert.equal(text.isDefaultNamespace('urn:default'),true);
 child.removeAttributeNS(XMLNS,'xmlns');assert.equal(child.lookupNamespaceURI(''),null);
});
test('namespace lookup validates receivers and converts required arguments',()=>{
 const {root}=fixture();
 for (const name of ['lookupNamespaceURI','lookupPrefix','isDefaultNamespace']) {
  assert.throws(()=>root[name](),TypeError);assert.throws(()=>root[name](Symbol()),TypeError);
  assert.throws(()=>Node.prototype[name].call({},null),TypeError);
 }
 assert.equal(root.lookupPrefix(null),null);
 assert.equal(root.lookupNamespaceURI({toString(){return 'q'}}),'urn:q');
 assert.equal(root.lookupPrefix('missing'),null);
 assert.equal(root.isDefaultNamespace(undefined),true);
});

test('namespace lookup ignores public DOM getter overrides and terminates forged cycles',()=>{
 const {doc,root,child,attr}=fixture();let calls=0;
 const poison=()=>{calls++;throw Error('guest getter')};
 for(const [object,key] of [[doc,'documentElement'],[root,'nodeType'],[root,'namespaceURI'],[root,'prefix'],[child,'parentElement'],[attr,'ownerElement']]) Object.defineProperty(object,key,{configurable:true,get:poison});
 assert.equal(doc.lookupNamespaceURI('q'),'urn:q');
 assert.equal(child.lookupNamespaceURI('q'),'urn:other');
 assert.equal(attr.lookupPrefix('urn:q'),'q');
 assert.equal(calls,0);
 Object.defineProperty(child,'parentNode',{value:child,configurable:true});assert.equal(child.lookupNamespaceURI('missing'),null);assert.equal(child.lookupPrefix('missing'),null);
});

test('namespace lookup ignores poisoned public storage without invoking accessors',()=>{
 const {root,child}=fixture();let calls=0;
 Object.defineProperty(child,'parentNode',{configurable:true,get(){calls++;throw Error('parent')}});
 assert.equal(child.lookupNamespaceURI('absent'),null);assert.equal(calls,0);
 Object.defineProperty(root.__attrs[0],'value',{configurable:true,get(){calls++;throw Error('value')}});
 assert.equal(root.lookupNamespaceURI('q'),'urn:q');assert.equal(calls,0);
});

test('prefix lookup stays linear on a deep shadowed chain',()=>{
 const doc=new Document().implementation.createDocument(null,'root');let parent=doc.documentElement;
 for(let i=0;i<3000;i++){const node=doc.createElementNS('urn:other','q:e');node.setAttributeNS(XMLNS,'xmlns:q','urn:target');parent.appendChild(node);parent=node;}
 assert.equal(parent.lookupNamespaceURI('q'),'urn:other');
 assert.equal(parent.lookupPrefix('urn:target'),'q');
 assert.equal(parent.lookupPrefix('urn:missing'),null);
});
