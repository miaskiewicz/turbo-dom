import {nativeClassicReceipt} from './test-support/native-classic-receipt.mjs';
import {CLASSIC_ASSERTION_ROWS} from './npm-classic-assertion-proof.mjs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, writeFileSync, readFileSync, rmSync, chmodSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { dispatch } from './dispatch.mjs';
import { checkNativeClassicBlob, runClassicProbe } from './ranges-classic-worker.mjs';

const file = 'dom/ranges/Range-collapse.html';
test('classic route requires its own probe', () => {
  const row={source:file,url:`/${file}`,support:{browserEnv:'reviewed'}};
  assert.equal(dispatch(row,'browserEnv',{documentProbe:'other'}),null);
  assert.deepEqual(dispatch(row,'browserEnv',{classicProbe:'classic'}),{script:'ranges-classic-worker.mjs',args:[file,'classic']});
});
test('classic worker passes scripts separately and fails closed on host errors', () => {
  const root=mkdtempSync(join(tmpdir(),'wpt-classic-test-'));
  try {
    const bin=join(root,'fake'),plan={file,html:'<html></html>',scripts:['harness','"use strict"; var globalName=7;','test(()=>globalName)'],resources:{[file]:'hash'}};
    writeFileSync(bin,`#!/usr/bin/env node\nconst fs=require('node:fs');let a=JSON.parse(fs.readFileSync(process.argv[2]));if(a.length!==3||!a[1].includes('globalName=7'))process.exit(3);process.stdout.write(JSON.stringify({results:[{name:'a',status:0},...${JSON.stringify(CLASSIC_ASSERTION_ROWS)}],complete:{status:0}}));`);chmodSync(bin,0o755);
    let data=runClassicProbe(plan,bin);
    assert.equal(data.results[0].name,'a');assert.deepEqual(data.resources,plan.resources);
    writeFileSync(bin,'#!/usr/bin/env node\nprocess.stderr.write("script failed");process.exit(1);');
    data=runClassicProbe(plan,bin);assert.equal(data.outcome,'harness-error');assert.equal(data.complete,null);assert.deepEqual(data.results,[]);
  } finally {rmSync(root,{recursive:true,force:true})}
});
test('changed native fixture, helper and harness blobs are rejected', () => {
  for(const item of [file,'dom/common.js','dom/ranges/Range-mutations.js','html/resources/common.js','resources/testharness.js','resources/testharnessreport.js']) {
    assert.throws(()=>checkNativeClassicBlob(item,Buffer.from('tampered')),/unreviewed classic resource/);
  }
  assert.throws(()=>checkNativeClassicBlob('other.js',Buffer.from('')),/unreviewed classic resource/);
});
test('real V8 scripts share strict var and global lexical bindings', t => {
  const wpt=process.env.WPT_TEST_ROOT, bin=process.env.WPT_CLASSIC_PROBE;
  if (!wpt || !bin) return t.skip('set WPT_TEST_ROOT and WPT_CLASSIC_PROBE');
  const harness=readFileSync(join(wpt,'resources/testharness.js'),'utf8');
  const plan={file,html:'<html></html>',resources:{},scripts:[harness,'"use strict"; var x=7; let y=8; globalThis.order=["first"];','order.push("second");test(()=>{assert_equals(x,7);assert_equals(y,8);assert_array_equals(order,["first","second"])},"scope");test(()=>assert_true(false),"fail")']};
  let data=runClassicProbe(plan,bin);assert.equal(data.complete.status,0);assert.deepEqual(data.results.map(({name,status})=>[name,status]),[['scope',0],['fail',1]]);
  data=runClassicProbe({...plan,scripts:[harness,'throw new Error("setup")']},bin);assert.equal(data.outcome,'harness-error');assert.equal(data.complete,null);assert.deepEqual(data.results,[]);
});
test('reviewed traversal fixtures use the same classic host', async () => {
  const { RANGE_CLASSIC_CASES } = await import('./cohorts/range-classic.mjs');
  for (const name of ['NodeIterator-removal.html','NodeIterator.html','TreeWalker.html']) {
    const source = `dom/traversal/${name}`;
    assert.ok(RANGE_CLASSIC_CASES.includes(source));
    const row = {source,url:`/${source}`,support:{browserEnv:'reviewed'}};
    assert.equal(dispatch(row,'browserEnv',{classicProbe:'classic'})?.script,'ranges-classic-worker.mjs');
  }
});

test('only pinned mutation fixtures get bounded larger budgets', async () => {
  const {nativeClassicBudget}=await import('./ranges-classic-worker.mjs');
  const {workerBudget}=await import('./battery-run.mjs');
  for(const name of ['appendData','insertData']){
    const source=`dom/ranges/Range-mutations-${name}.html`;
    assert.equal(nativeClassicBudget(source),30000);
    assert.equal(workerBudget({script:'ranges-classic-worker.mjs'},{source}),35000);
  }
  const source='dom/ranges/Range-mutations-deleteData.html';
  assert.equal(nativeClassicBudget(source),55000);
  assert.equal(workerBudget({script:'ranges-classic-worker.mjs'},{source}),60000);
  assert.equal(nativeClassicBudget('dom/ranges/Range-mutations-replaceData.html'),12000);
  assert.equal(workerBudget({script:'ranges-classic-worker.mjs'},{source:'dom/ranges/Range-mutations-replaceData.html'}),15000);
  assert.equal(workerBudget({script:'other.mjs'},{source:'dom/ranges/Range-mutations-appendData.html'}),15000);
});

test('reviewed character-data variants use the native classic probe', async () => {
  const {dispatch}=await import('./dispatch.mjs');
  for(const name of ['appendData','insertData','deleteData']){
    const source=`dom/ranges/Range-mutations-${name}.html`;
    const row={source,url:`/${source}`,support:{browserEnv:'reviewed'}};
    assert.equal(dispatch(row,'browserEnv',{classicProbe:'/probe'}).script,'ranges-classic-worker.mjs');
    assert.equal(dispatch(row,'browserEnv',{}),null);
  }
});

test('deleteData is shared and native outcomes need classic evidence', async () => {
  const {readCohorts,plan}=await import('./battery-plan.mjs');
  const {prepareBatteryReport}=await import('./battery-run.mjs');
  const {fileURLToPath}=await import('node:url');
  const source='dom/ranges/Range-mutations-deleteData.html',url='/'+source;
  const cohorts=await readCohorts(fileURLToPath(new URL('./cohorts',import.meta.url)));
  const [row]=plan([{path:source,type:'testharness',variants:[{url}]}],cohorts);
  assert.deepEqual(row.support,{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'});
  const resources={[source]:'a'};
  for(const status of [0,1]){
    const result={file:source,resources,complete:{status:0},results:[{name:'a',status}]};
    assert.equal(prepareBatteryReport(result,'browserEnv',row,resources).outcome,'harness-error');
    const guarded={...result,classicHost:nativeClassicReceipt()};
    assert.equal(prepareBatteryReport(guarded,'browserEnv',row,resources).outcome,'complete');
  }
});
