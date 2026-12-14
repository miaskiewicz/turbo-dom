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
