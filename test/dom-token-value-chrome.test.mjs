import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

test('classList value and brand follow Chrome', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  try {
    const e = env.window.document.createElement('i'), list = e.classList;
    for (const [value, expected] of [[' foo  bar foo ', ' foo  bar foo '], ['', ''], [null, 'null'], [42, '42']]) {
      list.value = value;
      assert.equal(e.getAttribute('class'), expected);
      assert.equal(String(list), expected);
    }
    assert.throws(() => { list.value = Symbol(); }, TypeError);
    list.value = { toString() { e.className = 'inner'; return 'outer'; } };
    assert.equal(e.className, 'outer');
    const proto = Object.getPrototypeOf(list), descriptor = Object.getOwnPropertyDescriptor(proto, 'value');
    assert.equal(descriptor.enumerable, true);
    assert.equal(descriptor.configurable, true);
    for (const fake of [{}, Object.create(proto), new Proxy(list, {})]) {
      assert.throws(() => descriptor.set.call(fake, 'x'), TypeError);
    }
    assert.equal(Object.prototype.toString.call(list), '[object DOMTokenList]');
    assert.deepEqual(Object.getOwnPropertyDescriptor(proto, Symbol.toStringTag), {value: 'DOMTokenList', writable: false, enumerable: false, configurable: true});
    assert.equal(e.classList, list);
  } finally { env.reset(); }
});
