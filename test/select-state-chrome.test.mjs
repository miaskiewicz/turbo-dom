import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment, Node} from '../src/runtime/index.mjs';
const source=readFileSync(new URL('./fixtures/select-state-probe.js',import.meta.url),'utf8');
const oracle=JSON.parse(readFileSync(new URL('../harness/dom-wpt/oracles/select-state-chrome158.json',import.meta.url)));
const probe=(0,eval)(source);
test('select controls retain exact independent Chrome source',()=>{
 assert.equal(createHash('sha256').update(source).digest('hex'),oracle.probeSha256);
 assert.equal(oracle.chromeVersion,'158.0.8127.88');
 const pin=JSON.parse(readFileSync(new URL('../scripts/agent/chrome-oracle-pin.json',import.meta.url)));
 assert.equal(oracle.chromeExecutableSha256,pin.executable_sha256);
 assert.equal(createHash('sha256').update(readFileSync(new URL('../scripts/select-state-chrome-control.mjs',import.meta.url))).digest('hex'),oracle.collectorSha256);
});
for(const mode of ['chrome-158','spec']) test('select selectedness/value/index/validity match Chrome in '+mode,()=>{
 const env=createEnvironment('<!doctype html><body>',{domConformance:mode});
 const actual=probe(env.document);
 const expected = {...oracle.surface};
 if (mode === 'spec') { expected.emptyThenOption = [0,'a',1,false,1]; expected.dirtyDefault = [0,'a',1,false,1]; }
 for(const name of Object.keys(expected)) assert.deepEqual(actual[name],expected[name],name);
});

test('bare runtime node mutation bookkeeping accepts an empty change',()=>{
 const node=new Node();assert.doesNotThrow(()=>node.__touch());
});

test('required select can stay empty after value/index setters',()=>{
 for(const mode of ['chrome-158','spec']) for(const clear of [s=>{s.selectedIndex=-1},s=>{s.selectedIndex=99},s=>{s.value='missing'}]) {
  const env=createEnvironment('<body><select required><option value="a">A</option><option value="b">B</option></select>',{domConformance:mode});
  const select=env.document.querySelector('select');clear(select);
  assert.equal(select.selectedIndex,-1);assert.equal(select.value,'');assert.equal(select.validity.valueMissing,true);
 }
});
