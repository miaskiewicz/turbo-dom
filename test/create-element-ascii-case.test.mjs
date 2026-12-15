import test from 'node:test';
import assert from 'node:assert/strict';
import {Document} from '../src/runtime/dom.mjs';

test('createElement folds ASCII only in HTML documents',()=>{
 const xml=new Document(),html=xml.implementation.createHTMLDocument('');
 for(const [input,expected] of [['DIV','div'],['ÄID','Äid'],['Ä','Ä'],['div','div'],['A=B','a=b'],['a=b','a=b']])assert.equal(html.createElement(input).localName,expected,input);
 assert.equal(xml.createElement('ÄID').localName,'ÄID');
 assert.equal(html.createElementNS('http://www.w3.org/1999/xhtml','ÄID').localName,'ÄID');
});
test('HTML element creation ignores a replaced lowercase method',()=>{
 const html=new Document().implementation.createHTMLDocument(''),old=String.prototype.toLowerCase;let calls=0,element;
 try {String.prototype.toLowerCase=()=>{calls++;throw Error('guest');};element=html.createElement('ÄID');}
 finally {String.prototype.toLowerCase=old;}
 assert.equal(element.localName,'Äid');assert.equal(calls,0);
});
