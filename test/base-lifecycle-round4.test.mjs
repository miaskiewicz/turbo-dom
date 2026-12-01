import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { runInNewContext } from 'node:vm';
import { createEnvironment } from '../src/runtime/index.mjs';

for (const fixture of ['base-order-round4', 'base-upgrade-round4', 'base-identity-round4', 'base-url-getters-round4']) {
  test(`${fixture} matches the fresh Chrome 158 control`, () => {
    const root = new URL(`./fixtures/${fixture}/`, import.meta.url);
    const source = readFileSync(new URL('probe.js', root), 'utf8');
    const control = JSON.parse(readFileSync(new URL((fixture === 'base-identity-round4' || fixture === 'base-url-getters-round4') ? 'chrome158.json' : 'chrome158-reviewed.json', root), 'utf8'));
    assert.equal(createHash('sha256').update(source).digest('hex'), control.probeSha256);
    const { document, window } = createEnvironment(undefined, { url: 'https://example.com/shop/list' });
    const actual = runInNewContext(source, { document, history: window.history, customElements: window.customElements, HTMLElement: window.HTMLElement });
    assert.deepEqual(JSON.parse(JSON.stringify(actual)), control.rows);
  });
}

test('base lifecycle identity does not consult the mutable internal namespace mirror', () => {
  const { document } = createEnvironment('<base href="assets/">', { url: 'https://example.com/shop/list' });
  const base = document.querySelector('base');
  Object.defineProperty(base, '__ns', { get() { throw new Error('author namespace getter'); } });
  const other = document.createElement('base');
  other.href = '/other/';
  document.head.append(other);
  assert.equal(document.baseURI, 'https://example.com/shop/assets/');
});

test('supported batch and same-position base moves match Chrome 158', () => {
  const root = new URL('./fixtures/base-moves-round4/', import.meta.url);
  const source = readFileSync(new URL('probe.js', root), 'utf8');
  const control = JSON.parse(readFileSync(new URL('chrome158.json', root), 'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'), control.probeSha256);
  const { document, window } = createEnvironment(undefined, { url: 'https://example.com/shop/list' });
  const actual = JSON.parse(JSON.stringify(runInNewContext(source, { document, history: window.history })));
  // npm has no moveBefore implementation; retain those rows for the native consumer.
  const supported = rows => rows.filter(row => !row.name.includes('moveBefore'));
  assert.equal(supported(control.rows).length, 8);
  assert.deepEqual(supported(actual), supported(control.rows));
});
