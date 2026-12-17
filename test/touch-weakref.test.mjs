import test from 'node:test';
import assert from 'node:assert/strict';

test('touch support still permits import without WeakRef and rejects explicit Observable scopes', async () => {
  const original = globalThis.WeakRef;
  try {
    globalThis.WeakRef = undefined;
    const { createEnvironment } = await import('../src/runtime/index.mjs');
    const input = await import('../src/runtime/touch-device.mjs');
    assert.equal(typeof input.dispatchHostTouches, 'function');
    assert.throws(() => createEnvironment('<body>', { observable: true }), {
      name: 'NotSupportedError',
      message: 'Observable scopes require WeakRef',
    });
  } finally {
    globalThis.WeakRef = original;
  }
});
