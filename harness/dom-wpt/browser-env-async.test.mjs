import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { makeAsyncProbe } from './browser-env-async.mjs';

const harness = `
let result, complete, pending=0, ended=false;
function setup() {}
function add_result_callback(fn){result=fn}
function add_completion_callback(fn){complete=fn}
function finish(){if(ended && !pending)complete([],{status:0})}
function test(fn,name){try{fn();result({name,status:0})}catch(e){result({name,status:1,message:String(e)})}}
function async_test(fn,name){pending++;fn({done(){pending--;result({name,status:0});finish()}})}
function done(){ended=true;finish()}
`;

test('native scheduler preserves timer order, cancellation and nested microtasks', {skip:!process.env.WPT_ASYNC_PROBE}, () => {
  const root=mkdtempSync(join(tmpdir(),'wpt-async-native-'));
  try {
    const source=`
      async_test(t=>{
        const log=[];
        const cancelled=setTimeout(()=>log.push('cancelled'),1);clearTimeout(cancelled);
        setTimeout(()=>{log.push('timer1');Promise.resolve().then(()=>{log.push('micro1');Promise.resolve().then(()=>log.push('micro2'))})},2);
        setTimeout(()=>{if(log.join(',')!=='timer1,micro1,micro2')throw Error(log.join(','));t.done()},3);
      },'task ordering');
    `;
    const path=join(root,'probe.js');writeFileSync(path,makeAsyncProbe([harness,source]));
    const run=spawnSync(process.env.WPT_ASYNC_PROBE,[path],{encoding:'utf8',timeout:15000});
    assert.equal(run.status,0,run.stderr);
    const data=JSON.parse(run.stdout);
    assert.deepEqual(data.results.map(({name,status})=>[name,status]),[['task ordering',0]]);
    assert.equal(data.complete.status,0);
  } finally {rmSync(root,{recursive:true,force:true})}
});

test('native scheduler refuses incomplete virtual timers', {skip:!process.env.WPT_ASYNC_PROBE}, () => {
  const root=mkdtempSync(join(tmpdir(),'wpt-async-limit-'));
  try {
    const path=join(root,'probe.js');writeFileSync(path,makeAsyncProbe([harness,`async_test(t=>setTimeout(()=>t.done(),6000),'late')`]));
    const run=spawnSync(process.env.WPT_ASYNC_PROBE,[path],{encoding:'utf8',timeout:15000});
    assert.equal(run.status,0,run.stderr);
    const result=JSON.parse(run.stdout);
    assert.equal(result.outcome,'harness-error');assert.match(result.reason,/incomplete|budget/);
    assert.equal(result.complete,null);assert.deepEqual(result.results,[]);
  } finally {rmSync(root,{recursive:true,force:true})}
});

test('synthetic AbortSignal timer completes in the real WPT harness', {skip:!process.env.WPT_ASYNC_PROBE || !process.env.WPT_ROOT}, () => {
  const root=mkdtempSync(join(tmpdir(),'wpt-async-harness-'));
  try {
    const wptHarness=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8');
    const source=`async_test(t=>{const signal=AbortSignal.timeout(5);signal.onabort=t.step_func_done(()=>{assert_true(signal.aborted);assert_equals(signal.reason.name,'TimeoutError')})},'synthetic timeout')`;
    const path=join(root,'probe.js');writeFileSync(path,makeAsyncProbe([wptHarness,source]));
    const run=spawnSync(process.env.WPT_ASYNC_PROBE,[path],{encoding:'utf8',timeout:15000});
    assert.equal(run.status,0,run.stderr);
    const data=JSON.parse(run.stdout);
    assert.deepEqual(data.results.map(({name,status})=>[name,status]),[['synthetic timeout',0]]);
    assert.equal(data.complete.status,0);
  } finally {rmSync(root,{recursive:true,force:true})}
});

test('virtual-clock worker rejects changed source and helpers before probe', async () => {
  const {createHash}=await import('node:crypto');
  const {mkdirSync,writeFileSync,existsSync}=await import('node:fs');
  const {dirname}=await import('node:path');
  const root=mkdtempSync(join(tmpdir(),'wpt-async-input-'));
  try {
    const file='dom/observable/tentative/observable-every.any.js';
    const inputs={[file]:'// META: script=/resources/helper.js\npromise_test(async()=>{})','resources/testharness.js':'','resources/testharnessreport.js':'','resources/helper.js':''};
    for(const [name,value] of Object.entries(inputs)){mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),value)}
    const expected=Object.fromEntries(Object.entries(inputs).map(([name,value])=>[name,createHash('sha256').update(value).digest('hex')]));
    const marker=join(root,'called'),probe=join(root,'probe');
    writeFileSync(probe,`#!/bin/sh\ntouch '${marker}'\nexit 1\n`,{mode:0o755});
    const worker=new URL('./browser-env-async.mjs',import.meta.url);
    for(const name of Object.keys(inputs)){
      writeFileSync(join(root,name),inputs[name]+' ');
      const run=spawnSync(process.execPath,[worker.pathname,root,file,'/dom/observable/tentative/observable-every.any.html',probe,JSON.stringify(expected)],{encoding:'utf8',timeout:3000});
      assert.equal(run.status,0,run.stderr);
      const result=JSON.parse(run.stdout);assert.equal(result.resourceMismatch,true,name);assert.deepEqual(result.results,[]);assert.equal(existsSync(marker),false);
      writeFileSync(join(root,name),inputs[name]);
    }
  } finally {rmSync(root,{recursive:true,force:true});}
});
