import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES } from './ranges.mjs';

test('range, traversal and collection sources have honest adapter status', () => {
  assert.equal(CASES.length, 115);
  assert.equal(new Set(CASES.map(row => row.path)).size, CASES.length);
  assert.equal(CASES.filter(row => row.support.npm === 'reviewed').length, 21);
  for (const row of CASES) {
    assert.match(row.path, /^dom\/(ranges|traversal|collections)\//);
    assert.ok(row.reason);
    for (const state of Object.values(row.support)) assert.ok(['reviewed', 'unsupported'].includes(state));
    if (/\.(?:window|any|worker)\.js$/.test(row.path)) assert.equal(row.support.chrome, 'unsupported');
  }
  assert.equal(CASES.find(row => row.path.endsWith('/TreeWalker-nextNode-detached-currentNode.window.js')).support.browserEnv, 'reviewed');
  assert.equal(CASES.find(row => row.path.endsWith('/Range-stringifier.html')).support.browserEnv, 'reviewed');
  assert.equal(CASES.find(row => row.path.endsWith('/Range-constructor.html')).support.browserEnv, 'reviewed');
});
