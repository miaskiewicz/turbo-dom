import { test } from 'node:test';
import assert from 'node:assert/strict';
import { validRuntimeAbortProvider } from './runtime-abort-provider.mjs';
import { AbortController, AbortSignal } from '../../src/runtime/abort.mjs';
import { Event } from '../../src/runtime/events.mjs';
const provider = { AbortController, AbortSignal, Event, DOMException: globalThis.DOMException };
test('provider proof accepts real runtime algorithms', () => assert.equal(validRuntimeAbortProvider(provider), true));
test('provider proof rejects host, fake and broken delivery', () => {
  assert.equal(validRuntimeAbortProvider(globalThis), false);
  assert.equal(validRuntimeAbortProvider({...provider, AbortController:class {}}), false);
  assert.equal(validRuntimeAbortProvider({...provider, Event:class {}}), false);
  assert.equal(validRuntimeAbortProvider({...provider, AbortSignal:class extends AbortSignal {}}), false);
});
