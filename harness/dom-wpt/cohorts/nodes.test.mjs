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

test('reviewed generated window test admits only npm and Chrome', () => {
  const row = CASES.find(item => item.path === 'dom/nodes/NodeList-live-mutations.window.js');
  assert.deepEqual(row.support, { npm: 'reviewed', browserEnv: 'unsupported', chrome: 'reviewed' });
});


test('reviewed XML fixtures remain Chrome-only', () => {
  for (const name of [
    'Document-getElementsByTagName-xhtml.xhtml',
    'ParentNode-querySelector-multiple-attributes-xml.xhtml',
    'ParentNode-querySelector-scope-numeric-id.xhtml',
    'ParentNode-querySelector-underscore-local-name.xhtml',
    'getElementsByClassName-10.xml',
    'getElementsByClassName-11.xml',
  ]) {
    const row = CASES.find(item => item.path === `dom/nodes/${name}`);
    assert.ok(row, name);
    assert.deepEqual(row.support, { npm: 'unsupported', browserEnv: 'unsupported', chrome: 'reviewed' });
  }
});

test('planner admits only exact reviewed Chrome URLs', async () => {
  const { plan } = await import('../battery-plan.mjs');
  const generated = 'dom/nodes/NodeList-live-mutations.window.js';
  const xml = 'dom/nodes/getElementsByClassName-10.xml';
  const files = [
    { path: generated, type: 'testharness', variants: [
      { url: '/dom/nodes/NodeList-live-mutations.window.html' },
      { url: '/dom/nodes/NodeList-live-mutations.window.html?x=1' },
    ] },
    { path: xml, type: 'testharness', variants: [
      { url: `/${xml}` }, { url: `/${xml}?x=1` },
    ] },
  ];
  const rows = plan(files, CASES);
  assert.deepEqual(rows.map(row => row.support.chrome), ['reviewed', 'unsupported', 'reviewed', 'unsupported']);
  assert.deepEqual(rows.slice(2).map(row => row.support.npm), ['unsupported', 'unsupported']);
});
