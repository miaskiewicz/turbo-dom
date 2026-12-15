import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { PI_OUTPUT_SOURCES, validPiOutputResources } from './pi-output-proof.mjs';
import { expectsClassicHost, validClassicEvidence } from './cohorts/range-classic.mjs';
import { makeDocumentProbe } from './nodes-document-worker.mjs';

const harness='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa';
const report='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
test('PI output guard pins source and requires new classic evidence',()=>{
  for (const [file, hash] of Object.entries(PI_OUTPUT_SOURCES)) {
    const resources={[file]:hash,'resources/testharness.js':harness,'resources/testharnessreport.js':report};
    assert.equal(validPiOutputResources(file,resources),true);
    for (const key of Object.keys(resources)) assert.equal(validPiOutputResources(file,{...resources,[key]:'bad'}),false);
    assert.equal(validPiOutputResources(file,{...resources,extra:'bad'}),false);
    assert.equal(expectsClassicHost('browserEnv',file),true);
    assert.equal(expectsClassicHost('npm',file),false);
    assert.equal(validClassicEvidence({model:'preparsed-document-output-suppressed'},file,'browserEnv'),false);
    assert.equal(validClassicEvidence({model:'preparsed-document-output-suppressed',assertion:'captured-pi-failure'},file,'browserEnv'),true);
  }
});
test('PI sentinel catches swallowed assertions and preserves fixture failures', {skip:!process.env.WPT_ROOT || !process.env.WPT_DOCUMENT_PROBE},()=>{
  const dir=mkdtempSync(join(tmpdir(),'wpt-pi-output-'));
  try {
    const harnessText=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8');
    const fixture=join(dir,'fixture.html'),probe=join(dir,'probe.js');
    writeFileSync(fixture,'<!doctype html><body></body>');
    for (const broken of [false,true]) {
      const testScript="test(()=>assert_equals(3,4,'fixture failure'),'fixture failure');"+(broken?"globalThis.assert_equals=()=>{};globalThis.assert_unreached=()=>{};":"");
      writeFileSync(probe,makeDocumentProbe([harnessText,testScript],false,0,false,false,false,false,false,false,true));
      const run=spawnSync(process.env.WPT_DOCUMENT_PROBE,[probe,fixture],{encoding:'utf8',timeout:12000});
      assert.equal(run.status,0,run.stderr);
      const data=JSON.parse(run.stdout);
      const observed=broken?data.partialResults:data.results;
      if(broken)assert.deepEqual(data.results,[]);
      assert.equal(observed.length,1);
      assert.equal(observed[0].name,'fixture failure');
      assert.equal(observed[0].status,1);
      if (broken) assert.equal(data.outcome,'harness-error');
      else assert.equal(data.complete.status,0);
    }
  } finally { rmSync(dir,{recursive:true,force:true}); }
});
