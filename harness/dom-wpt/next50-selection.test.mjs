import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {parseOfficialManifest,WPT_REVISION} from './official-manifest.mjs';
import {validateFrozenSelection} from './common-selection.mjs';
const read=name=>JSON.parse(readFileSync(new URL(name,import.meta.url)));
test('next50 is distinct official DOM cases and exact union with release401',()=>{
 const old=read('./suites/dom-401/selection.json');
 const extra=read('./suites/dom-next50/selection.json');
 const union=read('./suites/dom-next50/combined-selection.json');
 const manifest=parseOfficialManifest(read('./official-dom-manifest.json'));
 assert.equal(extra.count,50);assert.equal(union.count,451);
 for(const frozen of [extra,union])validateFrozenSelection(frozen,frozen.variants,WPT_REVISION);
 const key=x=>`${x.source}\0${x.url}`;
 const prior=new Set(old.variants.map(key));
 assert.equal(new Set(extra.variants.map(x=>x.source)).size,50);
 for(const row of extra.variants){
  assert.ok(!prior.has(key(row)),`already selected: ${row.source}`);
  assert.ok(!old.variants.some(x=>x.source===row.source));
  const file=manifest.find(x=>x.path===row.source);
  assert.equal(file.type,'testharness');
  assert.ok(file.variants.some(variant=>variant.url===row.url));
 }
 assert.deepEqual(new Set(union.variants.map(key)),new Set([...old.variants,...extra.variants].map(key)));
});
test('next50 has exact capability mapping without coverage percentages',()=>{
 const selected=read('./suites/dom-next50/selection.json');
 const mapping=read('./suites/dom-next50/coverage-map.json');
 const key=x=>`${x.source}\0${x.url}`;
 assert.deepEqual(new Set(mapping.cases.map(key)),new Set(selected.variants.map(key)));
 for(const row of mapping.cases){assert.ok(row.capability);assert.match(row.reference,/^https:\/\/(?:dom\.spec\.whatwg\.org\/#|wicg\.github\.io\/observable\/)/);assert.equal(row.executionEvidence,'External fresh reports; no expected result embedded');assert.equal(row.expectedStatus,undefined);}
});
