import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';
test('StaticRange state, conversion and interfaces match Chrome',()=>{
 const source=readFileSync(new URL('./fixtures/static-range-probe.js',import.meta.url),'utf8'),chrome=JSON.parse(readFileSync(new URL('./fixtures/static-range-chrome158.json',import.meta.url),'utf8'));
 assert.equal(chrome.chromeSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');assert.equal(createHash('sha256').update(source).digest('hex'),chrome.probeSha256);
 const a=createEnvironment('<!doctype html><body></body>'),b=createEnvironment('<!doctype html><body></body>');try{assert.deepEqual(new Function(`return (${source})`)()(a.document,b.document),chrome.result);}finally{a.reset();b.reset();}
});
