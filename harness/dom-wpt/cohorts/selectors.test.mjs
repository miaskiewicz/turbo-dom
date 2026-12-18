import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { CASES, CROSS_SPEC_CASES } from './selectors.mjs';

test('selector manifests use unique paths and explicit adapter status', () => {
  const all = [...CASES, ...CROSS_SPEC_CASES];
  assert.equal(new Set(all.map(({ path }) => path)).size, all.length);
  for (const entry of all) {
    assert.ok(entry.reason);
    assert.deepEqual(Object.keys(entry.support).sort(), ['browserEnv', 'chrome', 'npm']);
    for (const value of Object.values(entry.support)) {
      assert.ok(['reviewed', 'unsupported', 'unreviewed'].includes(value));
    }
  }
  assert.ok(CASES.every(({ path }) => path.startsWith('dom/') || path.startsWith('domxpath/')));
  assert.ok(CROSS_SPEC_CASES.every(({ path }) => path.startsWith('css/selectors/')));
  assert.ok(CROSS_SPEC_CASES.every(({ support }) => Object.values(support).every(value => value === 'unreviewed')));
});

test('reviewed and unavailable examples remain clearly distinguished', () => {
  const get = path => CASES.find(entry => entry.path === path);
  assert.equal(get('dom/nodes/DocumentFragment-querySelectorAll-after-modification.html').support.browserEnv, 'reviewed');
  assert.equal(get('dom/collections/HTMLCollection-empty-name.html').support.browserEnv, 'reviewed');
  assert.equal(get('dom/xpath-result-single-node-value-nullable.html').support.npm, 'reviewed');
  assert.equal(get('dom/nodes/NodeList-live-mutations.window.js').support.chrome, 'reviewed');
  assert.ok(CROSS_SPEC_CASES.length > CASES.length);
});


test('XML controls require the XML Chrome worker', () => {
  const row = CASES.find(entry => entry.path === 'dom/nodes/getElementsByClassName-10.xml');
  assert.deepEqual(row.support, { npm: 'unsupported', browserEnv: 'reviewed', chrome: 'reviewed' });
});


test('reviewed collection fixtures have document-probe routes', async () => {
  const { DOCUMENT_CASES } = await import('../browser-env-document.mjs');
  for (const name of [
    'HTMLCollection-as-prototype', 'HTMLCollection-delete', 'HTMLCollection-empty-name',
    'HTMLCollection-iterator', 'HTMLCollection-live-item-removal', 'HTMLCollection-own-props',
    'HTMLCollection-supported-property-indices', 'HTMLCollection-supported-property-names',
    'domstringmap-supported-property-names', 'namednodemap-supported-property-names',
  ]) {
    const path = `dom/collections/${name}.html`;
    assert.equal(CASES.find(row => row.path === path).support.browserEnv, 'reviewed');
    assert.ok(DOCUMENT_CASES.includes(path), path);
  }
});


test('reviewed CSS cases are absent from generic unreviewed inventory', async () => {
  const { CASES: css } = await import('./css-selector-query.mjs');
  const generic = new Set(CROSS_SPEC_CASES.map(row => row.path));
  for (const row of css) assert.ok(!generic.has(row.path), row.path);
  const missing = CASES.find(row => row.path === 'dom/collections/HTMLCollection-detached-root-gc.html');
  assert.equal(missing.support.chrome, 'unreviewed');
});

test('removed-elements selector uses the native document probe', () => {
  const row=CASES.find(entry=>entry.path==='dom/nodes/ParentNode-querySelectorAll-removed-elements.html');
  assert.equal(row.support.browserEnv,'reviewed');
});
