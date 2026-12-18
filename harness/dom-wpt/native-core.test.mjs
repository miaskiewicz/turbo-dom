import { test } from 'node:test';
import assert from 'node:assert/strict';
import { compare } from './native-core.mjs';

test('native and Chrome cases compare by name', () => {
  const native = [{ name: 'one', status: 'pass' }, { name: 'two', status: 'fail' }];
  const chrome = [{ name: 'two', status: 'pass' }, { name: 'one', status: 'pass' }];
  assert.deepEqual(compare(native, chrome).map(x => x.matches), [true, false]);
  assert.throws(() => compare(native, [chrome[0], chrome[0]]));
  assert.throws(() => compare(native, [{ name: 'other', status: 'pass' }, chrome[0]]));
});
