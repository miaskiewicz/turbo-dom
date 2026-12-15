import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createEnvironment,getParser,setParser} from '../src/runtime/index.mjs';
import {Buffer as DomBuffer} from '../src/runtime/buffer.mjs';

test('createHTMLDocument title values match pinned Chrome',()=>{
 const expected=JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-createhtmldocument-title/createhtmldoc-title-chrome.json',import.meta.url),'utf8')).result;
 for(const row of expected.rows)delete row.title;
 const {document,window}=createEnvironment(),impl=document.implementation,rows=[];
 for(const value of [undefined,'',null,'a\r\rb','  a \t b \r  ','<x>&','\ud800']){const d=impl.createHTMLDocument(value),title=d.head.firstChild;rows.push({input:value===undefined?'undefined':String(value),count:d.head.childNodes.length,data:title?title.firstChild?.data??null:null,textCount:title?title.childNodes.length:null,body:d.body.childNodes.length})}
 let calls=0,d=impl.createHTMLDocument({toString(){calls++;return '<x>\r'}}),seen=d.head.firstChild.firstChild.data,errors=[];
 for(const f of [()=>impl.createHTMLDocument(Symbol()),()=>window.DOMImplementation.prototype.createHTMLDocument.call({}, {toString(){throw Error('wrong')}}),()=>impl.createHTMLDocument({toString(){throw Error('convert')}})])try{f();errors.push(null)}catch(e){errors.push([e.name,e.message==='convert'])}
 assert.deepEqual({rows,calls,seen,errors},expected);
});

test('createHTMLDocument avoids guest tree hooks during construction',()=>{
 const {document,window}=createEnvironment(),impl=document.implementation;
 const fields=[[window.Document.prototype,'__nodeAt'],[window.Document.prototype,'head'],[window.Document.prototype,'__version'],[window.Node.prototype,'__children'],[window.Element.prototype,'appendChild'],[window.Node.prototype,'__idx'],[window.Node.prototype,'__kids'],[window.Node.prototype,'parentNode'],[window.Node.prototype,'ownerDocument'],[window.Element.prototype,'__idx'],[window.Element.prototype,'__kids'],[window.Element.prototype,'parentNode'],[window.Element.prototype,'ownerDocument'],[window.Element.prototype,'__attrIdx'],[window.Document.prototype,'__buf'],[window.Document.prototype,'__cache'],[Array.prototype,Symbol.iterator]];
 const old=fields.map(([obj,key])=>Object.getOwnPropertyDescriptor(obj,key));let calls=0,doc,error;
 try {for(let i=0;i<fields.length;i++)Object.defineProperty(fields[i][0],fields[i][1],{configurable:true,get(){calls++;throw Error('guest hook')}});try{doc=impl.createHTMLDocument('x\r')}catch(e){error=e;}}
 finally {for(let i=0;i<fields.length;i++){const obj=fields[i][0],key=fields[i][1];if(old[i])Object.defineProperty(obj,key,old[i]);else delete obj[key]}}
 assert.equal(error,undefined);assert.equal(calls,0);assert.equal(doc.head.firstChild.firstChild.data,'x\r');
});

test('plain and exact title paths preserve text and selector state',()=>{
 const expected=JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-createhtmldocument-title/createhtml-fast-chrome.json',import.meta.url),'utf8')).result;
 const {document}=createEnvironment(),values=[undefined,'','plain > "x"','\n\t\f','\u2028','a\rb','a\0b','<x>&amp;','\ud800','\udc00','\ud83d\ude00'];
 const actual=values.map(value=>{const doc=document.implementation.createHTMLDocument(value),title=doc.head.firstElementChild;return [value===undefined?'undefined':value,title?.firstChild?.data??null,title?.childNodes.length??null,title?doc.querySelector('title:empty')===title:null,title?doc.querySelector('title:not(:empty)')===title:null]});
 assert.deepEqual(actual,expected);
});


test('invalid title parser result fails without exposing a partial document',()=>{
 const {document}=createEnvironment(),impl=document.implementation,original=getParser();let observed;
 try {
  const changes=[...([0,2,3,4].map(index=>soa=>{soa.nodeType[index]=3;})),...([2,3,4].flatMap(index=>[2,255].map(value=>soa=>{soa.ns[index]=value;}))),...([2,3,4].map(index=>soa=>{soa.tagId[index]=soa.tagId[index===2?3:2];}))];
  for(const change of changes) {
   const malformed={...original,parseBuffer(source){const soa=new DomBuffer(original.parseBuffer(source)).soa;change(soa);return soa;}};
   setParser(malformed);assert.throws(()=>{observed=impl.createHTMLDocument('<x>')},/Invalid HTML parser result/);assert.equal(observed,undefined);
  }
 } finally {setParser(original);}
 assert.equal(impl.createHTMLDocument('<x>').head.firstChild.textContent,'<x>');
});

test('exact title retains text and CSS state after adoption and reset',()=>{
 const env=createEnvironment(),doc=env.document.implementation.createHTMLDocument('<x>'),title=doc.head.firstElementChild;
 assert.equal(doc.querySelector('title:not(:empty)'),title);
 const other=createEnvironment();try {other.document.adoptNode(title);other.document.body.appendChild(title);assert.equal(title.firstChild.data,'<x>');assert.equal(other.document.querySelector('title:not(:empty)'),title);assert.equal(other.document.querySelector('title:empty'),null);env.reset();assert.equal(title.firstChild.data,'<x>');assert.equal(other.document.querySelector('title:not(:empty)'),title);}
 finally {other.reset();}
});

test('namespace array accessors are rejected without invoking them',()=>{
 const {document}=createEnvironment(),impl=document.implementation,original=getParser();let calls=0;
 const malformed={...original,parseBuffer(source){const soa=new DomBuffer(original.parseBuffer(source)).soa;soa.ns=Array.from(soa.ns);Object.defineProperty(soa.ns,'3',{configurable:true,get(){calls++;throw Error('guest namespace')}});return soa;}};
 try {setParser(malformed);assert.throws(()=>impl.createHTMLDocument('<x>'),/Invalid HTML parser result/);assert.equal(calls,0);}
 finally {setParser(original);}
});


test('fallback tree state uses private storage',()=>{
 const {document}=createEnvironment(),doc=document.implementation.createHTMLDocument('x\r'),title=doc.head.firstElementChild,child=title.firstChild;
 for(const [object,names] of [[doc,['__buf','__cache','__version']],[title,['__idx','__kids','parentNode','ownerDocument']],[child,['parentNode','ownerDocument']]]) {
  for(const name of names) assert.equal(Object.hasOwn(object,name),false,`${name} unexpectedly own`);
 }
 const attrIndex=Object.getOwnPropertyDescriptor(title,'__attrIdx');assert.ok(attrIndex && attrIndex.writable);
 assert.equal(child.parentNode,title);assert.equal(child.ownerDocument,doc);assert.equal(child.data,'x\r');
});

test('createHTMLDocument invalidates document selector results after mutation',()=>{
 const {document}=createEnvironment(),doc=document.implementation.createHTMLDocument('x'),base=doc.createElement('base');
 assert.equal(doc.querySelectorAll('base').length,0);doc.head.append(base);assert.equal(doc.querySelectorAll('base').length,1);base.remove();assert.equal(doc.querySelectorAll('base').length,0);
});
