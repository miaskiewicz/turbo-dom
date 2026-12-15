import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {longhandValue} from '../src/runtime/css-shorthand.mjs';

// Chrome 158.0.8127.88, executable SHA-256 61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97.
// Local collector SHA-256 49288ec7e422a7251fef36e92546dfecc34c19889f741ce5e1e27b6324e3e60f.
const bytes=readFileSync(new URL('./fixtures/css-shape-coverage-chrome158.json',import.meta.url));
const source=readFileSync(new URL('./fixtures/css-shape-coverage-chrome158.cjs',import.meta.url));
const hash=value=>createHash('sha256').update(value).digest('hex');
const control=JSON.parse(bytes);
test('CSS shape commands serialize as in pinned Chrome',()=>{
  assert.equal(hash(source),'49288ec7e422a7251fef36e92546dfecc34c19889f741ce5e1e27b6324e3e60f');
  assert.equal(hash(bytes),'7e1f0dc702f0c626bfb93be77eb611c44464562874c650d201736c4fddd9c006');
  assert.equal(control.version,'158.0.8127.88');
  assert.equal(control.rows.length,49);
  for(const [input,text] of control.rows)assert.deepEqual(longhandValue('clip-path',input),text ? {valid:true,text} : {valid:false},input);
});
