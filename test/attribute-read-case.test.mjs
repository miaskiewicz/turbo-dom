import test from 'node:test';
import assert from 'node:assert/strict';
import {Document,Element} from '../src/runtime/dom.mjs';

test('attribute reads fold ASCII only for HTML elements in HTML documents',()=>{
 const xml=new Document(),html=xml.implementation.createHTMLDocument('');
 const xhtml=xml.createElementNS('http://www.w3.org/1999/xhtml','div');xhtml.setAttribute('ID','x');
 assert.equal(xhtml.getAttribute('ID'),'x');assert.equal(xhtml.getAttribute('id'),null);
 assert.equal(xhtml.hasAttribute('ID'),true);assert.equal(xhtml.hasAttribute('id'),false);
 html.adoptNode(xhtml);xhtml.setAttribute('id','y');
 assert.equal(xhtml.getAttribute('ID'),'y');assert.equal(xhtml.hasAttribute('ID'),true);
 const svg=html.createElementNS('http://www.w3.org/2000/svg','svg');svg.setAttribute('VIEWBOX','v');
 assert.equal(svg.getAttribute('VIEWBOX'),'v');assert.equal(svg.hasAttribute('viewbox'),false);
 const normal=html.createElement('div');normal.setAttribute('ÄID','v');assert.equal(normal.getAttribute('ÄID'),'v');assert.equal(normal.hasAttribute('ÄID'),true);assert.equal(normal.getAttribute('äid'),null);assert.equal(normal.hasAttribute('äid'),false);
});
test('attribute reads validate and convert before checking the new owner',()=>{
 const xml=new Document(),html=xml.implementation.createHTMLDocument(''),element=xml.createElementNS('http://www.w3.org/1999/xhtml','div');element.setAttribute('id','v');let calls=0;
 assert.equal(element.getAttribute({toString(){calls++;html.adoptNode(element);return 'ID';}}),'v');assert.equal(calls,1);
 assert.throws(()=>element.getAttribute(),TypeError);assert.throws(()=>element.hasAttribute(),TypeError);
 assert.throws(()=>element.getAttribute(Symbol()),TypeError);assert.throws(()=>element.hasAttribute(Symbol()),TypeError);
 for(const name of ['getAttribute','hasAttribute'])assert.throws(()=>Element.prototype[name].call({},{toString(){calls++;return'id';}}),TypeError);
 assert.equal(calls,1);
});

test('attribute reads ignore a replaced String lowercase method',()=>{
 const html=new Document().implementation.createHTMLDocument(''),element=html.createElement('div');element.setAttribute('ID','x');
 const old=String.prototype.toLowerCase;let calls=0,value,present;
 try {String.prototype.toLowerCase=()=>{calls++;throw Error('guest');};value=element.getAttribute('ID');present=element.hasAttribute('ID');}
 finally {String.prototype.toLowerCase=old;}
 assert.equal(value,'x');assert.equal(present,true);assert.equal(calls,0);
});


test('attribute reads treat malformed names as absent without throwing',()=>{
 const html=new Document().implementation.createHTMLDocument(''),element=html.createElement('div');
 element.setAttribute('id','kept');
 for(const name of ['bad/name','BAD/name','bad name','BAD name','']) {
  assert.equal(element.getAttribute(name),null,name);
  assert.equal(element.hasAttribute(name),false,name);
 }
 assert.equal(element.getAttribute('ID'),'kept');
});
