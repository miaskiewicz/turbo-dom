import {test} from 'node:test';
import assert from 'node:assert/strict';
import {EventTarget} from '../src/runtime/events.mjs';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';

test('signal option is read in Web IDL order for null and real listeners',()=>{
 for(const callback of [null,()=>{}]) {
  const target=new EventTarget(),calls=[];
  const options={get capture(){calls.push('capture');return false},get once(){calls.push('once');return false},get passive(){calls.push('passive');return false},get signal(){calls.push('signal');return undefined}};
  target.addEventListener('x',callback,options);assert.deepEqual(calls,['capture','once','passive','signal']);
  for(const signal of [null,0,1,'x',true,1n,Symbol('x'),()=>{}]) assert.throws(()=>target.addEventListener('x',callback,{signal}),TypeError);
  const marker=Error('signal getter');assert.throws(()=>target.addEventListener('x',callback,{get signal(){throw marker}}),e=>e===marker);
 }
});
test('signal conversion does not inspect a supplied object',()=>{
 let calls=0;const signal=new Proxy({}, {get(){calls++;throw Error('guest')},getPrototypeOf(){calls++;throw Error('guest')}});
 const target=new EventTarget();assert.throws(()=>target.addEventListener('x',()=>{},{signal}),TypeError);assert.equal(calls,0);
});

test('signal option conversion matches pinned Chrome for primitive values',()=>{
 const source=readFileSync(new URL('./fixtures/event-signal-option-control.js',import.meta.url),'utf8');
 const chrome=JSON.parse(readFileSync(new URL('./fixtures/event-signal-option-chrome158.json',import.meta.url),'utf8'));
 assert.equal(createHash('sha256').update(source).digest('hex'),chrome.probeSha256);
 assert.deepEqual(new Function(`return (${source})`)()(EventTarget),chrome.result);
});
