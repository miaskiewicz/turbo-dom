import test from 'node:test';
import assert from 'node:assert/strict';
import { CASES, CLASSIC_NPM_BLOBS, expectsClassicHost } from './range-classic.mjs';
import { NATIVE_CLASSIC_BLOBS } from '../native-classic-pins.mjs';

test('node position fixture is pinned and needs adapted-host evidence', () => {
  const file = 'dom/nodes/Node-compareDocumentPosition.html';
  const blob = '158eb4d8641718fb6b82919609311fe5febf222d';
  assert.equal(CLASSIC_NPM_BLOBS[file], blob);
  assert.equal(NATIVE_CLASSIC_BLOBS[file], blob);
  assert.deepEqual(CASES.find(row => row.path === file).support, {npm:'reviewed', browserEnv:'reviewed', chrome:'reviewed'});
  assert.equal(expectsClassicHost('npm', file), true);
  assert.equal(expectsClassicHost('browserEnv', file), true);
});
