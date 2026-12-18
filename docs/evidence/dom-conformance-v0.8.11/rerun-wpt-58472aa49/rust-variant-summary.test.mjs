import { test } from 'node:test';
import assert from 'node:assert/strict';
import { appendFileSync, copyFileSync, mkdtempSync, mkdirSync, readFileSync, rmSync, symlinkSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '../../../..');
const generator = join(here, 'rust-variant-summary.mjs');
test('archived Rust variant summary reproduces exactly', () => {
  const run = spawnSync(process.execPath, [generator], {encoding: 'utf8'});
  assert.equal(run.status, 0, run.stderr);
  assert.equal(run.stdout, readFileSync(join(here, 'rust-variant-summary.json'), 'utf8'));
});
test('changed archived input is rejected', () => {
  const dir = mkdtempSync(join(tmpdir(), 'rust-variant-summary-'));
  try {
    const target = join(dir, 'docs/evidence/dom-conformance-v0.8.11/rerun-wpt-58472aa49');
    const previous = join(dir, 'docs/evidence/dom-conformance-v0.8.11/rerun-wpt-d3650594c');
    mkdirSync(target, {recursive: true}); mkdirSync(previous, {recursive: true});
    symlinkSync(join(root, 'harness'), join(dir, 'harness'));
    copyFileSync(generator, join(target, 'rust-variant-summary.mjs'));
    for (const name of ['browserenv-vs-chrome-d365.json.gz', 'browserenv-report.json.gz', 'browserenv-vs-chrome.json.gz']) copyFileSync(join(here, name), join(target, name));
    for (const name of ['browser-env.json.gz', 'chrome.json.gz']) copyFileSync(join(here, '../rerun-wpt-d3650594c', name), join(previous, name));
    appendFileSync(join(target, 'browserenv-report.json.gz'), 'changed');
    const run = spawnSync(process.execPath, [join(target, 'rust-variant-summary.mjs')], {encoding: 'utf8'});
    assert.notEqual(run.status, 0);
    assert.match(run.stderr, /input hash mismatch/);
  } finally { rmSync(dir, {recursive: true, force: true}); }
});
