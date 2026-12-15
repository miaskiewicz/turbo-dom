import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

test('query selectors convert once before reading the tree', () => {
  const env = createEnvironment('<!doctype html><body><i id="old"></i></body>');
  try {
    const { document } = env, root = document.body;
    assert.equal(root.querySelector('#old').id, 'old');
    let calls = 0;
    const found = root.querySelector({toString() { calls++; root.firstChild.id = 'new'; return '#new'; }});
    assert.equal(found.id, 'new');
    assert.equal(calls, 1);
    assert.equal(root.querySelectorAll(['i', 'b']).length, 1);
    const fragment = document.createDocumentFragment(), child = document.createElement('i');
    fragment.appendChild(child);
    assert.equal(fragment.querySelector(['i']), child);
    assert.equal(document.querySelector({toString() { return '#new'; }}), found);
  } finally { env.reset(); }
});

test('query selectors validate receivers, arity and string conversion', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  try {
    const { document, Element, Document, DocumentFragment } = env.window;
    for (const [owner, receiver] of [[Element.prototype, document.body], [Document.prototype, document], [DocumentFragment.prototype, document.createDocumentFragment()]]) {
      for (const name of ['querySelector', 'querySelectorAll']) {
        const method = owner[name];
        assert.throws(() => method.call(receiver), TypeError);
        assert.throws(() => method.call(receiver, Symbol('x')), TypeError);
        assert.throws(() => method.call(receiver, {toString() { throw new Error('marker'); }}), /marker/);
        let calls = 0;
        assert.throws(() => method.call({}, {toString() { calls++; return 'i'; }}), TypeError);
        assert.equal(calls, 0);
        assert.doesNotThrow(() => method.call(receiver, undefined));
      }
    }
  } finally { env.reset(); }
});
