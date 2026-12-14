import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

test('host abort reasons use the exposed DOMException constructor', () => {
  const { window } = createEnvironment();
  assert.equal(window.DOMException, globalThis.DOMException);
  const controller = new window.AbortController();
  controller.abort();
  assert.ok(controller.signal.reason instanceof window.DOMException);
  assert.equal(controller.signal.reason.name, 'AbortError');
  assert.equal(controller.signal.reason.code, 20);
  const error = new window.DOMException('x', 'NotFoundError');
  assert.equal(error.message, 'x');
});
