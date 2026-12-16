import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

test('scoped abort interface descriptors match Chrome 158', () => {
  const { window } = createEnvironment('', { domConformance: 'spec' });
  const { AbortController, AbortSignal, EventTarget } = window;
  assert.equal(Object.getPrototypeOf(AbortController), Function.prototype);
  assert.equal(Object.getPrototypeOf(AbortController.prototype), Object.prototype);
  assert.equal(Object.getPrototypeOf(AbortSignal), EventTarget);
  assert.equal(AbortSignal.length, 0);
  assert.equal(AbortSignal.abort.length, 0);
  assert.equal(AbortController.prototype.abort.length, 0);
  assert.throws(() => new AbortSignal(), TypeError);
  for (const [Constructor, names] of [[AbortController, ['signal', 'abort']], [AbortSignal, ['aborted', 'reason', 'onabort', 'throwIfAborted']]]) {
    for (const name of names) assert.equal(Object.getOwnPropertyDescriptor(Constructor.prototype, name).enumerable, true);
    assert.deepEqual(Object.getOwnPropertyDescriptor(Constructor.prototype, Symbol.toStringTag), {
      value: Constructor.name, writable: false, enumerable: false, configurable: true,
    });
  }
  for (const name of ['abort', 'timeout', 'any']) assert.equal(Object.getOwnPropertyDescriptor(AbortSignal, name).enumerable, true);
});

test('scoped abort constructors retain native Request and fetch support', async () => {
  const { window } = createEnvironment('', { domConformance: 'spec' });
  const controller = new window.AbortController();
  const request = new window.Request('https://example.test/', { signal: controller.signal });
  assert.equal(await (await window.fetch('data:text/plain,ok', { signal: controller.signal })).text(), 'ok');
  const reason = new Error('cancel');
  controller.abort(reason);
  assert.equal(request.signal.reason, reason);
  await assert.rejects(window.fetch('data:text/plain,ok', { signal: controller.signal }), error => error === reason);
  assert.equal(window.AbortSignal.abort(reason).reason, reason);
});

test('default abort constructor parent preserves native interop', () => {
  const { window } = createEnvironment('');
  assert.equal(Object.getPrototypeOf(window.AbortSignal), window.EventTarget);
  assert.equal(window.AbortSignal.abort.length, 0);
  assert.equal(window.AbortController.prototype.abort.length, 0);
  const controller = new window.AbortController();
  const request = new globalThis.Request('https://example.test/', { signal: controller.signal });
  controller.abort('reason');
  assert.equal(request.signal.reason, 'reason');
});
