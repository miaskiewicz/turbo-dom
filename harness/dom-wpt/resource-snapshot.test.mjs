import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { createHash } from 'node:crypto';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { snapshotResources } from './resource-snapshot.mjs';
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
test('snapshot freezes reviewed bytes and rejects modified or escaping paths',()=>{
  const root=mkdtempSync(join(tmpdir(),'wpt-snapshot-'));
  try {
    mkdirSync(join(root,'dom'));mkdirSync(join(root,'resources'));
    writeFileSync(join(root,'dom/test.html'),'fixture');writeFileSync(join(root,'resources/testharness.js'),'harness');writeFileSync(join(root,'dom/helper.js'),'helper');
    const expected={'dom/test.html':sha('fixture'),'resources/testharness.js':sha('harness'),'dom/helper.js':sha('helper')};
    const snapshot=snapshotResources(root,'dom/test.html',expected);
    assert.equal(snapshot.frozen.get('/dom/test.html').toString(),'fixture');
    assert.deepEqual(snapshot.observed,expected);
    writeFileSync(join(root,'dom/test.html'),'changed');
    assert.equal(snapshot.frozen.get('/dom/test.html').toString(),'fixture');
    assert.throws(()=>snapshotResources(root,'dom/test.html',expected),/differs from preflight/);
    assert.throws(()=>snapshotResources(root,'dom/test.html',{}),/closure/);
    writeFileSync(join(root,'dom/test.html'),'fixture');
    writeFileSync(join(root,'dom/helper.js'),'changed');
    assert.throws(()=>snapshotResources(root,'dom/test.html',expected),/differs from preflight/);
    writeFileSync(join(root,'dom/helper.js'),'helper');
    assert.throws(()=>snapshotResources(root,'dom/test.html',{...expected,'../escape':sha('x')}),/invalid/);
  } finally {rmSync(root,{recursive:true,force:true});}
});

test('Chrome worker refuses a changed closure before launch', async () => {
  const {spawnSync}=await import('node:child_process');
  const {fileURLToPath}=await import('node:url');
  const root=mkdtempSync(join(tmpdir(),'wpt-snapshot-worker-'));
  try {
    mkdirSync(join(root,'dom'));mkdirSync(join(root,'resources'));
    writeFileSync(join(root,'dom/test.html'),'fixture');writeFileSync(join(root,'resources/testharness.js'),'harness');
    const expected={'dom/test.html':sha('fixture'),'resources/testharness.js':sha('harness')};
    writeFileSync(join(root,'resources/testharness.js'),'changed');
    const worker=fileURLToPath(new URL('./chrome-worker.mjs',import.meta.url));
    const run=spawnSync(process.execPath,[worker,root,'dom/test.html','unused','/unused',JSON.stringify(expected)],{encoding:'utf8'});
    assert.equal(run.status,0,run.stderr);
    const result=JSON.parse(run.stdout);
    assert.equal(result.outcome,'harness-error');assert.equal(result.resourceMismatch,true);
    assert.equal(result.observedResources['resources/testharness.js'],sha('changed'));
    assert.deepEqual(result.results,[]);
  } finally {rmSync(root,{recursive:true,force:true});}
});
