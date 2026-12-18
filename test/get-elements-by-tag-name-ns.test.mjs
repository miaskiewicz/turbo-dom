import test from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

const HTML = 'http://www.w3.org/1999/xhtml';

test('namespace tag lookup matches local names and namespaces exactly', () => {
  const env = createEnvironment('<!doctype html><main><p></p></main>');
  try {
    const d = env.document, root = d.querySelector('main');
    const upper = d.createElementNS('urn:test', 'x:BODY');
    const lower = d.createElementNS('urn:test', 'body');
    const empty = d.createElementNS(null, 'body');
    root.append(upper, lower, empty);
    for (const context of [d, root]) {
      assert.deepEqual([...context.getElementsByTagNameNS('urn:test', 'BODY')], [upper]);
      assert.deepEqual([...context.getElementsByTagNameNS('urn:test', 'body')], [lower]);
      assert.deepEqual([...context.getElementsByTagNameNS('*', 'body')], [d.body, lower, empty].filter(n => n !== d.body || context === d));
      for (const ns of [null, undefined, '']) assert.deepEqual([...context.getElementsByTagNameNS(ns, '*')], [empty]);
      assert.deepEqual([...context.getElementsByTagNameNS(HTML, 'p')], [root.firstChild]);
      assert.equal(context.getElementsByTagNameNS('urn:absent', '*').length, 0);
      assert.equal(context.getElementsByTagNameNS('urn:test', 'x:BODY').length, 0);
    }
    assert.deepEqual([...root.getElementsByTagNameNS('*', '*')], [root.firstChild, upper, lower, empty]);
    assert.equal(upper.getElementsByTagNameNS('urn:test', 'BODY').length, 0);
    assert.equal(upper.getElementsByTagNameNS('*', '*').length, 0);
  } finally { env.reset(); }
});

test('namespace collections stay live across edits and adoption', () => {
  const env = createEnvironment('<!doctype html><main></main>');
  try {
    const d = env.document, root = d.querySelector('main');
    const all = d.getElementsByTagNameNS('urn:test', '*');
    const subtree = root.getElementsByTagNameNS('urn:test', '*');
    assert.equal(all.length, 0);
    assert.equal(subtree.length, 0);
    const child = d.createElementNS('urn:test', 'x:Item');
    root.append(child);
    assert.deepEqual([...all], [child]);
    assert.equal(subtree.namedItem('id'), null);
    child.id = 'id';
    assert.equal(subtree.namedItem('id'), child);
    const other = d.implementation.createDocument(null, 'root');
    other.documentElement.append(other.adoptNode(root));
    assert.equal(all.length, 0);
    assert.deepEqual([...subtree], [child]);
    child.remove();
    assert.equal(subtree.length, 0);
  } finally { env.reset(); }
});

test('namespace tag lookup checks brands and converts both arguments in order', () => {
  const env = createEnvironment();
  try {
    const d = env.document;
    for (const context of [d, d.documentElement]) {
      const lookup = context.getElementsByTagNameNS;
      assert.throws(() => lookup.call({}, '*', '*'), TypeError);
      assert.throws(() => lookup.call(context), TypeError);
      assert.throws(() => lookup.call(context, '*'), TypeError);
      assert.throws(() => lookup.call(context, Symbol(), '*'), TypeError);
      assert.throws(() => lookup.call(context, '*', Symbol()), TypeError);
      const calls = [];
      const namespace = { toString() { calls.push('namespace'); return '*'; } };
      const name = { toString() { calls.push('name'); return 'html'; } };
      const result = lookup.call(context, namespace, name);
      assert.deepEqual(calls, ['namespace', 'name']);
      assert.equal(result.length, context === d ? 1 : 0);
    }
  } finally { env.reset(); }
});

test('namespace collections handle deep parsed trees in document order', () => {
  const depth = 15000;
  const env = createEnvironment('<!doctype html><main>' + '<div>'.repeat(depth) + '</div>'.repeat(depth) + '</main>');
  try {
    const root = env.document.querySelector('main');
    const nodes = [...root.getElementsByTagNameNS('*', '*')];
    assert.equal(nodes.length, depth);
    assert.equal(nodes[0], root.firstChild);
    assert.equal(nodes.at(-1).firstChild, null);
  } finally { env.reset(); }
});
