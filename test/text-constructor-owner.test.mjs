import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

test('Text construction uses its window document and DOMString conversion', () => {
  const a = createEnvironment(), b = createEnvironment();
  try {
    for (const [args, data] of [[[], ''], [[undefined], ''], [[null], 'null'], [[123], '123'], [['hi', 'ignored'], 'hi']]) {
      const node = new a.window.Text(...args);
      assert.equal(node.ownerDocument, a.document);
      assert.equal(node.data, data);
      assert.equal(node.parentNode, null);
      assert.equal(Object.getPrototypeOf(node), a.window.Text.prototype);
    }
    assert.throws(() => new a.window.Text(Symbol()), TypeError);
    assert.equal(new b.window.Text('b').ownerDocument, b.document);
    class SubText extends a.window.Text {}
    const sub = new SubText({toString() { return 'sub'; }});
    assert.ok(sub instanceof SubText);
    assert.equal(sub.data, 'sub');
    assert.equal(sub.ownerDocument, a.document);
  } finally { a.reset(); b.reset(); }
});

test('constructed Text moves from template, fragment and shadow root across documents', () => {
  const env = createEnvironment();
  try {
    const { document, window } = env;
    for (const make of [() => document.createElement('template').content, () => new window.Document().createDocumentFragment(), () => new window.Document().createElement('div').attachShadow({mode:'closed'})]) {
      const fragment = make(), originalDocument = fragment.ownerDocument;
      const child = fragment.appendChild(new window.Text('hi'));
      assert.equal(child.ownerDocument, originalDocument);
      document.body.appendChild(fragment);
      assert.equal(fragment.childNodes.length, 0);
      assert.equal(child.ownerDocument, document);
      assert.equal(fragment.ownerDocument, originalDocument);
    }
  } finally { env.reset(); }
});
