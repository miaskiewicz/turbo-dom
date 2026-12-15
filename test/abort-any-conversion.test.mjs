import { signalReason, weakSignalSubscription } from '../src/runtime/abort-signal-state.mjs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { AbortSignal, AbortController } from '../src/runtime/abort.mjs';
const source = readFileSync(new URL('./fixtures/abort-any-conversion-control.js', import.meta.url), 'utf8');
const evidence = JSON.parse(readFileSync(new URL('./fixtures/abort-any-conversion-chrome158.json', import.meta.url)));
test('any uses private signal slots and ordered Web IDL conversion like Chrome 158', () => {
  assert.equal(createHash('sha256').update(source).digest('hex'), evidence.probeSha256);
  assert.deepEqual(new Function('return ' + source)()(AbortSignal, AbortController), evidence.result);
});
test('native source reason overrides cannot affect runtime composites', () => {
  for (const aborted of [false, true]) {
    const controller = new globalThis.AbortController();
    if (aborted) controller.abort('native reason');
    Object.defineProperty(controller.signal, 'reason', {get(){throw Error('guest reason');}});
    const signal = AbortSignal.any([controller.signal]);
    if (!aborted) controller.abort('native reason');
    assert.equal(signal.reason, 'native reason');
  }
});

test('signalReason preserves branded conversion and ignores public overrides', () => {
  const controller = new AbortController(); controller.abort('private');
  Object.defineProperty(controller.signal, 'reason', {get(){throw Error('guest');}});
  assert.equal(signalReason(controller.signal), 'private');
  for (const signal of [null, undefined, {}, Object.create(AbortSignal.prototype), Object.create(globalThis.AbortSignal.prototype)]) assert.throws(() => signalReason(signal), TypeError);
  let calls = 0;
  const proxy = new Proxy({}, {get(){calls++; throw Error('guest');}});
  assert.throws(() => signalReason(proxy), TypeError); assert.equal(calls, 0);
});

test('weak signal subscriptions read genuine reason and can detach', () => {
  const source = new globalThis.AbortController(), target = {}, calls = [];
  weakSignalSubscription(source.signal, target, (value, reason) => calls.push([value, reason]));
  weakSignalSubscription(source.signal, target, () => calls.push('detached'))();
  source.abort('weak reason');
  assert.deepEqual(calls, [[target, 'weak reason']]);
});
