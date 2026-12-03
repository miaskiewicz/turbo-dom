import test from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';
import {installGlobals} from '../src/environment/install.mjs';

// Issue #596: DataTransfer normalizes the format per the WHATWG HTML spec —
// lowercase, then "text" -> "text/plain" and "url" -> "text/uri-list".
test('DataTransfer.getData reads back under the normalized format (#596)', () => {
  const {window} = createEnvironment('<!doctype html><body></body>');
  for (const [set, get] of [
    ['text', 'text/plain'],
    ['text/plain', 'text'],
    ['url', 'text/uri-list'],
    ['Text/Plain', 'text/plain'],
    ['URL', 'url'],
  ]) {
    const dt = new window.DataTransfer();
    dt.setData(set, 'hello');
    assert.equal(dt.getData(get), 'hello', `setData(${set}) -> getData(${get})`);
  }
});

test('DataTransfer stores normalized format in types and clears by normalized key (#596)', () => {
  const {window} = createEnvironment('<!doctype html><body></body>');
  const dt = new window.DataTransfer();
  dt.setData('Text', 'a');
  assert.deepEqual(dt.types, ['text/plain']);
  dt.setData('text/plain', 'b'); // same normalized slot, no duplicate type
  assert.deepEqual(dt.types, ['text/plain']);
  assert.equal(dt.getData('text'), 'b');
  dt.clearData('TEXT');
  assert.equal(dt.getData('text/plain'), '');
});

// Issue #595: after installGlobals, the global btoa/atob/fetch wrappers must not
// recurse into themselves (they used to re-read globalThis at call time).
test('global btoa/atob/fetch work after installGlobals (#595)', async () => {
  const {teardown} = installGlobals(globalThis, {url: 'http://localhost/'});
  try {
    assert.equal(globalThis.btoa('hi'), 'aGk=');
    assert.equal(globalThis.atob('aGk='), 'hi');
    const res = await globalThis.fetch('data:,x');
    assert.equal(typeof res, 'object');
    assert.equal(await res.text(), 'x');
  } finally {
    teardown();
  }
});
