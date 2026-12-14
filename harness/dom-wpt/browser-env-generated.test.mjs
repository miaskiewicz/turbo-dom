import { test } from 'node:test';
import assert from 'node:assert/strict';
import { generatedMetadata, makeGeneratedProbe } from './browser-env-generated.mjs';

test('generated adapter accepts only bounded synchronous Window metadata', () => {
  assert.deepEqual(generatedMetadata('// META: global=window,worker\n// META: script=../helper.js\ntest(()=>{}, "a")', 'dom/test.any.js', '/dom/test.any.html'), { scripts: ['../helper.js'] });
  for (const source of ['// META: global=worker\ntest(()=>{})', '// META: variant=?x\ntest(()=>{})', '// META: timeout=long\ntest(()=>{})', 'promise_test(async()=>{})', 'setTimeout(()=>{}, 1)']) {
    assert.throws(() => generatedMetadata(source, 'dom/test.any.js', '/dom/test.any.html'));
  }
  assert.throws(() => generatedMetadata('test(()=>{})', 'dom/test.any.js', '/dom/test.any.worker.html'));
  assert.throws(() => generatedMetadata('test(()=>{})', 'dom/test.any.js', '/dom/test.any.html?x=1'));
  assert.throws(() => generatedMetadata('test(()=>{})', 'dom/test.any.js', '/dom/other.any.html'));
  assert.deepEqual(generatedMetadata('test(()=>{})', 'dom/test.window.js', '/dom/test.window.html'), { scripts: [] });
  assert.throws(() => generatedMetadata('test(()=>{})', 'dom/test.html', '/dom/test.html'));
  assert.match(makeGeneratedProbe(['testharness', 'test']), /add_result_callback/);
});

test('generated adapter passes harness and ordered META scripts to probe', async () => {
  const { mkdtempSync, mkdirSync, readFileSync, writeFileSync, rmSync, chmodSync } = await import('node:fs');
  const { tmpdir } = await import('node:os');
  const { join } = await import('node:path');
  const { spawnSync } = await import('node:child_process');
  const root = mkdtempSync(join(tmpdir(), 'wpt-generated-test-'));
  try {
    mkdirSync(join(root, 'resources'), { recursive: true });
    mkdirSync(join(root, 'dom'), { recursive: true });
    writeFileSync(join(root, 'resources/testharness.js'), 'function harnessMarker() {}');
    writeFileSync(join(root, 'resources/testharnessreport.js'), 'reporter');
    writeFileSync(join(root, 'dom/helper.js'), 'const helperMarker=1;');
    writeFileSync(join(root, 'dom/test.window.js'), '// META: script=helper.js\ntest(()=>helperMarker, "test");');
    const executable = join(root, 'probe');
    writeFileSync(executable, `#!/usr/bin/env node\nconst fs=require('node:fs');const s=fs.readFileSync(process.argv[2],'utf8');if(s.indexOf('harnessMarker')<0||s.indexOf('helperMarker')<s.indexOf('harnessMarker'))process.exit(2);process.stdout.write(JSON.stringify({results:[{name:'a',status:0}],complete:{status:0}}));`);
    chmodSync(executable, 0o755);
    const worker = new URL('./browser-env-generated.mjs', import.meta.url);
    const {createHash}=await import('node:crypto');
    const expected=()=>JSON.stringify(Object.fromEntries(['dom/test.window.js','dom/helper.js','resources/testharness.js','resources/testharnessreport.js'].map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')])));
    const run = spawnSync(process.execPath, [worker.pathname, root, 'dom/test.window.js', '/dom/test.window.html', executable, expected()], { encoding: 'utf8' });
    assert.equal(run.status, 0, run.stderr);
    assert.equal(JSON.parse(run.stdout).results[0].name, 'a');
    const hashes = expected();
    for (const name of ['dom/test.window.js','dom/helper.js','resources/testharness.js','resources/testharnessreport.js']) {
      const original=readFileSync(join(root,name)); writeFileSync(join(root,name),Buffer.concat([original,Buffer.from(' ')]));
      const changed=spawnSync(process.execPath,[worker.pathname,root,'dom/test.window.js','/dom/test.window.html',executable,hashes],{encoding:'utf8'});
      assert.equal(JSON.parse(changed.stdout).resourceMismatch,true,name);
      writeFileSync(join(root,name),original);
    }
    writeFileSync(join(root, 'dom/test.window.js'), 'promise_test(async()=>{});');
    const unsupported = spawnSync(process.execPath, [worker.pathname, root, 'dom/test.window.js', '/dom/test.window.html', executable, expected()], { encoding: 'utf8' });
    assert.equal(unsupported.status, 0, unsupported.stderr);
    assert.equal(JSON.parse(unsupported.stdout).outcome, 'unsupported');
  } finally { rmSync(root, { recursive: true, force: true }); }
});
