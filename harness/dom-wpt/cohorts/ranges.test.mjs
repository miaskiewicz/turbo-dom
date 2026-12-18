import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES } from './ranges.mjs';
import { CASES as CLASSIC_CASES } from './range-classic.mjs';
import { dispatch } from '../battery-run.mjs';
import { COHORT } from '../cohort.mjs';
import { RANGE_LOAD_CASES } from '../ranges-load-worker.mjs';

test('range, traversal and collection sources have honest adapter status', () => {
  assert.equal(CASES.length, 115);
  assert.equal(new Set(CASES.map(row => row.path)).size, CASES.length);
  assert.equal(CASES.filter(row => row.support.npm === 'reviewed').length, 44);
  for (const row of CASES) {
    assert.match(row.path, /^dom\/(ranges|traversal|collections)\//);
    assert.ok(row.reason);
    for (const state of Object.values(row.support)) assert.ok(['reviewed', 'unsupported', 'unreviewed'].includes(state));
    if (/\.(?:window|any|worker)\.js$/.test(row.path) && row.support.chrome === 'reviewed') assert.equal(row.support.browserEnv, 'reviewed');
  }
  assert.equal(CASES.find(row => row.path.endsWith('/TreeWalker-nextNode-detached-currentNode.window.js')).support.browserEnv, 'reviewed');
  assert.equal(CASES.find(row => row.path.endsWith('/HTMLCollection-live-mutations.window.js')).support.browserEnv, 'reviewed');
  assert.equal(CASES.find(row => row.path.endsWith('/Range-stringifier.html')).support.browserEnv, 'reviewed');
  assert.equal(CASES.find(row => row.path.endsWith('/Range-constructor.html')).support.browserEnv, 'reviewed');
  assert.equal(CASES.find(row => row.path.endsWith('/Range-cloneRange.html')).support.browserEnv, 'unreviewed');
  for(const name of ['appendData','insertData','deleteData']) assert.equal(CLASSIC_CASES.find(row=>row.path.endsWith(`/Range-mutations-${name}.html`)).support.browserEnv,'reviewed');
  for(const name of ['replaceData']) assert.equal(CLASSIC_CASES.find(row=>row.path.endsWith(`/Range-mutations-${name}.html`)).support.browserEnv,'unreviewed');
  assert.equal(CASES.find(row => row.path.endsWith('/Range-cloneContents-in-ShadowRoot.html')).support.browserEnv, 'reviewed');
  assert.equal(CASES.find(row => row.path.endsWith('/Range-cloneContents-in-ShadowRoot.html')).support.npm, 'unreviewed');
  assert.equal(CASES.find(row => row.path.endsWith('/TreeWalker-realm.html')).support.browserEnv, 'unsupported');
  assert.equal(CASES.find(row => row.path.endsWith('/TreeWalker-realm.html')).support.chrome, 'unreviewed');
  assert.equal(CASES.find(row => row.path.endsWith('/Range-in-shadow-after-the-shadow-removed.html')).support.chrome, 'unsupported');
});


test('every reviewed HTML browser fixture has a compatible worker', () => {
  for (const row of CASES.filter(row => row.support.browserEnv === 'reviewed' && row.path.endsWith('.html'))) {
    if (RANGE_LOAD_CASES.includes(row.path)) continue; // Routed by the load-aware adapter.
    const selected = dispatch({ source: row.path, url: '/' + row.path, support: row.support }, 'browserEnv', { probe: '/probe', documentProbe: '/document-probe' });
    assert.ok(selected, row.path);
    if (selected.script === 'browser-env-worker.mjs') assert.ok(COHORT.includes(row.path), row.path);
  }
});
