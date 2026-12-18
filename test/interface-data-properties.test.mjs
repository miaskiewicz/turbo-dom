import test from 'node:test';
import assert from 'node:assert/strict';
import { Event } from '../src/runtime/index.mjs';
import { AbortController, AbortSignal } from '../src/runtime/abort.mjs';

test('standalone Event phase constants are readonly interface data properties', () => {
  const event = new Event('example');
  for (const [name, value] of [['NONE', 0], ['CAPTURING_PHASE', 1], ['AT_TARGET', 2], ['BUBBLING_PHASE', 3]]) {
    assert.equal(event[name], value);
    for (const object of [Event, Event.prototype]) {
      assert.deepEqual(Object.getOwnPropertyDescriptor(object, name), {
        value, writable: false, enumerable: true, configurable: false,
      });
      assert.throws(() => { object[name] = 99; }, TypeError);
    }
  }
  assert.equal(event.eventPhase, event.NONE);
});

test('standalone abort interfaces expose Web IDL string tags as data', () => {
  const controller = new AbortController();
  for (const [Type, instance] of [[AbortController, controller], [AbortSignal, controller.signal]]) {
    assert.deepEqual(Object.getOwnPropertyDescriptor(Type.prototype, Symbol.toStringTag), {
      value: Type.name, writable: false, enumerable: false, configurable: true,
    });
    assert.equal(Object.prototype.toString.call(instance), `[object ${Type.name}]`);
    assert.equal(Object.getOwnPropertyDescriptor(instance, Symbol.toStringTag), undefined);
  }
});
