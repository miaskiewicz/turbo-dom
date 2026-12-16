import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';

test('HTMLDocument identity matches pinned Chrome across document factories',()=>{
  const source=readFileSync(new URL('./fixtures/html-document-shape-probe.js',import.meta.url),'utf8');
  const control=JSON.parse(readFileSync(new URL('./fixtures/html-document-shape-chrome158.json',import.meta.url)));
  assert.equal(control.executableSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
  assert.equal(createHash('sha256').update(source).digest('hex'),control.probeSha256);
  const probe=new Function('return '+source)();
  for(const observable of [false,true]){
    const env=createEnvironment(undefined,{observable});
    try{
      assert.deepEqual(probe(env.window),control.result);
      env.reset('<!doctype html><body>fresh');
      assert.deepEqual(probe(env.window),control.result);
    }finally{env.reset();}
  }
});
