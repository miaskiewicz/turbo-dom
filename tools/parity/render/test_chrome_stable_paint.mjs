import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { inputs, decodePng } from './chrome-stable-paint.mjs';

test('capture selects all five required corpus cases and rejects ambiguity', () => {
  const ids = ['caption-top', 'clip-partial', 'clip-descendants', 'icb-fixed-bottom-right', 'paint-round-border'];
  const cases = ids.map(id => ({ id, assets: [], probes: [{ x: 0, y: 0 }] }));
  assert.deepEqual(inputs({ cases }).map(row => row.id), ids);
  assert.throws(() => inputs({ cases: cases.slice(1) }));
  assert.throws(() => inputs({ cases: [...cases, cases[0]] }));
  assert.throws(() => inputs({ cases: cases.map((row, i) => i ? row : { ...row, assets: ['https://not-allowed'] }) }));
  assert.throws(() => inputs({ cases: cases.map((row, i) => i ? row : { ...row, probes: [] }) }));
});

test('malformed or truncated PNG is rejected', () => {
  assert.throws(() => decodePng(Buffer.from('not png')));
  assert.throws(() => decodePng(Buffer.from('89504e470d0a1a0a0000000d49484452', 'hex')));
});
