import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { runInNewContext } from 'node:vm';
import { createEnvironment } from '../src/runtime/index.mjs';

test('structural shadow bases refresh the light document base like actual Chrome', () => {
  const root = new URL('./fixtures/base-shadow-round1/', import.meta.url);
  const source = readFileSync(new URL('probe.js', root), 'utf8');
  const control = JSON.parse(readFileSync(new URL('chrome158.json', root), 'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'), control.probeSha256);
  // npm has no moveBefore API: retain the exact probe and run its other ten rows.
  const lines = source.split('\n'), supported = lines.filter(line => !line.includes('.moveBefore('));
  assert.equal(lines.length - supported.length, 2);
  const { document, window } = createEnvironment(undefined, { url: 'https://example.com/shop/list' });
  const actual = runInNewContext(supported.join('\n'), { document, history: window.history });
  const expected = control.rows.filter(row => !row.label.includes('moveBefore'));
  assert.equal(expected.length, 10);
  assert.deepEqual(JSON.parse(JSON.stringify(actual)), expected);
});

test('closed and nested shadow bookkeeping uses captured host identities', () => {
  const { document, window } = createEnvironment('<base href="assets/"><div id=host></div>', { url: 'https://example.com/shop/list' });
  const host = document.getElementById('host'), shadow = host.attachShadow({ mode: 'closed' });
  const nested = document.createElement('div'); shadow.append(nested);
  const inner = nested.attachShadow({ mode: 'closed' });
  const base = document.createElement('base'); base.href = 'ignored/';
  inner.append(base, document.createElement('base'));
  Object.defineProperty(shadow, 'host', { get() { throw new Error('author shadow host getter'); } });
  Object.defineProperty(inner, 'host', { get() { throw new Error('author inner host getter'); } });
  Object.defineProperty(host, 'getRootNode', { value() { throw new Error('author getRootNode'); } });
  window.history.replaceState(null, '', '/new/list');
  base.remove();
  assert.equal(document.baseURI, 'https://example.com/new/assets/');
  window.history.replaceState(null, '', '/later/list');
  document.body.replaceChildren();
  assert.equal(document.baseURI, 'https://example.com/later/assets/');
});

test('parsed ancestor removal detects a shadow base even when its SoA has no base tags', () => {
  const { document, window } = createEnvironment('<main><section><div id=host></div></section></main>', { url: 'https://example.com/shop/list' });
  const light = document.createElement('base'); light.href = 'assets/'; document.head.append(light);
  const host = document.getElementById('host'), root = host.attachShadow({ mode: 'open' });
  const base = document.createElement('base'); root.append(base);
  window.history.replaceState(null, '', '/new/list');
  document.querySelector('main').remove();
  assert.equal(document.baseURI, 'https://example.com/new/assets/');
});

test('adopted shadow hosts keep lifecycle detection armed in the destination', () => {
  const source = createEnvironment('<div id=host></div>');
  const host = source.document.getElementById('host'), root = host.attachShadow({ mode: 'closed' });
  root.append(source.document.createElement('base'));
  const { document, window } = createEnvironment('<main id=target></main>', { url: 'https://example.com/shop/list' });
  const light = document.createElement('base'); light.href = 'assets/'; document.head.append(light);
  document.getElementById('target').append(document.adoptNode(host));
  window.history.replaceState(null, '', '/new/list');
  document.getElementById('target').remove();
  assert.equal(document.baseURI, 'https://example.com/new/assets/');
});

test('detached shadow structural changes do not refresh and empty created nodes stay lazy', () => {
  const { document, window } = createEnvironment('<base href="assets/"><div id=host></div>', { url: 'https://example.com/shop/list' });
  const host = document.getElementById('host'), shadow = host.attachShadow({ mode: 'closed' });
  host.remove();
  window.history.replaceState(null, '', '/new/list');
  shadow.append(document.createElement('base'));
  assert.equal(document.baseURI, 'https://example.com/shop/assets/');
  const empty = document.createElement('div');
  document.body.append(empty);
  assert.equal(empty.__kids, null);
  assert.equal(document.baseURI, 'https://example.com/shop/assets/');
});
