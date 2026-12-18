import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { opaqueValueOffsets } from '../src/runtime/opaque-range.mjs';

test('opaque offset conversion matches pinned Chrome', () => {
  const source = readFileSync(new URL('./fixtures/opaque-offset-probe.js', import.meta.url));
  const control = JSON.parse(readFileSync(new URL('./fixtures/opaque-offset-chrome158.json', import.meta.url)));
  assert.equal(control.chromeSha256, '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
  assert.equal(createHash('sha256').update(source).digest('hex'), control.probeSha256);
  const cases = [[0,2],[4,2],[0,5],[-1,1],[NaN,Infinity],[1.9,3.8],[4294967296,4294967297],[null,undefined],[Symbol(),1]];
  const actual = cases.map(([start,end]) => { try { const r = opaqueValueOffsets(start,end,()=>4); return r ? ['ok',r.start,r.end] : ['IndexSizeError']; } catch (e) { return [e.name]; } });
  assert.deepEqual(actual, control.result[0]);
  const calls = [];
  assert.throws(() => opaqueValueOffsets({valueOf() { calls.push('start'); return 10; }}, {valueOf() { calls.push('end'); throw new Error('marker'); }}, () => { calls.push('read'); return 4; }), /marker/);
  calls.push('marker');
  assert.deepEqual(calls, control.result[1]);
  let length = 2;
  const offsets = opaqueValueOffsets({valueOf() { length = 4; return 3; }}, 4, () => length);
  assert.deepEqual([offsets.start, offsets.end], control.result[2]);
});
