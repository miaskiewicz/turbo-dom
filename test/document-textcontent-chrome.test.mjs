import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createEnvironment} from '../src/runtime/index.mjs';

test('document and doctype textContent match Chrome',()=>{
  const expected=JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-document-textcontent/doc-textcontent-chrome.json',import.meta.url),'utf8')).result;
  const {document,window}=createEnvironment(),d=document.implementation.createHTMLDocument(),t=d.doctype,descriptor=Object.getOwnPropertyDescriptor(window.Node.prototype,'textContent'),out=[];
  for(const x of [d,t]){let calls=0,before=x.nodeType===9?x.documentElement:null,initial=x.textContent;x.textContent={toString(){calls++;return 'changed'}};let after=x.textContent;out.push({initial,after,calls,unchanged:!before||x.documentElement===before,own:Object.hasOwn(Object.getPrototypeOf(x),'textContent')});}
  const errors=[];for(const f of [()=>descriptor.get.call({}),()=>descriptor.set.call({},'x'),()=>{d.textContent=Symbol()}])try{f();errors.push(null)}catch(e){errors.push(e.name)}
  assert.deepEqual({out,errors},expected);
});
