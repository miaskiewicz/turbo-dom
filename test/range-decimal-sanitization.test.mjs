import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {sanitizeControlValue} from '../src/runtime/form-control-value.mjs';

const oracle=JSON.parse(readFileSync(new URL('./fixtures/range-decimal/chrome158.json',import.meta.url)));
assert.match(oracle.version,/^158\./);
assert.equal(createHash('sha256').update(readFileSync(new URL('./fixtures/range-decimal/capture.cjs',import.meta.url))).digest('hex'),oracle.probeSha256);
for(const row of oracle.rows) {
  const shown=row.value.length>80?row.value.slice(0,64)+`… (${row.value.length} chars)`:row.value;
  test(`Chrome range ${JSON.stringify(row.attrs)} value=${JSON.stringify(shown)}`,()=>{
    assert.equal(sanitizeControlValue(row.attrs,row.value,(attrs,key)=>attrs[key]??null),row.expected);
  });
}

test('range public value setters use the exact decimal grid',async()=>{
  const {createEnvironment}=await import('../src/runtime/index.mjs');
  const env=createEnvironment('<!doctype html><body>');
  try {
    for(const row of oracle.rows) {
      const input=env.document.createElement('input');
      for(const [name,value] of Object.entries(row.attrs)) input.setAttribute(name,value);
      input.value=row.value;
      assert.equal(input.value,row.expected,JSON.stringify(row));
      assert.equal(input.valueAsNumber,Number(row.expected));
      assert.equal(input.validity.stepMismatch,row.mismatch);
    }
  } finally {env.reset();}
});
