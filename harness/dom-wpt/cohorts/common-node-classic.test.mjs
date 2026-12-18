import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { plan, readCohorts } from '../battery-plan.mjs';
import { CLASSIC_NPM_BLOBS, expectsClassicHost } from './range-classic.mjs';
import { NATIVE_CLASSIC_BLOBS } from '../native-classic-pins.mjs';

test('common node fixtures are exact and provisional on both local hosts', async () => {
  const paths=['dom/nodes/Node-contains.html','dom/nodes/Node-properties.html'];
  const files=paths.map(path=>({path,type:'testharness',variants:[{url:`/${path}`,metadata:[]}]}));
  const rows=plan(files,await readCohorts(fileURLToPath(new URL('.',import.meta.url))));
  for(const row of rows) {
    assert.deepEqual(row.support,{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'});
    assert.equal(CLASSIC_NPM_BLOBS[row.source],NATIVE_CLASSIC_BLOBS[row.source]);
    assert.match(CLASSIC_NPM_BLOBS[row.source],/^[a-f0-9]{40}$/);
    assert.equal(expectsClassicHost('npm',row.source),true);
    assert.equal(expectsClassicHost('browserEnv',row.source),true);
  }
});
