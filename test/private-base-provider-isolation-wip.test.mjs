import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';
import {installDocumentBaseIntrinsics} from '../src/runtime/url-reflection.mjs';

test('native base lifecycle never calls a replacement host provider',()=>{
 const {document}=createEnvironment('<!doctype html><head></head><body></body>',{url:'https://example.test/a'});
 let calls=0;const bad=()=>{calls++;throw Error('host reader');};
 installDocumentBaseIntrinsics(bad,bad,bad,bad,bad,bad,bad);
 const element=document.createElement('base');element.setAttribute('href','/safe/');document.head.append(element);
 assert.equal(document.baseURI,'https://example.test/safe/');element.remove();assert.equal(document.baseURI,'https://example.test/a');assert.equal(calls,0);
});
