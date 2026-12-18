import test,{after} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {mkdtempSync,mkdirSync,readFileSync,writeFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {spawnSync} from 'node:child_process';
import {makeGeneratedProbe} from './browser-env-generated.mjs';
import {makeAsyncProbe} from './browser-env-async.mjs';

const captured=[];
after(()=>{if(process.env.WPT_HOST_CONTROL_OUTPUT){mkdirSync(process.env.WPT_HOST_CONTROL_OUTPUT,{recursive:true});writeFileSync(join(process.env.WPT_HOST_CONTROL_OUTPUT,'native-controls.json'),JSON.stringify(captured,null,2));}});
const root=process.env.WPT_TEST_ROOT,probe=process.env.WPT_HOST_PARITY_PROBE,asyncProbe=process.env.WPT_HOST_ASYNC_PROBE;
function harness(){const text=readFileSync(join(root,'resources/testharness.js'),'utf8');assert.equal(createHash('sha256').update(text).digest('hex'),'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa');return text;}
function execute(executable,source){
  const dir=mkdtempSync(join(tmpdir(),'generated-native-control-'));
  try{
    const file=join(dir,'probe.js');writeFileSync(file,source);
    const run=spawnSync(executable,[file],{encoding:'utf8',timeout:12000,maxBuffer:4_000_000});assert.equal(run.status,0,run.stderr);
    const report=JSON.parse(run.stdout);captured.push({executableSha256:createHash('sha256').update(readFileSync(executable)).digest('hex'),scriptSha256:createHash('sha256').update(source).digest('hex'),report,stderr:run.stderr});return report;
  }finally{rmSync(dir,{recursive:true,force:true});}
}

test('real synchronous native Window retains genuine failed WPT assertions',{skip:!root||!probe},()=>{
  const fixture=readFileSync(join(root,'dom/collections/HTMLCollection-live-mutations.window.js'),'utf8');
  const baseline=execute(probe,makeGeneratedProbe([harness(),fixture]));
  assert.equal(baseline.complete.status,0);assert.equal(baseline.results.length,5);
  assert.ok(baseline.results.every(row=>[0,1].includes(row.status)));
  const report=execute(probe,makeGeneratedProbe([harness(),`test(()=>assert_true(false,'native sync negative'),'sync negative');`]));
  assert.equal(report.complete.status,0);assert.equal(report.results.length,1);assert.equal(report.results[0].status,1);assert.match(report.results[0].message,/native sync negative/);
});

test('real native virtual scheduler catches lost cancellation and wrong delay order',{skip:!root||!asyncProbe},()=>{
  const source=`promise_test(async()=>{
    const seen=[];const cancelled=setTimeout(()=>seen.push('cancelled'),1);clearTimeout(cancelled);
    setTimeout(()=>seen.push('late'),10);
    setTimeout(()=>{seen.push('early');Promise.resolve().then(()=>{seen.push('micro1');Promise.resolve().then(()=>seen.push('micro2'))})},2);
    await new Promise(resolve=>setTimeout(resolve,20));
    assert_array_equals(seen,['early','micro1','micro2','late']);
  },'ordered timer and microtask control');`;
  const controls=[['',0],[`globalThis.clearTimeout=()=>{};`,1],[`{const original=setTimeout;globalThis.setTimeout=(fn,_delay,...args)=>original(fn,0,...args);}`,1]];
  for(const [mutation,status]of controls){const report=execute(asyncProbe,makeAsyncProbe([harness(),mutation+source]));assert.equal(report.complete.status,0);assert.equal(report.results.length,1);assert.equal(report.results[0].status,status);}
});

test('real virtual timer preserves failed callback assertions',{skip:!root||!asyncProbe},()=>{
  const source=`async_test(t=>{setTimeout(t.step_func_done(()=>assert_true(false,'native timer negative')),0)},'timer negative');`;
  const report=execute(asyncProbe,makeAsyncProbe([harness(),source]));assert.equal(report.complete.status,0);assert.equal(report.results.length,1);assert.equal(report.results[0].status,1);assert.match(report.results[0].message,/native timer negative/);
});

test('virtual task budget refuses incomplete work without inventing passes',{skip:!root||!asyncProbe},()=>{
  const report=execute(asyncProbe,makeAsyncProbe([harness(),`async_test(t=>{setTimeout(()=>t.done(),6000)},'outside virtual budget');`]));
  assert.equal(report.outcome,'harness-error');assert.equal(report.complete,null);assert.deepEqual(report.results,[]);assert.match(report.reason,/incomplete|budget/);
});
