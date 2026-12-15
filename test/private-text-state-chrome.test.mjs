import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';
test('private text value and selection state match Chrome',()=>{
 const source=readFileSync(new URL('./fixtures/private-text-state-probe.js',import.meta.url),'utf8'),chrome=JSON.parse(readFileSync(new URL('./fixtures/private-text-state-chrome158.json',import.meta.url),'utf8'));
 assert.equal(chrome.chromeSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');assert.equal(createHash('sha256').update(source).digest('hex'),chrome.probeSha256);
 const a=createEnvironment('<!doctype html><body></body>'),b=createEnvironment('<!doctype html><body></body>');try{assert.deepEqual(new Function(`return (${source})`)()(a.document,b.document),chrome.result);}finally{a.reset();b.reset();}
});
test('private text value state ignores patched WeakMap methods',()=>{
 const env=createEnvironment('<!doctype html><body><input></body>'),input=env.document.querySelector('input');input.value='old';let calls=0,value,start,end;
 const get=WeakMap.prototype.get,set=WeakMap.prototype.set;
 try {WeakMap.prototype.get=WeakMap.prototype.set=function(){calls++;throw Error('guest')};input.value='safe';value=input.value;start=input.selectionStart;end=input.selectionEnd;}
 finally {WeakMap.prototype.get=get;WeakMap.prototype.set=set;env.reset();}
 assert.deepEqual([value,start,end,calls],['safe',4,4,0]);
});
test.todo('cloned text controls retain edited value like Chrome (pre-existing gap)',()=>{
 const source=readFileSync(new URL('./fixtures/text-clone-probe.js',import.meta.url),'utf8'),chrome=JSON.parse(readFileSync(new URL('./fixtures/text-clone-chrome158.json',import.meta.url),'utf8'));
 assert.equal(createHash('sha256').update(source).digest('hex'),chrome.probeSha256);const env=createEnvironment('<!doctype html><body></body>');
 try{assert.deepEqual(new Function(`return (${source})`)()(env.document),chrome.result);}finally{env.reset();}
});
