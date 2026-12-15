import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';

// Chrome 158.0.8127.88, executable SHA-256 61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97.
const bytes=readFileSync(new URL('./fixtures/css-shorthand-coverage-chrome158.json',import.meta.url));
const source=readFileSync(new URL('./fixtures/css-shorthand-coverage-chrome158.cjs',import.meta.url));
const hash=value=>createHash('sha256').update(value).digest('hex');
const control=JSON.parse(bytes);
test('CSS shorthand set and get matches pinned Chrome',()=>{
  assert.equal(hash(source),'693607dd3c5ec5b9cd2ed323fd5303f1633863b2de45a13fc434fd7e3f8a86a9');
  assert.equal(hash(bytes),'8ed243d92d7349001eb0b844388451d520088ef4c23203db3d27477a83c9ab42');
  assert.equal(control.version,'158.0.8127.88');assert.equal(control.rows.length,80);
  const env=createEnvironment('<html><body></body></html>');
  try {const element=env.document.createElement('div');for(const row of control.rows){element.style.cssText='';element.style.setProperty(row.property,row.value);assert.equal(element.style.getPropertyValue(row.property),row.result,`${row.property}: ${row.value}`);}}
  finally {env.reset();}
});
