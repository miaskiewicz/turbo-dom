import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';

test('listener option union conversion matches pinned Chrome',()=>{
 const source=readFileSync(new URL('./fixtures/event-listener-union-control.js',import.meta.url),'utf8');
 const chrome=JSON.parse(readFileSync(new URL('./fixtures/event-listener-union-chrome158.json',import.meta.url),'utf8'));
 assert.equal(createHash('sha256').update(source).digest('hex'),chrome.probeSha256);
 const env=createEnvironment('<!doctype html><body></body>');
 try {assert.deepEqual(new Function(`return (${source})`)()(env.document,env.window.Event),chrome.result);} finally {env.reset();}
});
test('listener function options are dictionaries and errors retain identity',()=>{
 const env=createEnvironment('<!doctype html>');
 try {
  const target=env.document, marker=Error('capture'),options=()=>{};let calls=0;
  Object.defineProperty(options,'capture',{get(){calls++;throw marker}});
  assert.throws(()=>target.addEventListener('x',()=>{},options),e=>e===marker);
  assert.throws(()=>target.removeEventListener('x',()=>{},options),e=>e===marker);
  assert.equal(calls,2);
 } finally {env.reset();}
});
