import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { validateCodeMarkers, validateDeviations } from '../harness/dom-wpt/deviations.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');

test('documented DOM standard deviations have exact Chrome evidence', () => {
  const registry = JSON.parse(readFileSync(resolve(root, 'harness/dom-wpt/deviations.json'), 'utf8'));
  validateDeviations(root, registry);
  validateCodeMarkers(root, registry);
});

import assert from 'node:assert/strict';
import {refreshMarkerLines} from '../scripts/refresh-dom-deviation-markers.mjs';

test('marker refresh updates existing exact references without changing evidence',()=>{
  const registry={schema:1,records:[{id:'sample',code:{path:'one.js',line:9},additionalCode:[{path:'two.js',line:8}],oracle:{sha256:'keep'}}]};
  const updated=refreshMarkerLines(registry,path=>path==='one.js'?'// DOM-DEVIATION:sample-extra: ignored\n// DOM-DEVIATION:sample: proof':'\n\n// DOM-DEVIATION:sample: proof');
  assert.deepEqual(updated,{schema:1,records:[{id:'sample',code:{path:'one.js',line:2},additionalCode:[{path:'two.js',line:3}],oracle:{sha256:'keep'}}]});
  assert.equal(registry.records[0].code.line,9);
});
test('marker refresh rejects missing and ambiguous markers',()=>{
  const registry={records:[{id:'sample',code:{path:'one.js',line:1}}]};
  assert.throws(()=>refreshMarkerLines(registry,()=>''),/found 0/);
  assert.throws(()=>refreshMarkerLines(registry,()=>Array(2).fill('// DOM-DEVIATION:sample: proof').join('\n')),/found 2/);
});
