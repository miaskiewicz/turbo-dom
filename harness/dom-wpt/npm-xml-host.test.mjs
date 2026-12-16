import { test } from 'node:test';
import assert from 'node:assert/strict';
import { SaxesParser } from 'saxes';
import { createXmlEnvironment } from './npm-xml-host.mjs';

test('XML host creates namespaced npm nodes and a matching Window',()=>{
 const xml='<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml" xmlns:q="urn:q"><body><q:item id="v" q:a="v"><![CDATA[x]]>a&amp;b<!--c--><?pi data?></q:item></body></html>';
 const env=createXmlEnvironment(xml,'application/xhtml+xml','http://localhost/x.xhtml',SaxesParser),doc=env.document,node=doc.body.firstElementChild;
 assert.equal(doc.contentType,'application/xhtml+xml');assert.equal(doc.defaultView,env.window);assert.equal(env.window.document,doc);
 assert.equal(doc.documentElement.nodeName,'html');assert.equal(doc.body.localName,'body');assert.equal(node.namespaceURI,'urn:q');assert.equal(node.getAttribute('id'),'v');
 assert.equal(node.getAttributeNodeNS('urn:q','a').prefix,'q');assert.equal(doc.documentElement.getAttributeNodeNS('http://www.w3.org/2000/xmlns/','q').value,'urn:q');
 assert.deepEqual(Array.from(node.childNodes,n=>[n.nodeType,n.nodeName,n.nodeValue]),[[4,'#cdata-section','x'],[3,'#text','a&b'],[8,'#comment','c'],[7,'pi','data']]);
 env.reset();
});
test('XML host preserves a bare doctype',()=>{
 const env=createXmlEnvironment('<!DOCTYPE html><html/>','application/xml','http://localhost/x.xml',SaxesParser);
 assert.equal(env.document.doctype.name,'html');assert.deepEqual(Array.from(env.document.childNodes,n=>n.nodeType),[10,1]);env.reset();
});
test('XML internal subset comments stay inside the doctype',()=>{
 const env=createXmlEnvironment('<!DOCTYPE html [<!--inside-->]><html/>','application/xml','http://localhost/x.xml',SaxesParser);
 assert.deepEqual(Array.from(env.document.childNodes,n=>n.nodeType),[10,1]);
 assert.equal(env.document.documentElement.previousSibling,env.document.doctype);env.reset();
});
test('XML host keeps SVG MIME and child namespace through mutation',()=>{
 const env=createXmlEnvironment('<svg xmlns="http://www.w3.org/2000/svg"><text/></svg>','image/svg+xml','http://localhost/x.svg',SaxesParser);
 assert.equal(env.document.contentType,'image/svg+xml');
 const root=env.document.documentElement;
 root.appendChild(env.document.createElementNS(root.namespaceURI,'g'));
 assert.equal(root.childElementCount,2);assert.equal(root.lastChild.namespaceURI,root.namespaceURI);env.reset();
});
test('XML host rejects complex DTD, malformed data and excessive input',()=>{
 for(const source of ['<!DOCTYPE x><x/>','<!DOCTYPE html [<!ENTITY x "y">]><html/>','<!DOCTYPE html SYSTEM "x"><html/>','<x>','<x>&unknown;</x>']) assert.throws(()=>createXmlEnvironment(source,'application/xml','http://localhost/x.xml',SaxesParser));
 assert.throws(()=>createXmlEnvironment('x'.repeat(1_000_001),'application/xml','http://localhost/x.xml',SaxesParser),/limit/);
 assert.throws(()=>createXmlEnvironment('<x/>','text/html','http://localhost/x',SaxesParser),/MIME/);
});
