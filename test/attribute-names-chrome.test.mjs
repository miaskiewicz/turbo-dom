import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';
test('createAttribute name grammar and conversion match Chrome',()=>{
 const source=readFileSync(new URL('./fixtures/attribute-names-probe.js',import.meta.url),'utf8'),chrome=JSON.parse(readFileSync(new URL('./fixtures/attribute-names-chrome158.json',import.meta.url),'utf8'));
 assert.equal(chrome.chromeSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');assert.equal(createHash('sha256').update(source).digest('hex'),chrome.probeSha256);
 const env=createEnvironment('<!doctype html><body></body>');try{assert.deepEqual(new Function('document','Document',`return (${source})(document)`)(env.document,env.window.Document),chrome.result);}finally{env.reset();}
});
test('createAttribute ignores page-patched string intrinsics',()=>{
 const env=createEnvironment('<!doctype html><body></body>');const originalCode=String.prototype.charCodeAt,originalFrom=String.fromCharCode,originalApply=Reflect.apply;let calls=0,attribute;
 try {
  String.prototype.charCodeAt=function(){calls++;throw Error('guest');};String.fromCharCode=function(){calls++;throw Error('guest');};Reflect.apply=function(){calls++;throw Error('guest');};
  attribute=env.document.createAttribute('AÉ0');
 } finally {String.prototype.charCodeAt=originalCode;String.fromCharCode=originalFrom;Reflect.apply=originalApply;env.reset();}
 assert.equal(attribute.name,'aÉ0');assert.equal(calls,0);
});
