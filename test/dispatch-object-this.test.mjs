// Bug #12 — an object listener ({ handleEvent }) must run its handleEvent with
// `this` set to the listener OBJECT (WHATWG), not the node. callListener used
// `handler.call(node, event)` for both kinds. Confirmed against Chrome 158
// (158.0.8127.108): this === the listener object.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

test('#12 object listener handleEvent runs with this = the listener object', () => {
  const { document, window } = createEnvironment('<div id=d></div>');
  const d = document.getElementById('d');
  let seenThis = null;
  let seenEvent = null;
  const obj = { handleEvent(ev) { seenThis = this; seenEvent = ev; } };
  d.addEventListener('y', obj);
  const e = new window.Event('y');
  d.dispatchEvent(e);
  assert.equal(seenThis, obj);
  assert.equal(seenEvent, e);
});

test('#12 function listener still runs with this = the node', () => {
  const { document, window } = createEnvironment('<div id=d></div>');
  const d = document.getElementById('d');
  let seenThis = null;
  d.addEventListener('y', function () { seenThis = this; });
  d.dispatchEvent(new window.Event('y'));
  assert.equal(seenThis, d);
});

test('#12 object listener can read its own state through this', () => {
  const { document, window } = createEnvironment('<div id=d></div>');
  const d = document.getElementById('d');
  const obj = { count: 0, handleEvent() { this.count++; } };
  d.addEventListener('y', obj);
  d.dispatchEvent(new window.Event('y'));
  d.dispatchEvent(new window.Event('y'));
  assert.equal(obj.count, 2);
});
