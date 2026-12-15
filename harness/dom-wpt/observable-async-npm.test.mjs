import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { executeObservable, observablePlan } from './observable-async-npm.mjs';

const wpt=process.env.WPT_TEST_ROOT;
const options={skip:!wpt};
function plan(source) {return {file:'dom/synthetic.any.js',variant:'/dom/synthetic.any.html',resources:{},harness:readFileSync(`${wpt}/resources/testharness.js`,'utf8'),source};}
test('virtual npm host preserves timer order, cancellation and nested microtasks',options,async()=>{
  const source=`promise_test(async()=>{const out=[];let cancelled=setTimeout(()=>out.push('cancelled'),0);clearTimeout(cancelled);let done=new Promise(resolve=>setTimeout(()=>{out.push('timer');Promise.resolve().then(()=>{out.push('micro');resolve()})},0));Promise.resolve().then(()=>out.push('before'));await done;assert_array_equals(out,['before','timer','micro']);},'order');`;
  const result=await executeObservable(plan(source));assert.equal(result.clock,'virtual');assert.equal(result.complete.status,0);assert.deepEqual(result.results.map(({name,status})=>[name,status]),[['order',0]]);
});
test('pending promises stay incomplete and thrown setup retains observed failures',options,async()=>{
  const pending=await executeObservable(plan(`promise_test(()=>new Promise(()=>{}),'pending');`));assert.equal(pending.complete,null);
  const failed=await executeObservable(plan(`test(()=>assert_true(false),'observed');throw Error('setup');`));assert.equal(failed.outcome,'harness-error');assert.equal(failed.complete,null);assert.deepEqual(failed.results.map(({name,status})=>[name,status]),[['observed',1]]);
});
test('async npm route rejects changed source and wrong variant',options,()=>{
  const path='dom/observable/tentative/observable-every.any.js';
  assert.throws(()=>observablePlan(wpt,path,'/dom/observable/tentative/observable-every.worker.html'));
  const url='/dom/observable/tentative/observable-every.any.html';
  const entry=observablePlan(wpt,path,url);assert.equal(typeof entry.resources[path],'string');
  const root=mkdtempSync(join(tmpdir(),'wpt-observable-hash-'));
  try { mkdirSync(join(root,'dom/observable/tentative'),{recursive:true});writeFileSync(join(root,path),entry.source+'\n');assert.throws(()=>observablePlan(root,path,url),/differs/); } finally { rmSync(root,{recursive:true,force:true}); }
});

test('npm route is scoped to reviewed Window blobs',options,async()=>{
  const { dispatch }=await import('./dispatch.mjs');
  const { isReviewedAsync }=await import('./battery-run.mjs');
  const source='dom/observable/tentative/observable-every.any.js',url='/dom/observable/tentative/observable-every.any.html';
  const row={source,url,support:{npm:'reviewed'}};
  assert.equal(dispatch(row,'npm',{})?.script,'npm-event-same-realm-worker.mjs');
  assert.equal(dispatch({...row,url:'/dom/observable/tentative/observable-every.worker.html'},'npm',{}),null);
  const bytes=readFileSync(join(wpt,source));assert.equal(isReviewedAsync(row,'npm',bytes),true);
  assert.equal(isReviewedAsync(row,'npm',Buffer.concat([bytes,Buffer.from(' ')])),false);
});

test('virtual timer budget and uncaught task errors remain incomplete',options,async()=>{
  const budget=await executeObservable(plan(`promise_test(()=>new Promise(()=>{for(let i=0;i<1001;i++)setTimeout(()=>{},0)}),'budget');`));
  assert.equal(budget.complete,null);
  const error=await executeObservable(plan(`test(()=>assert_true(false),'observed');promise_test(()=>new Promise(()=>setTimeout(()=>{throw Error('task')},0)),'pending');`));
  assert.equal(error.outcome,'harness-error');assert.equal(error.complete,null);
  assert.deepEqual(error.results.map(({name,status})=>[name,status]),[['observed',1]]);
});
