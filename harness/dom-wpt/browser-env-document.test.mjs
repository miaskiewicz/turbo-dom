import { test } from 'node:test';
import assert from 'node:assert/strict';
import { documentScripts, documentProbeResult, DOCUMENT_CASES } from './browser-env-document.mjs';

test('document adapter admits reviewed synchronous scripts only', () => {
  const scripts = documentScripts('<script src="/resources/testharness.js"></script><div>fixture</div><script>test(()=>{})</script>');
  assert.equal(scripts.length, 2);
  assert.equal(scripts[1].inline, 'test(()=>{})');
  assert.throws(() => documentScripts('<script async src="/resources/testharness.js"></script>'));
  assert.equal(documentScripts('<script src="/resources/testharness.js"></script><script type="text/javascript">test(()=>{})</script>').length, 2);
  assert.throws(() => documentScripts('<script src="/resources/testharness.js"></script><script type="module"></script>'));
  assert.throws(() => documentScripts('<script src="/resources/testharness.js"></script><script type="application/json"></script>'));
  assert.throws(() => documentScripts('<script src="https://example.test/x.js"></script>'));
  assert.throws(() => documentScripts('<script>test(()=>{})</script>'));
  assert.ok(DOCUMENT_CASES.includes('dom/ranges/Range-stringifier.html'));
});

test('document adapter passes fixture and scripts to the probe', async () => {
  const { mkdtempSync, mkdirSync, readFileSync, writeFileSync, rmSync, chmodSync } = await import('node:fs');
  const { tmpdir } = await import('node:os');
  const { join } = await import('node:path');
  const { spawnSync } = await import('node:child_process');
  const root = mkdtempSync(join(tmpdir(), 'wpt-document-test-'));
  try {
    mkdirSync(join(root, 'resources'), { recursive: true });
    mkdirSync(join(root, 'dom/ranges'), { recursive: true });
    writeFileSync(join(root, 'resources/testharness.js'), 'function harnessMarker() {}');
    writeFileSync(join(root, 'dom/ranges/Range-stringifier.html'), '<script src="/resources/testharness.js"></script><div id="fixture"></div><script>test(()=>{})</script>');
    const executable = join(root, 'probe');
    writeFileSync(executable, `#!/usr/bin/env node\nconst fs=require('node:fs');if(!fs.readFileSync(process.argv[2],'utf8').includes('harnessMarker')||!fs.readFileSync(process.argv[3],'utf8').includes('id="fixture"'))process.exit(2);process.stdout.write(JSON.stringify({results:[{name:'a',status:0}],complete:{status:0}}));`);
    chmodSync(executable, 0o755);
    const worker = new URL('./browser-env-document.mjs', import.meta.url);
    const {createHash}=await import('node:crypto');
    const expected=Object.fromEntries(['dom/ranges/Range-stringifier.html','resources/testharness.js'].map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]));
    const run = spawnSync(process.execPath, [worker.pathname, root, 'dom/ranges/Range-stringifier.html', executable, JSON.stringify(expected)], { encoding: 'utf8' });
    assert.equal(run.status, 0, run.stderr);
    assert.equal(JSON.parse(run.stdout).results[0].name, 'a');
  } finally { rmSync(root, { recursive: true, force: true }); }
});


test('document probe timeout preserves resource evidence', () => {
  const resources = {'dom/test.html':'abc'};
  const row = documentProbeResult({error:{code:'ETIMEDOUT'}}, 'dom/test.html', resources);
  assert.equal(row.outcome, 'timeout');
  assert.deepEqual(row.resources, resources);
  assert.deepEqual(row.results, []);
  assert.equal(row.complete, null);
  assert.throws(() => documentProbeResult({error:{code:'ENOENT',message:'missing'}}, 'dom/test.html', resources), /missing/);
});


test('single-test top-level assertion errors never become passes', async () => {
  const vm=await import('node:vm');const {makeGeneratedProbe}=await import('./browser-env-generated.mjs');
  const harness='globalThis.setup=()=>{};globalThis.add_result_callback=()=>{};globalThis.add_completion_callback=()=>{};';
  const failed=JSON.parse(await vm.runInNewContext(makeGeneratedProbe([harness,`throw new Error('assertion failed')`]),{}));
  assert.equal(failed.outcome,'harness-error');
  assert.equal(failed.complete,null);
  assert.deepEqual(failed.results,[]);
  assert.throws(()=>documentProbeResult({status:1,stderr:'assertion failed'},'file',{}),/assertion failed/);
});

test('removed-elements image exception is source pinned', async () => {
  const {REMOVED_IMAGE_SOURCE,removedImageSource}=await import('./cohorts/inert-image-node.mjs');
  assert.equal(removedImageSource(REMOVED_IMAGE_SOURCE,Buffer.from('changed')),false);
  assert.equal(removedImageSource('dom/other.html',Buffer.from('changed')),false);
});
