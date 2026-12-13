import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, rmSync, chmodSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { dispatch } from './dispatch.mjs';

const worker = fileURLToPath(new URL('./ranges-classic-worker.mjs', import.meta.url));
const file = 'dom/ranges/Range-collapse.html';
function fixture() {
  const root=mkdtempSync(join(tmpdir(),'wpt-classic-test-'));
  mkdirSync(join(root,'dom/ranges'),{recursive:true});mkdirSync(join(root,'resources'),{recursive:true});
  return root;
}
test('classic route requires its own probe', () => {
  const row={source:file,url:`/${file}`,support:{browserEnv:'reviewed'}};
  assert.equal(dispatch(row,'browserEnv',{documentProbe:'other'}),null);
  assert.deepEqual(dispatch(row,'browserEnv',{classicProbe:'classic'}),{script:'ranges-classic-worker.mjs',args:[file,'classic']});
});
test('classic worker passes scripts separately and fails closed on host errors', () => {
  const root=fixture();try {
    writeFileSync(join(root,'resources/testharness.js'),'harness');
    writeFileSync(join(root,'dom/ranges/helper.js'),'"use strict"; var globalName=7;');
    writeFileSync(join(root,file),'<script src="/resources/testharness.js"></script><script src="helper.js"></script><script>test(()=>globalName)</script>');
    const bin=join(root,'fake');
    writeFileSync(bin,`#!/usr/bin/env node\nconst fs=require('node:fs');let a=JSON.parse(fs.readFileSync(process.argv[2]));if(a.length!==3||!a[1].includes('globalName=7'))process.exit(3);process.stdout.write(JSON.stringify({results:[{name:'a',status:0}],complete:{status:0}}));`);chmodSync(bin,0o755);
    let run=spawnSync(process.execPath,[worker,root,file,bin],{encoding:'utf8'});
    assert.equal(run.status,0,run.stderr);assert.equal(JSON.parse(run.stdout).results[0].name,'a');
    writeFileSync(bin,'#!/usr/bin/env node\nprocess.stderr.write("script failed");process.exit(1);');
    run=spawnSync(process.execPath,[worker,root,file,bin],{encoding:'utf8'});
    assert.equal(run.status,0,run.stderr);const data=JSON.parse(run.stdout);assert.equal(data.outcome,'harness-error');assert.equal(data.complete,null);assert.deepEqual(data.results,[]);
  } finally {rmSync(root,{recursive:true,force:true})}
});
test('real V8 scripts share strict var and global lexical bindings', t => {
  const wpt=process.env.WPT_TEST_ROOT, bin=process.env.WPT_CLASSIC_PROBE;
  if (!wpt || !bin) return t.skip('set WPT_TEST_ROOT and WPT_CLASSIC_PROBE');
  const root=fixture();try {
    writeFileSync(join(root,'resources/testharness.js'),readFileSync(join(wpt,'resources/testharness.js')));
    writeFileSync(join(root,'dom/ranges/helper.js'),'"use strict"; var x=7; let y=8; globalThis.order=["first"];');
    writeFileSync(join(root,file),'<script src="/resources/testharness.js"></script><script src="helper.js"></script><script>order.push("second");test(()=>{assert_equals(x,7);assert_equals(y,8);assert_array_equals(order,["first","second"])},"scope");test(()=>assert_true(false),"fail")</script>');
    const run=spawnSync(process.execPath,[worker,root,file,bin],{encoding:'utf8'});
    assert.equal(run.status,0,run.stderr);const data=JSON.parse(run.stdout);assert.equal(data.complete.status,0);assert.deepEqual(data.results.map(({name,status})=>[name,status]),[['scope',0],['fail',1]]);
    writeFileSync(join(root,file),'<script src="/resources/testharness.js"></script><script>throw new Error("setup")</script>');
    const thrown=spawnSync(process.execPath,[worker,root,file,bin],{encoding:'utf8'});const error=JSON.parse(thrown.stdout);assert.equal(error.outcome,'harness-error');assert.equal(error.complete,null);assert.deepEqual(error.results,[]);
  } finally {rmSync(root,{recursive:true,force:true})}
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
