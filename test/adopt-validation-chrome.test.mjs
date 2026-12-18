import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { createEnvironment } from '../src/runtime/index.mjs';

test('adoptNode rejects Documents, shadow roots and invalid brands', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  try {
    const { document, Document } = env.window, adopt = Document.prototype.adoptNode;
    let traps = 0;
    const proxy = new Proxy(document, {get() { traps++; throw new Error('guest'); }, getPrototypeOf() { traps++; throw new Error('guest'); }});
    for (const value of [undefined, null, {}, proxy]) assert.throws(() => adopt.call(document, value), TypeError);
    assert.equal(traps, 0);
    assert.throws(() => adopt.call({}, document), TypeError);
    assert.throws(() => adopt.call(document), TypeError);
    const root = document.documentElement;
    assert.throws(() => adopt.call(document, document), {name:'NotSupportedError'});
    assert.equal(document.documentElement, root);
    for (const mode of ['open', 'closed']) {
      const host = document.createElement('i'), root = host.attachShadow({mode});
      assert.throws(() => adopt.call(document, root), {name:'HierarchyRequestError'});
      assert.equal(root.host, host);
    }
    const fragment = document.createDocumentFragment(); fragment.__isShadowRoot = true;
    assert.equal(adopt.call(document, fragment), fragment);
    const other = createEnvironment('<!doctype html><body></body>');
    try {
      const foreign = other.document.createElement('i');
      assert.equal(adopt.call(document, foreign), foreign);
      assert.equal(foreign.ownerDocument, document);
      assert.throws(() => adopt.call(other.document, document), {name:'NotSupportedError'});
    } finally { other.reset(); }
  } finally { env.reset(); }
});
test('adoptNode validation matches pinned Chrome', () => {
  const source = readFileSync(new URL('./fixtures/adopt-validation-probe.js', import.meta.url), 'utf8');
  const control = JSON.parse(readFileSync(new URL('./fixtures/adopt-validation-chrome158.json', import.meta.url)));
  assert.equal(control.chromeSha256, '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
  assert.equal(createHash('sha256').update(source).digest('hex'), control.probeSha256);
  const env = createEnvironment('<!doctype html><body></body>');
  try { assert.deepEqual(new Function('Document', `return (${source})`)(env.window.Document)(env.document), control.result); }
  finally { env.reset(); }
});

test.todo('adoption ignores a nodeType expando like Chrome (pre-existing gap)', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  try {
    const other = env.document.createElement('i');
    Object.defineProperty(other, 'nodeType', {get() { throw new Error('guest'); }});
    const target = env.document.implementation.createHTMLDocument('x');
    assert.equal(target.adoptNode(other), other);
  } finally { env.reset(); }
});
