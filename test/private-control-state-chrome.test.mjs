import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { createEnvironment } from '../src/runtime/index.mjs';

const source = readFileSync(new URL('./fixtures/private-control-state-probe.js', import.meta.url), 'utf8');
const expected = JSON.parse(readFileSync(new URL('./fixtures/private-control-state-chrome158.json', import.meta.url), 'utf8'));
test('checked and selected state ignore page expandos like Chrome', () => {
  assert.equal(createHash('sha256').update(source).digest('hex'), expected.probeSha256);
  const env = createEnvironment('<!doctype html><body></body>');
  try { assert.deepEqual(new Function(`return (${source})`)()(env.window.document), expected.result); }
  finally { env.reset(); }
});
test('control state uses captured WeakMap methods', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  try {
    const input=env.window.document.createElement('input'), option=env.window.document.createElement('option');
    const get=WeakMap.prototype.get, set=WeakMap.prototype.set;
    try {
      WeakMap.prototype.get=WeakMap.prototype.set=()=>{throw new Error('page WeakMap')};
      input.checked=true; option.selected=true;
      assert.equal(input.checked,true); assert.equal(option.selected,true);
    } finally { WeakMap.prototype.get=get; WeakMap.prototype.set=set; }
  } finally { env.reset(); }
});
