import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { runInNewContext } from 'node:vm';
import { createEnvironment } from '../src/runtime/index.mjs';

for (const fixture of ['base-order-round4', 'base-upgrade-round4']) {
  test(`${fixture} matches the fresh Chrome 158 control`, () => {
    const root = new URL(`./fixtures/${fixture}/`, import.meta.url);
    const source = readFileSync(new URL('probe.js', root), 'utf8');
    const control = JSON.parse(readFileSync(new URL('chrome158.json', root), 'utf8'));
    assert.equal(createHash('sha256').update(source).digest('hex'), control.probeSha256);
    const { document, window } = createEnvironment(undefined, { url: 'https://example.com/shop/list' });
    const actual = runInNewContext(source, { document, history: window.history, customElements: window.customElements, HTMLElement: window.HTMLElement });
    assert.deepEqual(JSON.parse(JSON.stringify(actual)), control.rows);
  });
}
