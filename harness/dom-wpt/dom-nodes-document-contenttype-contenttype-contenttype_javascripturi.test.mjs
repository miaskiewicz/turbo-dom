// WPT batch 11 gate — dom-nodes-document-contenttype-contenttype-contenttype_javascripturi.
//
// Baseline anchor: pass stays pass, fail stays fail, drift fails the gate.
// Any lane transition requires a baseline update + the supporting fix in a
// single commit (never flip the assertion in isolation).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, existsSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { dirname, join, resolve } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const slug = 'dom-nodes-document-contenttype-contenttype-contenttype_javascripturi';
const LANES = ['chrome158', 'npm-native', 'npm-wasm', 'rust-browser-env'];

const selection = JSON.parse(readFileSync(join(here, `${slug}.selection.json`), 'utf8'));
const baseline  = JSON.parse(readFileSync(join(here, `${slug}.baseline.json`),  'utf8'));
const oracle    = JSON.parse(readFileSync(join(here, `${slug}.chrome.json`),    'utf8'));

test(`${slug}: selection/baseline/chrome agree on identity`, () => {
  for (const f of [selection, baseline, oracle]) assert.equal(f.slug, slug);
  assert.equal(selection.wptRevision, baseline.wptRevision);
  assert.equal(selection.wptRevision, oracle.wptRevision);
});

test(`${slug}: pinned WPT source matches selection sha256`, () => {
  const repo = resolve(here, '..', '..');
  const abs = join(repo, selection.localSource);
  assert.ok(existsSync(abs), `local source present: ${selection.localSource}`);
  const got = createHash('sha256').update(readFileSync(abs)).digest('hex');
  assert.equal(got, selection.sourceSha256);
});

test(`${slug}: baseline carries the full four-lane set`, () => {
  for (const lane of LANES) assert.ok(lane in baseline.lanes, `missing lane ${lane}`);
});

test(`${slug}: baseline anchor (pass stays pass, drift fails)`, () => {
  // Current recorded status for every lane. If a lane later starts passing,
  // land the baseline update and the implementation fix in one commit.
  for (const lane of LANES) {
    const l = baseline.lanes[lane];
    assert.equal(l.status, 'UNSUPPORTED', `${slug} / ${lane}: baseline drifted`);
    assert.deepEqual(l.subtests, []);
  }
});

test(`${slug}: chrome oracle state is consistent with the baseline`, () => {
  assert.equal(oracle.captured, false);
  assert.equal(
    oracle.chromeExecutableSha256,
    '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'
  );
  assert.deepEqual(oracle.subtests, []);
});
