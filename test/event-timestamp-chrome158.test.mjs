import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {createEnvironment,setClock} from '../src/runtime/index.mjs';

test('Event timestamp matches pinned Chrome timing and descriptor control',()=>{
 const source=readFileSync(new URL('./fixtures/event-timestamp-control.js',import.meta.url),'utf8');
 const chrome=JSON.parse(readFileSync(new URL('./fixtures/event-timestamp-chrome158.json',import.meta.url),'utf8'));
 assert.equal(createHash('sha256').update(source).digest('hex'),chrome.probeSha256);
 const env=createEnvironment('<!doctype html><body></body>');
 try {assert.deepEqual(new Function(`return (${source})`)()(env.window),chrome.result);} finally {env.reset();}
});
test('Event timestamp uses the configured clock once after conversion and remains fixed',()=>{
 const env=createEnvironment('<!doctype html><body></body>');let clock=10,calls=0;
 try {
  setClock(()=>{calls++;return clock});
  const event=new env.window.Event({toString(){clock=20;return 'x'}},{get bubbles(){clock=30;return true}});
  assert.equal(event.timeStamp,30);assert.equal(calls,1);clock=50;event.initEvent('y');assert.equal(event.timeStamp,30);
  const next=new env.window.Event('z');assert.equal(next.timeStamp,50);assert.equal(calls,2);
  const other=createEnvironment('<!doctype html>');
  try {assert.equal(new other.window.Event('z').timeStamp,50);assert.equal(calls,3);} finally {other.reset();}
  for(const value of [NaN,Infinity,'invalid']) {setClock(()=>value);assert.equal(Number.isFinite(new env.window.Event('x').timeStamp),true);}
  setClock(()=>{throw Error('clock')});assert.equal(Number.isFinite(new env.window.Event('x').timeStamp),true);
  setClock(null);assert.ok(new env.window.Event('x').timeStamp>=0);
 } finally {setClock(null);env.reset();}
});
test('Event timestamp ignores later host performance method changes',()=>{
 const env=createEnvironment('<!doctype html><body></body>'),perf=globalThis.performance,old=Object.getOwnPropertyDescriptor(perf,'now');let calls=0;
 try {Object.defineProperty(perf,'now',{configurable:true,value(){calls++;throw Error('guest')}});assert.equal(Number.isFinite(new env.window.Event('x').timeStamp),true);assert.equal(calls,0);}
 finally {if(old)Object.defineProperty(perf,'now',old);else delete perf.now;env.reset();}
});

test('Event timestamp handles absent or invalid host clocks',()=>{
 const module=new URL('../src/runtime/events.mjs',import.meta.url).href;
 for(const body of ["globalThis.performance=undefined", "globalThis.performance={now(){return Infinity}}", "globalThis.performance={now(){throw Error('clock')}}"]) {
  const code=`${body};const {Event}=await import(${JSON.stringify(module)});const value=new Event('x').timeStamp;process.stdout.write(JSON.stringify({finite:Number.isFinite(value),value}));`;
  const child=spawnSync(process.execPath,['--input-type=module','-e',code],{encoding:'utf8'});assert.equal(child.status,0,child.stderr);const output=JSON.parse(child.stdout);assert.equal(output.finite,true);if(body.includes('performance=undefined'))assert.ok(output.value>0);else assert.equal(output.value,0);
 }
});
