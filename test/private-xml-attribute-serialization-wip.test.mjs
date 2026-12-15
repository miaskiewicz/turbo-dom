import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';
const XMLNS='http://www.w3.org/2000/xmlns/';
const XML='http://www.w3.org/XML/1998/namespace';
const setup=()=>{const {document}=createEnvironment();return document.implementation.createDocument(null,'root');};

test('XML attribute bindings stay in scope and leave attribute metadata intact',()=>{
 const doc=setup(),root=doc.documentElement,child=doc.createElement('child'),sibling=doc.createElement('sibling');
 root.setAttributeNS('urn:a','p:x','A');child.setAttributeNS('urn:a','q:x','B');sibling.setAttributeNS('urn:b','p:x','C');root.append(child,sibling);
 assert.equal(root.outerHTML,'<root xmlns:p="urn:a" p:x="A"><child p:x="B"/><sibling xmlns:ns1="urn:b" ns1:x="C"/></root>');
 assert.equal(child.getAttributeNodeNS('urn:a','x').name,'q:x');
 assert.equal(child.outerHTML,'<child xmlns:q="urn:a" q:x="B"/>');
 assert.equal(root.attributes.length,1);assert.equal(root.hasAttribute('xmlns:p'),false);
});
test('XML attribute fixup honors explicit declarations and reserves generated prefixes',()=>{
 const doc=setup(),root=doc.documentElement;
 root.setAttributeNS('urn:a','p:x','A');root.setAttributeNS(XMLNS,'xmlns:p','urn:b');root.setAttributeNS(XMLNS,'xmlns:ns1','urn:reserved');
 root.setAttributeNS('urn:c','x','C');root.setAttributeNS('urn:b','q:y','B');root.setAttributeNS(XML,'bad:lang','en');
 root.setAttributeNS(XMLNS,'xmlns','urn:default');
 assert.equal(root.outerHTML,'<root xmlns:ns2="urn:a" ns2:x="A" xmlns:p="urn:b" xmlns:ns1="urn:reserved" xmlns:ns3="urn:c" ns3:x="C" p:y="B" xml:lang="en"/>');
});
test('XML namespace bindings use private data and escape generated declarations',()=>{
 const doc=setup(),root=doc.documentElement,a=doc.createElement('a'),b=doc.createElement('b');
 a.setAttributeNS('urn:a&"','__proto__:x','<');a.setAttributeNS('urn:a&"','__proto__:y','>');
 b.setAttributeNS('urn:b','__proto__:x','B');root.append(a,b);
 Object.defineProperty(a,'__attrs',{value:[]});
 assert.equal(root.outerHTML,'<root><a xmlns:__proto__="urn:a&amp;&quot;" __proto__:x="&lt;" __proto__:y="&gt;"/><b xmlns:__proto__="urn:b" __proto__:x="B"/></root>');
});
test('XML namespace fixup preserves parsed xlink semantics',()=>{
 const {document,window}=createEnvironment('<body><svg><use xlink:href="#target"></use></svg></body>');
 const use=document.querySelector('use');
 assert.equal(new window.XMLSerializer().serializeToString(use),'<use xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" xlink:href="#target"/>');
 assert.equal(use.outerHTML,'<use xlink:href="#target"></use>');
});
