import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {mkdtempSync,mkdirSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {dirname,join} from 'node:path';
import {tmpdir} from 'node:os';
import {takeRecordsPlan,runTakeRecords,executeTakeRecords,verifyScriptCheckpoint,CHECKPOINT_MODEL,BROKEN_OBSERVER_MODEL} from './take-records-npm-worker.mjs';
import {TAKE_RECORDS,OBSERVER_HELPER} from './cohorts/observer-authored-async.mjs';
import {validClassicEvidence} from './cohorts/range-classic.mjs';
import {workerRequiresResources} from './battery-run.mjs';
const root=process.env.WPT_TEST_ROOT;
const files=[TAKE_RECORDS,OBSERVER_HELPER,'resources/testharness.js','resources/testharnessreport.js'];
const hash=bytes=>createHash('sha256').update(bytes).digest('hex');
function fixture(){const dir=mkdtempSync(join(tmpdir(),'wpt-take-checkpoint-'));const expected={};for(const file of files){mkdirSync(dirname(join(dir,file)),{recursive:true});const bytes=readFileSync(join(root,file));writeFileSync(join(dir,file),bytes);expected[file]=hash(bytes)}return {dir,expected};}
test('checkpoint drains nested microtasks before the next script and holds timers',async()=>assert.equal(await verifyScriptCheckpoint(),true));
test('only the pinned fixture and resources can use the checkpoint host',{skip:!root},()=>{
  const {dir,expected}=fixture(),variant='/'+TAKE_RECORDS;
  try {
    assert.doesNotThrow(()=>takeRecordsPlan(dir,TAKE_RECORDS,variant,expected));
    assert.throws(()=>takeRecordsPlan(dir,TAKE_RECORDS,variant+'?x',expected));
    for(const file of files){const path=join(dir,file),original=readFileSync(path),changed=Buffer.concat([original,Buffer.from(' ')]);writeFileSync(path,changed);assert.throws(()=>takeRecordsPlan(dir,TAKE_RECORDS,variant,expected),/resource differs from preflight/);assert.throws(()=>takeRecordsPlan(dir,TAKE_RECORDS,variant,{...expected,[file]:hash(changed)}),/unreviewed takeRecords resource bytes/);writeFileSync(path,original);}
    assert.equal(workerRequiresResources('take-records-npm-worker.mjs'),true);
  } finally {rmSync(dir,{recursive:true,force:true})}
});
test('broken observer fails before done and real result records both sentinels',{skip:!root},async()=>{
  const {dir,expected}=fixture();try {
    const plan=takeRecordsPlan(dir,TAKE_RECORDS,'/'+TAKE_RECORDS,expected);
    const broken=await runTakeRecords(plan,undefined,{broken:true});
    assert.ok(broken.results.some(row=>row.name==='unreachabled test'&&row.status===1&&row.message.includes('the observer callback should not fire')));
    const actual=await executeTakeRecords(plan);assert.equal(actual.complete.status,0);assert.equal(actual.results.length,3);
    assert.equal(actual.classicHost.scriptCheckpoint,CHECKPOINT_MODEL);assert.equal(actual.classicHost.brokenObserver,BROKEN_OBSERVER_MODEL);
    assert.equal(validClassicEvidence(actual.classicHost,TAKE_RECORDS,'npm'),true);
    assert.equal(validClassicEvidence({model:'preparsed-document-output-suppressed'},TAKE_RECORDS,'npm'),false);
  } finally {rmSync(dir,{recursive:true,force:true})}
});

test('checkpoint probe rejects a dropped nested microtask',async()=>{
  const {createEnvironment}=await import('../../src/runtime/index.mjs');
  const broken=html=>{const env=createEnvironment(html);env.window.queueMicrotask=()=>{};return env};
  assert.equal(await verifyScriptCheckpoint(broken),false);
});

test('later script and timer errors retain earlier WPT results',{skip:!root},async()=>{
  const {dir,expected}=fixture();try {
    const plan=takeRecordsPlan(dir,TAKE_RECORDS,'/'+TAKE_RECORDS,expected);
    for(const code of ["throw new Error('later script')", "setTimeout(()=>{throw new Error('later timer')},0)"]) {
      const scripts=plan.scripts.map((script,index)=>index===4?{...script,code}:script);
      const result=await runTakeRecords({...plan,scripts});
      assert.equal(result.outcome,'harness-error');assert.equal(result.complete,null);
      assert.ok(result.results.some(row=>row.name==='All records present'&&row.status===0));
      assert.match(result.reason,/later (script|timer)/);
    }
  } finally {rmSync(dir,{recursive:true,force:true})}
});

test('pinned Chrome parser checkpoint matches the host ordering control',()=>{
  const oracle=JSON.parse(readFileSync(new URL('./takerecords-checkpoint-chrome158.json',import.meta.url)));
  const collector=readFileSync(new URL('../../scripts/takerecords-checkpoint-chrome-control.mjs',import.meta.url));
  assert.equal(oracle.browser,'Chrome/158.0.8127.88');assert.equal(oracle.executableSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
  assert.equal(oracle.collectorSha256,hash(collector));assert.deepEqual(oracle.result,['outer','inner','second-script','timer']);
});

test('execute keeps a later host error and earlier WPT results',{skip:!root},async()=>{
  const {createEnvironment}=await import('../../src/runtime/index.mjs');
  const {dir,expected}=fixture();try {
    const plan=takeRecordsPlan(dir,TAKE_RECORDS,'/'+TAKE_RECORDS,expected);let count=0;
    const create=html=>{const env=createEnvironment(html);if(++count===4)env.window.dispatchEvent=()=>{throw Error('later host load')};return env};
    const result=await executeTakeRecords(plan,create);
    assert.equal(result.outcome,'harness-error');assert.match(result.reason,/later host load/);
    assert.ok(result.results.some(row=>row.name==='All records present'&&row.status===0));
    assert.equal(validClassicEvidence(result.classicHost,TAKE_RECORDS,'npm'),true);
  } finally {rmSync(dir,{recursive:true,force:true})}
});
