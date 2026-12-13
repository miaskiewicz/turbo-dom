import { test } from 'node:test';
import assert from 'node:assert/strict';
import { chmodSync, mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { CASES } from './cohorts/nodes.mjs';
import { NODE_DOCUMENT_CASES } from './nodes-document-worker.mjs';

const worker = fileURLToPath(new URL('./nodes-document-worker.mjs', import.meta.url));
const file = 'dom/nodes/Node-childNodes-cache.html';
function fixture(html, fn) {
  const root = mkdtempSync(join(tmpdir(), 'wpt-node-document-'));
  try {
    mkdirSync(join(root, 'resources'));
    mkdirSync(join(root, 'dom/nodes'), { recursive: true });
    writeFileSync(join(root, 'resources/testharness.js'), 'function harnessMarker() {}');
    writeFileSync(join(root, file), html);
    const probe = join(root, 'probe');
    writeFileSync(probe, `#!/usr/bin/env node
const fs=require('node:fs');
if (!fs.readFileSync(process.argv[3],'utf8').includes('id="target"'))process.exit(3);
if (!fs.readFileSync(process.argv[2],'utf8').includes('nodeFixture'))process.exit(4);
process.stdout.write(JSON.stringify({results:[{name:'fixture',status:0}],complete:{status:0}}));`);
    chmodSync(probe, 0o755);
    return fn(root, probe);
  } finally { rmSync(root, { recursive: true, force: true }); }
}

test('node document adapter supplies authored DOM and scripts', () => {
  fixture('<script src="/resources/testharness.js"></script><div id="target"></div><script>function nodeFixture() {}</script>', (root, probe) => {
    const run = spawnSync(process.execPath, [worker, root, file, probe], { encoding: 'utf8' });
    assert.equal(run.status, 0, run.stderr);
    assert.equal(JSON.parse(run.stdout).results[0].name, 'fixture');
  });
});

test('unreviewed or async fixture is reported unsupported', () => {
  fixture('<script src="/resources/testharness.js"></script><script>promise_test(async () => {});</script>', (root, probe) => {
    const asyncRun = spawnSync(process.execPath, [worker, root, file, probe], { encoding: 'utf8' });
    assert.equal(asyncRun.status, 0);
    assert.equal(JSON.parse(asyncRun.stdout).outcome, 'unsupported');
    const unreviewed = spawnSync(process.execPath, [worker, root, 'dom/nodes/Node-appendChild.html', probe], { encoding: 'utf8' });
    assert.equal(unreviewed.status, 0);
    assert.equal(JSON.parse(unreviewed.stdout).outcome, 'unsupported');
  });
});

test('node and attribute fixture selection covers authored and constructed DOM', () => {
  const reviewed = CASES.filter(row => row.support.browserEnv === 'reviewed' && row.path.endsWith('.html'));
  assert.ok(reviewed.length >= 35);
  assert.deepEqual(NODE_DOCUMENT_CASES, reviewed.map(row => row.path));
  for (const name of ['Document-adoptNode.html', 'Document-importNode.html', 'Element-removeAttribute.html', 'ChildNode-replaceWith.html']) {
    assert.ok(reviewed.some(row => row.path.endsWith('/' + name)), name);
  }
});
