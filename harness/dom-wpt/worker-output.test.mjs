import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';

test('npm worker flushes large result reports before exit', () => {
  const root = mkdtempSync(join(tmpdir(), 'wpt-worker-output-'));
  try {
    mkdirSync(join(root, 'resources'));
    mkdirSync(join(root, 'dom'));
    const source = '<!doctype html><script src="/resources/testharness.js"></script><script>for (let i=0;i<1000;i++) __emit({name:"x".repeat(200)+i,status:0}); __finish();</script>';
    const harness = 'function setup(){}; function add_result_callback(fn){globalThis.__emit=fn}; function add_completion_callback(fn){globalThis.__finish=()=>fn([],{status:0})}';
    const files = {'dom/large.html':source, 'resources/testharness.js':harness};
    for (const [name, text] of Object.entries(files)) writeFileSync(join(root, name), text);
    const resources = Object.fromEntries(Object.entries(files).map(([name, text]) => [name, createHash('sha256').update(text).digest('hex')]));
    const worker = fileURLToPath(new URL('./worker.mjs', import.meta.url));
    const run = spawnSync(process.execPath, [worker, root, 'dom/large.html', JSON.stringify(resources)], {encoding:'utf8', timeout:15000, maxBuffer:4*1024*1024});
    assert.equal(run.status, 0, run.stderr);
    assert.equal(JSON.parse(run.stdout).results.length, 1000);
  } finally { rmSync(root, {recursive:true, force:true}); }
});
