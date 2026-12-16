import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {runInNewContext} from 'node:vm';
import {createEnvironment} from '../src/runtime/index.mjs';
const html='http://www.w3.org/1999/xhtml';
const source=readFileSync(new URL('../scripts/rust-document-strict-probe.js',import.meta.url),'utf8');
const control=JSON.parse(readFileSync(new URL('./fixtures/rust-document-strict-chrome158.json',import.meta.url)));
for(const mode of ['chrome-158','spec']){
 test(`XML base lifecycle follows the reviewed Chrome/profile control in ${mode}`,()=>{
  assert.equal(createHash('sha256').update(source).digest('hex'),control.probeSha256);
  const {window,document}=createEnvironment(undefined,{domConformance:mode});
  const actual=JSON.parse(JSON.stringify(runInNewContext(source,{document,DOMParser:window.DOMParser}))).slice(11);
  const expected=structuredClone(control.result.slice(11));
  if(mode==='spec'){expected[3][2]=true;expected[5][2]=true;}
  assert.deepEqual(actual,expected);
 });
 test(`XML clone base uses private state and restores its fallback in ${mode}`,()=>{
  const {window}=createEnvironment(undefined,{domConformance:mode});
  const doc=new window.DOMParser().parseFromString(`<html xmlns="${html}"><head><base href="https://example.test/first/"/></head><body/></html>`,'application/xhtml+xml');
  let calls=0;
  for(const node of [doc,...doc.querySelectorAll('*')])for(const key of ['baseURI','URL','ownerDocument','localName','namespaceURI','getAttribute','__kids','__attrs'])Object.defineProperty(node,key,{configurable:true,get(){calls++;throw Error(key);}});
  const baseGetter=Object.getOwnPropertyDescriptor(window.Node.prototype,'baseURI').get;
  for(const deep of [false,true]){
   const copy=window.Node.prototype.cloneNode.call(doc,deep);
   assert.equal(baseGetter.call(copy),mode==='spec'||deep?'https://example.test/first/':'about:blank');
   if(deep){copy.documentElement.remove();assert.equal(baseGetter.call(copy),mode==='spec'?'https://example.test/first/':'about:blank');}
  }
  assert.equal(calls,0);
 });
}
