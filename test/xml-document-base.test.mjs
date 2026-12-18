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
 test(`active empty and invalid bases precede the XML clone override in ${mode}`,()=>{
  const probe=readFileSync(new URL('../scripts/xml-clone-base-priority-probe.js',import.meta.url),'utf8');
  const recorded=JSON.parse(readFileSync(new URL('./fixtures/xml-clone-base-priority-chrome158-v1.json',import.meta.url)));
  assert.equal(createHash('sha256').update(probe).digest('hex'),recorded.probeSha256);
  assert.equal(recorded.browser,'158.0.8127.88');
  const {window,document}=createEnvironment(undefined,{domConformance:mode});
  const actual=JSON.parse(JSON.stringify(runInNewContext(probe,{document,DOMParser:window.DOMParser})));
  const expected=structuredClone(recorded.result);
  if(mode==='spec')for(const i of [7,9,11])expected.rows[i][1]='https://example.test/first/';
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
   Object.defineProperty(copy,'URL',{configurable:true,get(){calls++;throw Error('URL');}});
   assert.equal(baseGetter.call(copy),mode==='spec'||deep?'https://example.test/first/':'about:blank');
   if(deep){copy.documentElement.remove();assert.equal(baseGetter.call(copy),mode==='spec'?'https://example.test/first/':'about:blank');}
  }
  assert.equal(calls,0);
 });
}
