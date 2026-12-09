// Bug #11 — a listener removed earlier in the SAME dispatch must not fire.
// `invoke` iterates a snapshot of the listener list with no per-listener
// "removed" flag, so if listener A removed listener B mid-dispatch, B still
// fired. WHATWG inner-invoke skips a listener whose "removed" is set.
// Confirmed against Chrome 158 (158.0.8127.108): only "A" fires.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

test('#11 listener removed mid-dispatch by an earlier listener does not fire', () => {
  const { document, window } = createEnvironment('<div id=d></div>');
  const d = document.getElementById('d');
  const fired = [];
  const B = () => fired.push('B');
  const A = () => { d.removeEventListener('x', B); fired.push('A'); };
  d.addEventListener('x', A);
  d.addEventListener('x', B);
  d.dispatchEvent(new window.Event('x'));
  assert.deepEqual(fired, ['A']);
});

test('#11 listener re-added mid-dispatch does not fire in the same dispatch', () => {
  const { document, window } = createEnvironment('<div id=d></div>');
  const d = document.getElementById('d');
  const fired = [];
  const C = () => fired.push('C');
  const A = () => {
    d.removeEventListener('x', C);
    d.addEventListener('x', C); // a NEW listener record: must not fire this dispatch
    fired.push('A');
  };
  d.addEventListener('x', A);
  d.addEventListener('x', C);
  d.dispatchEvent(new window.Event('x'));
  assert.deepEqual(fired, ['A']);
});

test('#11 a non-removed later listener still fires', () => {
  const { document, window } = createEnvironment('<div id=d></div>');
  const d = document.getElementById('d');
  const fired = [];
  d.addEventListener('x', () => fired.push('A'));
  d.addEventListener('x', () => fired.push('B'));
  d.dispatchEvent(new window.Event('x'));
  assert.deepEqual(fired, ['A', 'B']);
});

test('#11 removing an already-fired earlier listener does not break the loop', () => {
  const { document, window } = createEnvironment('<div id=d></div>');
  const d = document.getElementById('d');
  const fired = [];
  const A = () => fired.push('A');
  const B = () => { d.removeEventListener('x', A); fired.push('B'); };
  d.addEventListener('x', A); // already ran before B removes it
  d.addEventListener('x', B);
  d.dispatchEvent(new window.Event('x'));
  assert.deepEqual(fired, ['A', 'B']);
});
