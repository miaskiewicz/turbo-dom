import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {runInNewContext} from 'node:vm';
import {createEnvironment} from '../src/runtime/index.mjs';
const probe=readFileSync(new URL('./fixtures/pi-current-standard.js',import.meta.url),'utf8');
for(const mode of ['chrome-158','spec'])test(`PI current standards preserve ${mode} mode`,()=>{
 const {window}=createEnvironment(undefined,{domConformance:mode});
 assert.equal(runInNewContext(`(${probe})(globalThis,${mode==='spec'})`,{document:window.document,DOMParser:window.DOMParser,MutationObserver:window.MutationObserver}),mode==='spec'?24:20);
});

test('PI adoption reparses whitespace under its private owning mode',()=>{
 const chrome=createEnvironment().document,spec=createEnvironment(undefined,{domConformance:'spec'}).document;
 const pi=spec.createProcessingInstruction('x','a="x\ty"');
 assert.equal(pi.getAttribute('a'),'x\ty');
 Object.defineProperty(pi,'ownerDocument',{value:spec,configurable:true});
 chrome.adoptNode(pi);assert.equal(pi.getAttribute('a'),'x y');
 spec.adoptNode(pi);assert.equal(pi.getAttribute('a'),'x\ty');
 pi.setAttribute('a','\u00a0');
 assert.equal(pi.data,'a="\u00a0"');
 chrome.adoptNode(pi);pi.setAttribute('a','\u00a0');
 assert.equal(pi.data,'a="&nbsp;"');
});

test('PI Chrome whitespace surface matches pinned direct control',()=>{
 const evidence=new URL('../docs/evidence/dom-conformance-v0.8.11/pi-current-standard/chrome158-v1.json',import.meta.url);
 const control=JSON.parse(readFileSync(evidence,'utf8'));
 const source=readFileSync(new URL('../scripts/pi-current-standard-probe.js',import.meta.url),'utf8');
 assert.equal(control.browser,'158.0.8127.88');
 assert.equal(control.probeSha256,createHash('sha256').update(source).digest('hex'));
 const {document,window}=createEnvironment();
 const actual=runInNewContext(source,{document,DOMParser:window.DOMParser});
 assert.deepEqual(JSON.parse(JSON.stringify(actual)),control.result);
});
