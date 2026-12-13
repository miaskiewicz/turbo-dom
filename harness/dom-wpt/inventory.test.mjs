import { test } from 'node:test';
import assert from 'node:assert/strict';
import { inventory, WPT_REVISION } from './inventory.mjs';

const paths = ['dom/nodes/a.html', 'dom/nodes/b.html', 'dom/nodes/test.any.js',
  'dom/nodes/support/fixture.html', 'dom/traversal/readme.txt'];

test('inventory counts unrun, unsupported and completed files separately', () => {
  const report = { revision: WPT_REVISION, reports: [{ file: paths[0], outcome: 'complete',
    complete: { status: 0 }, results: [{ status: 0 }, { status: 1 }] }] };
  const { counts, files } = inventory(paths, report);
  assert.deepEqual(counts, { tracked: 5, possibleTests: 3, htmlCandidates: 2,
    unsupportedCandidates: 1, reviewedCandidates: 0, unreviewedCandidates: 3, otherFiles: 2, selected: 1, passed: 0, failed: 1,
    harnessError: 0, timeout: 0, unsupportedSelected: 0, nativeCoreUnsupported: 0, notRun: 2 });
  assert.equal(files[0].status, 'failed-or-incomplete');
  assert.equal(files[1].status, 'unsupported-by-adapter');
  assert.equal(files[2].status, 'unsupported-by-adapter');
  assert.equal(files[3].status, 'not-applicable');
});

test('inventory rejects stale, duplicate and untracked reports', () => {
  assert.throws(() => inventory(paths, { revision: 'wrong', reports: [] }));
  const row = { file: 'dom/nodes/a.html', outcome: 'timeout' };
  assert.throws(() => inventory(paths, { revision: WPT_REVISION, reports: [row, row] }));
  assert.throws(() => inventory(paths, { revision: WPT_REVISION, reports: [{ file: 'dom/missing.html' }] }));
});

test('incomplete WPT files cannot count as passing', () => {
  const report = { revision: WPT_REVISION, reports: [{ file: paths[0], outcome: 'complete',
    complete: { status: 1 }, results: [{ status: 0 }] }, { file: paths[1], outcome: 'timeout' }] };
  const { counts } = inventory(paths, report);
  assert.equal(counts.passed, 0);
  assert.equal(counts.harnessError, 1);
  assert.equal(counts.timeout, 1);
});

test('selected unsupported files remain explicit', () => {
  const report = { revision: WPT_REVISION, reports: [{ file: paths[1], outcome: 'unsupported' }] };
  const { counts, files } = inventory(paths, report);
  assert.equal(counts.unsupportedSelected, 1);
  assert.equal(files[1].status, 'unsupported-by-adapter');
  assert.equal(counts.harnessError, 0);
});

test('native core marks all WPT candidates unsupported', () => {
  const { counts, files } = inventory(paths, null, true);
  assert.equal(counts.nativeCoreUnsupported, 3);
  assert.equal(counts.notRun, 3);
  assert.equal(files[0].status, 'unsupported-by-native-core');
  assert.throws(() => inventory(paths, { revision: WPT_REVISION, reports: [] }, true));
});
