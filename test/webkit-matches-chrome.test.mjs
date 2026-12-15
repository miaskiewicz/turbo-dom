import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

test('webkitMatchesSelector has Chrome alias surface and receiver checks', () => {
  const a = createEnvironment('<!doctype html><body><i class="x"></i></body>');
  const b = createEnvironment('<!doctype html><body><i class="x"></i></body>');
  try {
    const p = a.window.Element.prototype, d = Object.getOwnPropertyDescriptor(p, 'webkitMatchesSelector');
    assert.deepEqual([d.value.name, d.value.length, d.writable, d.enumerable, d.configurable, d.value === p.matches], ['webkitMatchesSelector', 1, true, true, true, false]);
    const e = b.window.document.querySelector('i');
    assert.equal(d.value.call(e, '.x'), true);
    assert.equal(d.value.call(e, {toString() { return '.x'; }}), true);
    const failure = new Error('conversion');
    assert.throws(() => d.value.call(e, {toString() { throw failure; }}), error => error === failure);
    assert.equal(d.value.call(e, {toString() { e.className = 'y'; return '.y'; }}), true);
    assert.throws(() => d.value.call(e), TypeError);
    assert.throws(() => d.value.call(e, Symbol()), TypeError);
    for (const fake of [{}, Object.create(p), a.window.document, new Proxy(e, {})]) {
      let calls = 0;
      assert.throws(() => d.value.call(fake, {toString() { calls++; return '*'; }}), TypeError);
      assert.equal(calls, 0);
    }
  } finally { a.reset(); b.reset(); }
});
