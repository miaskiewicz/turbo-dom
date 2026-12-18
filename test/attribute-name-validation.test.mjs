import test from 'node:test';
import assert from 'node:assert/strict';
import {Document,Element,MutationObserver} from '../src/runtime/dom.mjs';

test('attribute methods validate names and required arguments before mutation',()=>{
 const doc=new Document(),el=doc.createElement('x');let calls=0;
 for(const name of ['', 'a b','a=b','a\0','a/b','a>b']) {
  assert.throws(()=>el.setAttribute(name,'v'),error=>error.name==='InvalidCharacterError');
  assert.throws(()=>el.toggleAttribute(name,false),error=>error.name==='InvalidCharacterError');
 }
 for(const name of ['1','<','a:','\ud800','Ω','a"'])assert.doesNotThrow(()=>el.setAttribute(name,'v'));
 assert.throws(()=>el.setAttribute(),TypeError);assert.throws(()=>el.setAttribute('x'),TypeError);
 assert.throws(()=>el.toggleAttribute(),TypeError);
 assert.throws(()=>Element.prototype.setAttribute.call({},{toString(){calls++;return'x';}},'v'),TypeError);
 assert.throws(()=>Element.prototype.toggleAttribute.call({},{toString(){calls++;return'x';}}),TypeError);
 assert.equal(calls,0);
});
test('setAttribute converts both arguments before validating the name',()=>{
 const el=new Document().createElement('x'),log=[];
 assert.throws(()=>el.setAttribute({toString(){log.push('name');return'';}},{toString(){log.push('value');return'v';}}),error=>error.name==='InvalidCharacterError');
 assert.deepEqual(log,['name','value']);
 assert.throws(()=>el.setAttribute('',Symbol('value')),TypeError);
 assert.throws(()=>el.setAttribute({toString(){log.push('missing');return'x';}}),TypeError);
 assert.deepEqual(log,['name','value']);
});

test('setAttribute folds ASCII only on HTML elements in HTML documents',()=>{
 const xml=new Document(),html=xml.implementation.createHTMLDocument('');
 const xhtml=xml.createElementNS('http://www.w3.org/1999/xhtml','div');
 xhtml.setAttribute('ID','x');assert.deepEqual(xhtml.getAttributeNames(),['ID']);
 html.adoptNode(xhtml);xhtml.setAttribute('CLASS','x');assert.deepEqual(xhtml.getAttributeNames(),['ID','class']);
 const nonAscii=html.createElement('div');nonAscii.setAttribute('ÄID','x');assert.deepEqual(nonAscii.getAttributeNames(),['Äid']);
 const svg=html.createElementNS('http://www.w3.org/2000/svg','svg');svg.setAttribute('VIEWBOX','x');assert.deepEqual(svg.getAttributeNames(),['VIEWBOX']);
});
test('toggleAttribute converts force as a Web IDL boolean',()=>{
 const el=new Document().createElement('x');
 assert.equal(el.toggleAttribute('a',1),true);assert.equal(el.hasAttribute('a'),true);
 assert.equal(el.toggleAttribute('a',0),false);assert.equal(el.hasAttribute('a'),false);
 assert.equal(el.toggleAttribute('a',{}),true);
});
test('setAttribute uses owner after value conversion adopts the element',()=>{
 const xml=new Document(),html=xml.implementation.createHTMLDocument(''),element=xml.createElementNS('http://www.w3.org/1999/xhtml','div');
 element.setAttribute('ID',{toString(){html.adoptNode(element);return 'v';}});
 assert.deepEqual(element.getAttributeNames(),['id']);
});

test('bounded name cache handles prototype keys, eviction and long names',()=>{
 const doc=new Document(),el=doc.createElement('x');
 for(const name of ['__proto__','constructor','toString']) {el.setAttribute(name,'v');assert.equal(el.getAttribute(name),'v');}
 for(let i=0;i<270;i++)el.setAttribute(`data-${i}`,'x');
 const long='a'.repeat(129);el.setAttribute(long,'v');assert.equal(el.getAttribute(long),'v');
 assert.throws(()=>el.setAttribute(long+' ','v'),error=>error.name==='InvalidCharacterError');
 el.setAttribute('data-state','first');el.setAttribute('data-state','next');assert.equal(el.getAttribute('data-state'),'next');
});
test('cache eviction ignores a replaced Object.create',()=>{
 const el=new Document().createElement('x'),old=Object.create;let calls=0;
 try {Object.create=()=>{calls++;throw Error('guest');};for(let i=0;i<270;i++)el.setAttribute(`data-evict-${i}`,'x');}
 finally {Object.create=old;}
 assert.equal(calls,0);assert.equal(el.getAttribute('data-evict-269'),'x');
});

test('toggleAttribute preserves XHTML name case and ignores overridden methods',()=>{
 const doc=new Document(),element=doc.createElementNS('http://www.w3.org/1999/xhtml','div');let calls=0;
 element.setAttribute('ID','v');
 for(const name of ['hasAttribute','setAttribute','removeAttribute'])Object.defineProperty(element,name,{configurable:true,get(){calls++;throw Error('guest');}});
 assert.equal(element.toggleAttribute('ID',true),true);assert.deepEqual(element.getAttributeNames(),['ID']);
 assert.equal(element.toggleAttribute('ID',false),false);assert.deepEqual(element.getAttributeNames(),[]);
 assert.equal(element.toggleAttribute('ID'),true);assert.deepEqual(element.getAttributeNames(),['ID']);
 assert.equal(calls,0);
});


test('toggleAttribute removes only the first matching qualified name',()=>{
 const el=new Document().createElement('x');
 el.setAttributeNS('urn:a','p:id','a');el.setAttributeNS('urn:b','p:id','b');
 const observer=new MutationObserver(()=>{});observer.observe(el,{attributes:true,attributeOldValue:true});
 assert.equal(el.toggleAttribute('p:id',false),false);
 assert.deepEqual(Array.from(el.attributes,a=>[a.name,a.namespaceURI,a.value]),[['p:id','urn:b','b']]);
 assert.deepEqual(observer.takeRecords().map(r=>[r.type,r.attributeName,r.attributeNamespace,r.oldValue]),[['attributes','id','urn:a','a']]);
});

test('toggleAttribute uses the new owner after name conversion adopts the element',()=>{
 const xml=new Document(),html=xml.implementation.createHTMLDocument(''),element=xml.createElementNS('http://www.w3.org/1999/xhtml','div');let calls=0;
 element.setAttribute('ID','x');
 const result=element.toggleAttribute({toString(){calls++;html.adoptNode(element);return 'ID';}});
 assert.equal(result,true);assert.equal(calls,1);assert.deepEqual(element.getAttributeNames(),['ID','id']);
});
