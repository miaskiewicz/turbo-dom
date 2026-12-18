import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

function checkOrder(parent, expected) {
  let n = parent.firstChild;
  for (const child of expected) { assert.equal(n, child); n = n.nextSibling; }
  assert.equal(n, null);
  n = parent.lastChild;
  for (let i = expected.length - 1; i >= 0; i--) {
    assert.equal(n, expected[i]);
    n = n.previousSibling;
  }
  assert.equal(n, null);
}

test('sibling walks follow live children across edits, threshold changes and wholesale replacement', () => {
  const { document } = createEnvironment('<body><ul>' + '<li></li>'.repeat(128) + '</ul></body>');
  const list = document.body.firstChild;
  const nodes = Array.from(list.childNodes);
  checkOrder(list, nodes);
  assert.equal(nodes[9].previousSibling, nodes[8]);
  const first = nodes.shift();
  first.remove();
  assert.equal(first.nextSibling, null);
  assert.equal(first.previousSibling, null);
  checkOrder(list, nodes);
  list.append(first);
  nodes.push(first);
  assert.equal(nodes[10].previousSibling, nodes[9]);
  list.prepend(first);
  nodes.unshift(nodes.pop());
  assert.equal(nodes[10].nextSibling, nodes[11]);
  checkOrder(list, nodes);
  const old = list.__kids;
  list.innerHTML = '<li>new</li> x<!--c-->'.repeat(52);
  assert.equal(nodes[5].previousSibling, null);
  assert.equal(old[0], first);
  checkOrder(list, Array.from(list.childNodes));
  assert.equal(list.querySelectorAll('li + li').length, 51);
  assert.equal(list.querySelector('li:last-child'), list.childNodes[153]);
});

test('sibling walks remain local across adoption, shadow trees and interleaved traversals', () => {
  const { document } = createEnvironment();
  const other = createEnvironment().document;
  const source = document.createElement('ul'), host = other.createElement('div');
  const shadow = host.attachShadow({ mode: 'open' });
  source.innerHTML = '<li></li>'.repeat(152);
  shadow.innerHTML = '<b></b>'.repeat(144);
  const a = Array.from(source.childNodes), b = Array.from(shadow.childNodes);
  assert.equal(a[11].nextSibling, a[12]);
  assert.equal(b[3].previousSibling, b[2]);
  const child = a.splice(12, 1)[0];
  shadow.insertBefore(other.adoptNode(child), b[4]);
  b.splice(4, 0, child);
  assert.equal(child.ownerDocument, other);
  assert.equal(child.previousSibling, b[3]);
  assert.equal(a[12].previousSibling, a[11]);
  checkOrder(source, a);
  checkOrder(shadow, b);
  assert.equal(host.firstChild, null);
  const walker = other.createTreeWalker(shadow), iterator = other.createNodeIterator(shadow);
  assert.equal(iterator.nextNode(), shadow);
  for (const node of b) {
    assert.equal(walker.nextNode(), node);
    assert.equal(iterator.nextNode(), node);
  }
  assert.equal(iterator.nextNode(), null);
  assert.equal(walker.previousNode(), b.at(-2));
  b.pop().remove();
  assert.equal(iterator.referenceNode, b.at(-1));
  assert.equal(iterator.nextNode(), null);
  checkOrder(shadow, b);
});

test('sibling position stays private when public lookups and array methods are poisoned', () => {
  const { document } = createEnvironment();
  const parent = document.createElement('div');
  parent.innerHTML = '<i></i>'.repeat(152);
  const children = Array.from(parent.childNodes), snapshot = parent.__kids;
  const walker = document.createTreeWalker(parent);
  const fail = () => { throw new Error('guest lookup'); };
  Object.defineProperty(parent, '__children', { get: fail });
  Object.defineProperty(children[2], 'parentNode', { get: fail });
  const original = Array.prototype.indexOf;
  try {
    Array.prototype.indexOf = fail;
    Object.defineProperty(Array.prototype, 'siblingCursor', { get: fail, set: fail, configurable: true });
    assert.equal(children[2].previousSibling, children[1]);
    assert.equal(children[1].nextSibling, children[2]);
    assert.equal(walker.nextNode(), children[0]);
    assert.equal(walker.nextNode(), children[1]);
  } finally {
    delete Array.prototype.siblingCursor;
    Array.prototype.indexOf = original;
  }
  assert.equal(parent.__kids, snapshot);
  assert.equal(Object.isFrozen(snapshot), true);
  assert.equal(Object.hasOwn(snapshot, 'siblingCursor'), false);
});

test('stale document positions never identify new children after reset', () => {
  const html = '<!--item-->'.repeat(140) + '<html></html>';
  const env = createEnvironment(html);
  const old = env.document.firstChild;
  assert.equal(old.nextSibling, env.document.childNodes[1]);
  env.reset(html);
  assert.notEqual(env.document.firstChild, old);
  assert.equal(old.nextSibling, null);
  assert.equal(old.previousSibling, null);
  checkOrder(env.document, Array.from(env.document.childNodes));
});
