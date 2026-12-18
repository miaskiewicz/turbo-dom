import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

export function iteratorCases(document) {
  const root = document.createElement('div');
  root.innerHTML = '<a><b></b></a><c></c>';
  const [a, c] = root.children, b = a.firstChild;
  const name = node => node && node.nodeName.toLowerCase();
  const it = document.createNodeIterator(root);
  const steps = [];
  for (let i = 0; i < 6; i++) steps.push([name(it.nextNode()), name(it.referenceNode), it.pointerBeforeReferenceNode]);
  for (let i = 0; i < 6; i++) steps.push([name(it.previousNode()), name(it.referenceNode), it.pointerBeforeReferenceNode]);
  const filtered = document.createNodeIterator(root, 1, n => n === a ? 2 : 1);
  const accepted = [];
  for (let n; (n = filtered.nextNode());) accepted.push(name(n));
  const before = document.createNodeIterator(root);
  before.nextNode(); before.nextNode(); before.nextNode(); before.previousNode();
  a.remove();
  const removal = [name(before.referenceNode), before.pointerBeforeReferenceNode, name(before.nextNode())];
  const all = document.createNodeIterator(root); all.nextNode(); all.nextNode();
  root.textContent = '';
  const replacement = [name(all.referenceNode), all.pointerBeforeReferenceNode, name(all.nextNode())];
  root.appendChild(c);
  let recursive;
  const active = document.createNodeIterator(root, 1, () => { try { active.nextNode(); } catch (e) { recursive = e.name; } return 1; });
  active.nextNode();
  const mutating = document.createNodeIterator(root, 1, n => { if (n === c) c.remove(); return 1; });
  mutating.nextNode(); const returned = mutating.nextNode();
  return { steps, accepted, removal, replacement, recursive, mutation: [name(returned), name(mutating.referenceNode), mutating.pointerBeforeReferenceNode], tag: Object.prototype.toString.call(it) };
}

test('NodeIterator traversal, filters and removals match Chrome 158', () => {
  const { document, window } = createEnvironment('<html><body></body></html>');
  assert.deepEqual(iteratorCases(document), {
    steps: [['div','div',false],['a','a',false],['b','b',false],['c','c',false],[null,'c',false],[null,'c',false],['c','c',true],['b','b',true],['a','a',true],['div','div',true],[null,'div',true],[null,'div',true]],
    accepted: ['div','b','c'], removal: ['c',true,'c'], replacement: ['div',false,null], recursive: 'InvalidStateError', mutation: ['c','div',false], tag: '[object NodeIterator]',
  });
  const iterator = document.createNodeIterator(document, 1, null);
  assert.equal(iterator.root, document);
  assert.equal(iterator.whatToShow, 1);
  assert.equal(iterator.filter, null);
  assert.throws(() => new window.NodeIterator(), TypeError);
  assert.throws(() => window.NodeIterator.prototype.detach.call({}), TypeError);
  assert.equal(document.createNodeIterator(document).detach(), undefined);
  assert.throws(() => document.createNodeIterator(null), TypeError);
  assert.throws(() => document.createNodeIterator(document, 1, 0), TypeError);
  assert.throws(() => document.createNodeIterator(document, 1, {}).nextNode(), TypeError);
});


test('removal bookkeeping does not call guest iterator or contains methods', () => {
  const { document } = createEnvironment('<html><body></body></html>');
  const root = document.createElement('div');
  root.innerHTML = '<a></a><b></b>';
  const [a, b] = root.children;
  const it = document.createNodeIterator(root);
  it.nextNode(); it.nextNode();
  a.contains = () => { throw new Error('guest contains'); };
  it.__remove = () => { throw new Error('guest iterator'); };
  a.remove();
  assert.equal(it.referenceNode, root);
  assert.equal(it.nextNode(), b);
  b.contains = () => { throw new Error('guest contains'); };
  root.textContent = '';
  assert.equal(it.referenceNode, root);
  assert.throws(() => document.createNodeIterator(root, 1, () => 1n).nextNode(), TypeError);
});
