import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES } from './nodes.mjs';

test('node cohort keeps distinct sources and explicit adapter decisions', () => {
  assert.ok(CASES.length > 400);
  assert.equal(new Set(CASES.map(row => row.path)).size, CASES.length);
  for (const row of CASES) {
    assert.match(row.path, /^dom\//);
    assert.ok(row.reason);
    assert.deepEqual(Object.keys(row.support).sort(), ['browserEnv', 'chrome', 'npm']);
    for (const status of Object.values(row.support)) assert.ok(['reviewed', 'unsupported'].includes(status));
  }
});

test('parser, realm, async and generated sources are not silently admitted', () => {
  for (const path of [
    'dom/nodes/Node-appendChild.html',
    'dom/nodes/Document-createElement.html',
    'dom/nodes/MutationObserver-attributes.html',
    'dom/nodes/Attr-prefix-xhtml.xhtml',
    'dom/slot-recalc.html',
  ]) {
    const row = CASES.find(item => item.path === path);
    assert.ok(row, path);
    assert.deepEqual(row.support, { npm: 'unsupported', browserEnv: 'unsupported', chrome: 'unsupported' });
  }
});

test('reviewed fixtures avoid parser-time effects and other realms', () => {
  for (const path of [
    'dom/nodes/CharacterData-appendData.html',
    'dom/nodes/Element-setAttributeNodeNS.html',
    'dom/nodes/Node-isSameNode.html',
    'dom/nodes/attributes-namednodemap.html',
  ]) {
    const row = CASES.find(item => item.path === path);
    assert.ok(row, path);
    assert.deepEqual(row.support, { npm: 'reviewed', browserEnv: 'reviewed', chrome: 'reviewed' });
  }
});

test('reviewed generated window test is limited to npm adapter', () => {
  const row = CASES.find(item => item.path === 'dom/nodes/NodeList-live-mutations.window.js');
  assert.deepEqual(row.support, { npm: 'reviewed', browserEnv: 'unsupported', chrome: 'unsupported' });
});
