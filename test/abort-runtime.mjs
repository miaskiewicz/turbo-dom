import { test } from 'node:test';
import assert from 'node:assert/strict';
import { EventTarget, Event, isEventTarget, isWindowEventTarget } from '../src/runtime/events.mjs';
import { AbortController, AbortSignal } from '../src/runtime/abort.mjs';
import { signalAborted, signalSubscription } from '../src/runtime/abort-signal-state.mjs';

test('signal abort algorithms run before events, even when events stop', () => {
  const controller = new AbortController(), target = new EventTarget();
  let calls = 0;
  controller.signal.addEventListener('abort', event => {
    target.dispatchEvent(new Event('x'));
    event.stopImmediatePropagation();
  });
  target.addEventListener('x', () => calls++, { signal: controller.signal });
  target.dispatchEvent(new Event('x'));
  controller.abort();
  assert.equal(calls, 1);
});
test('listener cleanup cannot remove a new registration', () => {
  const first = new AbortController(), second = new AbortController(), target = new EventTarget();
  let calls = 0; const callback = () => calls++;
  target.addEventListener('x', callback, { signal: first.signal, once: true });
  target.dispatchEvent(new Event('x'));
  target.addEventListener('x', callback, { signal: second.signal });
  first.abort(); target.dispatchEvent(new Event('x'));
  assert.equal(calls, 2);
  second.abort(); target.dispatchEvent(new Event('x'));
  assert.equal(calls, 2);
});
test('duplicate registration keeps the original signal', () => {
  const first = new AbortController(), second = new AbortController(), target = new EventTarget();
  let calls = 0; const callback = () => calls++;
  target.addEventListener('x', callback, { signal: first.signal });
  target.addEventListener('x', callback, { signal: second.signal });
  second.abort(); target.dispatchEvent(new Event('x'));
  assert.equal(calls, 1);
  first.abort(); target.dispatchEvent(new Event('x'));
  assert.equal(calls, 1);
});
test('native signals work and forged signals fail brand checks', () => {
  const controller = new globalThis.AbortController(), target = new EventTarget();
  let calls = 0;
  target.addEventListener('x', () => calls++, { signal: controller.signal });
  controller.abort(); target.dispatchEvent(new Event('x'));
  assert.equal(calls, 0);
  for (const signal of [null, {}, {aborted:false}, Object.create(AbortSignal.prototype), Object.create(globalThis.AbortSignal.prototype)]) {
    assert.throws(() => target.addEventListener('x', null, { signal }), TypeError);
    assert.throws(() => AbortSignal.any([signal]), TypeError);
  }
  assert.equal(isEventTarget(target), true);
  assert.equal(isWindowEventTarget(target), false);
  assert.equal(isEventTarget(Object.create(EventTarget.prototype)), false);
});
test('dependents flatten and all reasons precede source events', () => {
  const controller = new AbortController(), source = controller.signal;
  const signals = [source, AbortSignal.any([source]), AbortSignal.any([source])];
  signals.push(AbortSignal.any([signals[0]]), AbortSignal.any([signals[1]]));
  let order = '';
  for (const [index, signal] of signals.entries()) signal.addEventListener('abort', () => {
    assert.ok(signals.every(item => item.aborted));
    order += index;
  });
  controller.abort('reason');
  assert.equal(order, '01234');
  assert.ok(signals.every(item => item.reason === 'reason'));
});
test('reentrant sources abort a dependent once with first reason', () => {
  const first = new AbortController(), second = new AbortController();
  const signal = AbortSignal.any([first.signal, second.signal]);
  let calls = 0;
  first.signal.onabort = () => second.abort('second');
  signal.onabort = () => calls++;
  first.abort('first');
  assert.equal(calls, 1); assert.equal(signal.reason, 'first');
});
test('trusted abort events lose trust on author redispatch', () => {
  const controller = new AbortController(); let event;
  controller.signal.onabort = value => { event = value; };
  controller.abort();
  assert.equal(event.isTrusted, true);
  assert.equal(event instanceof Event, true);
  new EventTarget().dispatchEvent(event);
  assert.equal(event.isTrusted, false);
});
test('internal signal subscriptions can detach', () => {
  const controller = new AbortController(); let calls = 0;
  const cleanup = signalSubscription(controller.signal, () => calls++);
  cleanup(); controller.abort();
  assert.equal(calls, 0); assert.equal(signalAborted(controller.signal), true);
});
test('signal static factories validate input and preserve reason identity', async () => {
  assert.throws(() => new AbortSignal(), TypeError);
  for (const value of [undefined, null, {}, 1]) assert.throws(() => AbortSignal.any(value), TypeError);
  const empty = AbortSignal.any([]); assert.equal(empty.aborted, false); empty.throwIfAborted();
  const reason = new Error('reason'), aborted = AbortSignal.abort(reason);
  const result = AbortSignal.any([aborted]);
  assert.equal(result.reason, reason); assert.throws(() => result.throwIfAborted(), error => error === reason);
  assert.equal(AbortSignal.abort().reason.name, 'AbortError');
  const controller = new AbortController(); controller.abort(); const original = controller.signal.reason;
  controller.abort('later'); assert.equal(controller.signal.reason, original);
  for (const delay of [-1, Infinity, NaN, 2 ** 64]) assert.throws(() => AbortSignal.timeout(delay), TypeError);
  const timed = AbortSignal.timeout(1);
  // The timeout is unref'd; keep the test alive while awaiting it.
  const keepAlive = setInterval(() => {}, 1000);
  try {
    await new Promise(resolve => timed.onabort = resolve);
  } finally {
    clearInterval(keepAlive);
  }
  assert.equal(timed.reason.name, 'TimeoutError');
  assert.equal(Object.prototype.toString.call(timed), '[object AbortSignal]');
  assert.equal(Object.prototype.toString.call(controller), '[object AbortController]');
});
test('onabort listener position persists through replacement', () => {
  const controller = new AbortController(); let order = '';
  controller.signal.onabort = () => { order += 'old'; };
  controller.signal.addEventListener('abort', () => { order += 'second'; });
  controller.signal.onabort = () => { order += 'first'; };
  controller.abort(); assert.equal(order, 'firstsecond');
  controller.signal.onabort = null; assert.equal(controller.signal.onabort, null);
  controller.signal.onabort = 1; assert.equal(controller.signal.onabort, null);
  const object = {}; controller.signal.onabort = object; assert.equal(controller.signal.onabort, object);
  controller.signal.dispatchEvent(new Event('abort')); assert.equal(order, 'firstsecondsecond');
});
test('native sources compose with runtime dependents and support cleanup', () => {
  const controller = new globalThis.AbortController();
  const signal = AbortSignal.any([controller.signal]);
  const nested = AbortSignal.any([signal]);
  controller.abort('native'); assert.equal(signal.reason, 'native'); assert.equal(nested.reason, 'native');
  let calls = 0;
  const detach = signalSubscription(new globalThis.AbortController().signal, () => calls++); detach();
  signalSubscription(controller.signal, () => calls++)();
  signalSubscription(AbortSignal.abort(), () => calls++)();
  assert.equal(calls, 0);
});
test('signal methods reject forged receivers', () => {
  for (const name of ['aborted', 'reason', 'onabort']) assert.throws(() => Object.getOwnPropertyDescriptor(AbortSignal.prototype, name).get.call({}), TypeError);
  assert.throws(() => AbortSignal.prototype.throwIfAborted.call({}), TypeError);
  assert.throws(() => Object.getOwnPropertyDescriptor(AbortController.prototype, 'signal').get.call({}), TypeError);
  assert.throws(() => AbortController.prototype.abort.call({}), TypeError);
});
