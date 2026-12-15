// Bug #3 — stale query cache. cachedQSA/cachedQS keyed their per-node result
// cache ONLY on Document.__version. The `checked`/`selected` setters and
// .click() change live CSS state via touchCssState WITHOUT bumping __version,
// so a cached `input:checked` query returned a STALE list after a click.
// Fix: fold the CSS-state checkpoint into the cache key for state-dependent
// selectors (mirrors getComputedStyle, which already folds the checkpoint into
// its memo key). Confirmed against Chrome 158 (158.0.8127.108) via CDP:
// before a click `input:checked` has length 0, after it length 1.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

test('#3 querySelectorAll reflects :checked live after click()', () => {
  const { document } = createEnvironment('<input type=checkbox id=c>');
  const c = document.getElementById('c');
  assert.equal(document.querySelectorAll('input:checked').length, 0); // prime cache
  c.click();
  assert.equal(document.querySelectorAll('input:checked').length, 1);
  assert.equal(document.querySelector('input:checked'), c);
});

test('#3 querySelectorAll reflects :checked live after checked= setter', () => {
  const { document } = createEnvironment('<input type=checkbox id=c>');
  const c = document.getElementById('c');
  assert.equal(document.querySelectorAll('input:checked').length, 0);
  c.checked = true;
  assert.equal(document.querySelectorAll('input:checked').length, 1);
  c.checked = false;
  assert.equal(document.querySelectorAll('input:checked').length, 0);
});

test('#3 querySelector reflects :checked live after checked= setter', () => {
  const { document } = createEnvironment('<input type=checkbox id=c>');
  const c = document.getElementById('c');
  assert.equal(document.querySelector('input:checked'), null); // prime cache
  c.checked = true;
  assert.equal(document.querySelector('input:checked'), c);
});

test('#3 option:checked reflects live selected= setter', () => {
  const { document } = createEnvironment(
    '<select><option id=o1>a</option><option id=o2>b</option></select>');
  const o2 = document.getElementById('o2');
  assert.equal(document.querySelectorAll('option:checked').length, 1); // o1 default
  o2.selected = true;
  const checked = document.querySelectorAll('option:checked');
  assert.equal(checked.length, 1);
  assert.equal(checked[0], o2);
});

test('#3 non-state selector queries return fresh static lists', () => {
  const { document } = createEnvironment('<div class=x></div><div class=x></div>');
  const a = document.querySelectorAll('.x');
  const b = document.querySelectorAll('.x');
  assert.notEqual(a, b);
  assert.deepEqual([...a], [...b]); // Cached contents, fresh platform lists.
});
