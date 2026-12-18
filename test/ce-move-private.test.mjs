import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';
import { queueMovedCustomElement, withReactions } from '../src/runtime/custom-elements.mjs';

test('private move reaction queue matches Chrome and ignores page state', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  const { document, HTMLElement, customElements } = env.window;
  let events = [];
  class X extends HTMLElement {
    connectedCallback() { events[events.length] = 'connected'; }
    disconnectedCallback() { events[events.length] = 'disconnected'; }
    connectedMoveCallback() { events[events.length] = 'moved'; }
  }
  class Y extends HTMLElement {
    connectedCallback() { events[events.length] = 'connected'; }
    disconnectedCallback() { events[events.length] = 'disconnected'; }
  }
  customElements.define('x-move-private', X);
  customElements.define('y-move-private', Y);
  const x = document.createElement('x-move-private'), y = document.createElement('y-move-private');
  document.body.append(x, y); events = [];
  let traps = 0;
  for (const el of [x, y]) for (const name of ['__ce', '__ceDef', '__ceReactions'])
    Object.defineProperty(el, name, { configurable: true, get() { traps++; throw Error('guest state'); } });
  const push = Array.prototype.push, shift = Array.prototype.shift, get = WeakMap.prototype.get;
  try {
    Array.prototype.push = Array.prototype.shift = WeakMap.prototype.get = function () { traps++; throw Error('guest intrinsic'); };
    withReactions(() => { queueMovedCustomElement(x); queueMovedCustomElement(y); }, null, []);
  } finally {
    Array.prototype.push = push; Array.prototype.shift = shift; WeakMap.prototype.get = get;
    for (const el of [x, y]) for (const name of ['__ce', '__ceDef', '__ceReactions']) delete el[name];
    env.reset();
  }
  assert.deepEqual(events, ['moved', 'disconnected', 'connected']);
  assert.equal(traps, 0);
});

test('connectedMoveCallback validation matches Chrome', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  try {
    const { HTMLElement, customElements } = env.window;
    for (const [i, value] of [undefined, null, 0, false, 'x', () => {}].entries()) {
      class Element extends HTMLElement {}
      Element.prototype.connectedMoveCallback = value;
      if (value === undefined || typeof value === 'function') customElements.define(`x-move-value-${i}`, Element);
      else assert.throws(() => customElements.define(`x-move-value-${i}`, Element), TypeError);
    }
  } finally { env.reset(); }
});

test('a throwing move callback and reporter do not stop later reactions', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  const { HTMLElement, customElements, document } = env.window;
  let calls = 0;
  try {
    class Bad extends HTMLElement { connectedMoveCallback() { throw Error('callback'); } }
    class Next extends HTMLElement { connectedMoveCallback() { calls++; } }
    customElements.define('bad-move-private', Bad); customElements.define('next-move-private', Next);
    const bad = document.createElement('bad-move-private'), next = document.createElement('next-move-private');
    document.body.append(bad, next);
    env.window.reportError = () => { throw Error('reporter'); };
    assert.doesNotThrow(() => withReactions(() => { queueMovedCustomElement(bad); queueMovedCustomElement(next); }, null, []));
    assert.equal(calls, 1);
  } finally { env.reset(); }
});

test('nested move reaction drains pending same-element work in Chrome order', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  const { HTMLElement, customElements, document } = env.window;
  let events = [], once = true;
  try {
    class Element extends HTMLElement {
      connectedCallback() { events.push('connected'); }
      disconnectedCallback() {
        events.push('disconnected');
        if (!once) {
          once = true;
          withReactions(() => queueMovedCustomElement(this), null, []);
          events.push('returned');
        }
      }
    }
    customElements.define('nested-move-private', Element);
    const el = document.createElement('nested-move-private'); document.body.append(el);
    events = []; once = false;
    withReactions(() => queueMovedCustomElement(el), null, []);
    assert.deepEqual(events, ['disconnected', 'connected', 'disconnected', 'connected', 'returned']);
  } finally { env.reset(); }
});
