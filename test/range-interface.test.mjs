import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

test('Range constructor uses its window document and shares createRange prototype', () => {
  const a = createEnvironment('<html><body></body></html>');
  const b = createEnvironment('<html><body></body></html>');
  for (const env of [a, b]) {
    const range = new env.window.Range();
    assert.equal(range.startContainer, env.document);
    assert.equal(range.endContainer, env.document);
    assert.equal(range.startOffset, 0);
    assert.equal(range.endOffset, 0);
    assert.ok(range.collapsed);
    assert.equal(Object.prototype.toString.call(range), '[object Range]');
    assert.ok(env.document.createRange() instanceof env.window.Range);
    assert.equal(env.window.Range.START_TO_START, 0);
    assert.equal(env.window.Range.START_TO_END, 1);
    assert.equal(env.window.Range.END_TO_END, 2);
    assert.equal(env.window.Range.END_TO_START, 3);
    for (const target of [env.window.Range, env.window.Range.prototype]) {
      assert.deepEqual(Object.getOwnPropertyDescriptor(target, 'START_TO_START'), {
        value: 0, writable: false, enumerable: true, configurable: false,
      });
    }
  }
  assert.notEqual(new a.window.Range().startContainer, b.document);
  assert.throws(() => a.window.Range(), TypeError);
});

// Pinned Chrome 158 exposes these constants on both the interface and prototype.
test('Node document position constants match Chrome descriptors', () => {
  const { window } = createEnvironment('<html><body></body></html>');
  for (const [name, value] of Object.entries({
    DOCUMENT_POSITION_DISCONNECTED: 1, DOCUMENT_POSITION_PRECEDING: 2,
    DOCUMENT_POSITION_FOLLOWING: 4, DOCUMENT_POSITION_CONTAINS: 8,
    DOCUMENT_POSITION_CONTAINED_BY: 16, DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC: 32,
  })) {
    for (const target of [window.Node, window.Node.prototype]) {
      assert.deepEqual(Object.getOwnPropertyDescriptor(target, name), {
        value, writable: false, enumerable: true, configurable: false,
      });
    }
  }
});

test('Range comparison converts how as an unsigned short', () => {
  const { document } = createEnvironment('<html><body></body></html>');
  const element = document.createElement('a');
  const range = document.createRange();
  range.selectNodeContents(element);
  for (const how of [NaN, 1.5, 65536, 65539]) {
    assert.equal(range.compareBoundaryPoints(how, range), 0);
  }
  for (const how of [-1, 4]) {
    assert.throws(() => range.compareBoundaryPoints(how, range), { name: 'NotSupportedError' });
  }
  assert.throws(() => range.compareBoundaryPoints(1n, range), TypeError);
});

test('disconnected node order is stable and has the required flags', () => {
  const { document } = createEnvironment('<html><body></body></html>');
  const a = document.createElement('a'), b = document.createElement('b');
  const first = a.compareDocumentPosition(b), reverse = b.compareDocumentPosition(a);
  assert.ok(first === 35 || first === 37);
  assert.equal(first ^ reverse, 6);
  assert.equal(a.compareDocumentPosition(b), first);
  assert.equal(a.compareDocumentPosition(a), 0);
  const child = document.createElement('span');
  a.appendChild(child);
  assert.equal(child.compareDocumentPosition(b), first);
});

test('disconnected ordering stays stable across adoption and reparenting', () => {
  const first = createEnvironment('<html><body></body></html>');
  const second = createEnvironment('<html><body></body></html>');
  const a = first.document.createElement('a');
  const b = first.document.createElement('b');
  const reverseFirst = b.compareDocumentPosition(a);
  assert.equal(reverseFirst ^ a.compareDocumentPosition(b), 6);
  second.document.adoptNode(a);
  assert.equal(b.compareDocumentPosition(a), reverseFirst);
  first.document.body.appendChild(b);
  first.document.body.appendChild(a);
  assert.equal(b.compareDocumentPosition(a), 4);
  a.remove();
  const detached = b.compareDocumentPosition(a);
  assert.ok(detached === 35 || detached === 37);
  assert.equal(detached ^ a.compareDocumentPosition(b), 6);
  assert.equal(b.compareDocumentPosition(a), detached);
});
