import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { opaqueInputType, opaqueInputTypeSupported } from '../src/runtime/opaque-range.mjs';

test('opaque input type normalization and eligibility match Chrome', () => {
  const source = readFileSync(new URL('./fixtures/opaque-input-type-probe.js', import.meta.url));
  const control = JSON.parse(readFileSync(new URL('./fixtures/opaque-input-type-chrome158.json', import.meta.url)));
  assert.equal(control.chromeSha256, '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
  assert.equal(createHash('sha256').update(source).digest('hex'), control.probeSha256);
  for (const [raw, type, eligibility] of control.result) {
    assert.equal(opaqueInputType(raw), type);
    assert.equal(opaqueInputTypeSupported(type), eligibility === 'ok');
  }
  assert.equal(opaqueInputType('X'.repeat(100)), 'text');
  assert.throws(() => opaqueInputType({}), TypeError);
  const original = [String.prototype.charCodeAt, String.prototype.slice, String.fromCharCode, Reflect.apply];
  let value;
  try {
    const poison = () => { throw new Error('guest intrinsic'); };
    String.prototype.charCodeAt = String.prototype.slice = String.fromCharCode = Reflect.apply = poison;
    value = opaqueInputType('SeArCh');
  } finally { [String.prototype.charCodeAt, String.prototype.slice, String.fromCharCode, Reflect.apply] = original; }
  assert.equal(value, 'search');
});
