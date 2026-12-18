import test from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

test('DocumentFragment constructor uses its window document', () => {
  const first = createEnvironment('<body></body>');
  const second = createEnvironment('<body></body>');
  const Constructor = first.window.DocumentFragment;
  const fragment = new Constructor(second.document);
  assert.equal(fragment.ownerDocument, first.document);
  assert.equal(new second.window.DocumentFragment().ownerDocument, second.document);
  assert.equal(first.document.createDocumentFragment().ownerDocument, first.document);
  assert.ok(fragment instanceof Constructor);
  assert.ok(first.document.createDocumentFragment() instanceof Constructor);
  assert.throws(() => Constructor(), TypeError);
  class Extended extends Constructor {}
  const extended = new Extended();
  assert.equal(extended.ownerDocument, first.document);
  assert.ok(extended instanceof Extended);
  const child = first.document.createElement('span');
  fragment.append(child);
  assert.equal(fragment.cloneNode(true).firstChild.ownerDocument, first.document);
  second.document.adoptNode(fragment);
  assert.equal(fragment.ownerDocument, second.document);
  assert.equal(child.ownerDocument, second.document);
  first.reset();
  assert.equal(new Constructor().ownerDocument, first.document);
  assert.equal(new first.window.DocumentFragment().ownerDocument, first.document);
});
