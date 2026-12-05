// turbo-dom#611: WHATWG selectedness setting algorithm — a single <select> with no
// explicitly-selected option auto-selects its first non-disabled option, and that must
// be observable on the option itself (.selected / selectedOptions / :checked), not only
// on select.value / select.selectedIndex.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

function envWith(body) {
  return createEnvironment(`<!doctype html><body>${body}</body>`);
}

test('#611 repro: first option is selected when none marked', () => {
  const { document } = envWith('<select><option value="1">a</option><option value="2">b</option></select>');
  const select = document.querySelector('select');
  assert.equal(select.options[0].selected, true);
  assert.equal(select.options[1].selected, false);
  assert.equal(select.selectedOptions.length, 1);
  assert.equal(select.selectedOptions[0], select.options[0]);
  assert.equal(select.selectedIndex, 0);
  assert.equal(select.value, '1');
  assert.equal(select.options[0].matches(':checked'), true);
  assert.equal(select.options[1].matches(':checked'), false);
  assert.equal(document.querySelectorAll('option:checked').length, 1);
});

test('#611 defaultSelected stays the attribute value only (not the auto-default)', () => {
  const { document } = envWith('<select><option>a</option><option>b</option></select>');
  const select = document.querySelector('select');
  assert.equal(select.options[0].selected, true); // auto-default
  assert.equal(select.options[0].defaultSelected, false); // but NOT defaultSelected
  assert.equal(select.options[1].defaultSelected, false);
});

test('#611 multiple select does NOT auto-select', () => {
  const { document } = envWith('<select multiple><option>a</option><option>b</option></select>');
  const select = document.querySelector('select');
  assert.equal(select.options[0].selected, false);
  assert.equal(select.options[1].selected, false);
  assert.equal(select.selectedOptions.length, 0);
  assert.equal(select.selectedIndex, -1);
  assert.equal(select.options[0].matches(':checked'), false);
});

test('#611 first option disabled: auto-selects the next enabled option', () => {
  const { document } = envWith('<select><option disabled>a</option><option>b</option><option>c</option></select>');
  const select = document.querySelector('select');
  assert.equal(select.options[0].selected, false);
  assert.equal(select.options[1].selected, true);
  assert.equal(select.selectedIndex, 1);
  assert.equal(select.selectedOptions[0], select.options[1]);
  assert.equal(select.options[1].matches(':checked'), true);
});

test('#611 all options disabled: nothing is selected', () => {
  const { document } = envWith('<select><option disabled>a</option><option disabled>b</option></select>');
  const select = document.querySelector('select');
  assert.equal(select.options[0].selected, false);
  assert.equal(select.options[1].selected, false);
  assert.equal(select.selectedOptions.length, 0);
  assert.equal(select.selectedIndex, -1);
  assert.equal(document.querySelectorAll('option:checked').length, 0);
});

test('#611 option disabled by its optgroup is skipped', () => {
  const { document } = envWith('<select><optgroup disabled><option>a</option></optgroup><option>b</option></select>');
  const select = document.querySelector('select');
  const options = select.getElementsByTagName('option');
  assert.equal(options[0].selected, false);
  assert.equal(options[1].selected, true);
});

test('#611 explicit selected attribute wins and suppresses the auto-default', () => {
  const { document } = envWith('<select><option>a</option><option selected>b</option><option>c</option></select>');
  const select = document.querySelector('select');
  assert.equal(select.options[0].selected, false);
  assert.equal(select.options[1].selected, true);
  assert.equal(select.selectedIndex, 1);
  assert.equal(select.value, select.options[1].value);
  assert.equal(select.options[0].matches(':checked'), false);
  assert.equal(select.options[1].matches(':checked'), true);
});

test('#611 script option.selected=true wins and suppresses the auto-default', () => {
  const { document } = envWith('<select><option>a</option><option>b</option><option>c</option></select>');
  const select = document.querySelector('select');
  assert.equal(select.options[0].selected, true); // default before any script set
  select.options[2].selected = true;
  assert.equal(select.options[0].selected, false); // auto-default suppressed
  assert.equal(select.options[1].selected, false);
  assert.equal(select.options[2].selected, true);
  assert.equal(select.selectedIndex, 2);
  assert.equal(select.options[0].matches(':checked'), false);
  assert.equal(select.options[2].matches(':checked'), true);
});

test('#611 script deselect restores the auto-default', () => {
  const { document } = envWith('<select><option>a</option><option>b</option></select>');
  const select = document.querySelector('select');
  select.options[1].selected = true;
  assert.equal(select.options[0].selected, false);
  // deselecting the only explicit selection re-exposes the first-enabled auto-default
  select.options[1].selected = false;
  assert.equal(select.options[0].selected, true);
  assert.equal(select.selectedIndex, 0);
});

test('#611 dynamic add re-resolves the default (live)', () => {
  const { document } = envWith('<select></select>');
  const select = document.querySelector('select');
  assert.equal(select.selectedIndex, -1);
  assert.equal(select.selectedOptions.length, 0);
  const a = document.createElement('option');
  a.textContent = 'a';
  select.appendChild(a);
  assert.equal(a.selected, true);
  assert.equal(select.selectedIndex, 0);
  const b = document.createElement('option');
  b.textContent = 'b';
  select.appendChild(b);
  assert.equal(a.selected, true); // first still the default
  assert.equal(b.selected, false);
});

test('#611 dynamic remove re-resolves the default (live)', () => {
  const { document } = envWith('<select><option>a</option><option>b</option></select>');
  const select = document.querySelector('select');
  assert.equal(select.options[0].selected, true);
  const first = select.options[0];
  select.removeChild(first);
  assert.equal(select.options[0].textContent, 'b');
  assert.equal(select.options[0].selected, true); // new first becomes the default
  assert.equal(select.selectedIndex, 0);
});

test('#611 toggling the multiple attribute re-resolves the default (live)', () => {
  const { document } = envWith('<select><option>a</option><option>b</option></select>');
  const select = document.querySelector('select');
  assert.equal(select.options[0].selected, true);
  select.setAttribute('multiple', '');
  assert.equal(select.options[0].selected, false); // multiple => no auto-default
  select.removeAttribute('multiple');
  assert.equal(select.options[0].selected, true);
});

test('#611 removing the selected attribute re-exposes the auto-default (live)', () => {
  const { document } = envWith('<select><option>a</option><option selected>b</option></select>');
  const select = document.querySelector('select');
  assert.equal(select.options[0].selected, false);
  assert.equal(select.options[1].selected, true);
  select.options[1].removeAttribute('selected');
  assert.equal(select.options[0].selected, true); // first becomes the default again
  assert.equal(select.options[1].selected, false);
});

test('#611 toHaveValue shape: select value reads from the (auto-)selected option', () => {
  const { document } = envWith('<select><option value="x">a</option><option value="y">b</option></select>');
  const select = document.querySelector('select');
  // @testing-library/jest-dom toHaveValue reads selectedOptions values for a select
  const selectedValues = Array.from(select.selectedOptions).map((o) => o.value);
  assert.deepEqual(selectedValues, ['x']);
  assert.equal(select.value, 'x');
});
