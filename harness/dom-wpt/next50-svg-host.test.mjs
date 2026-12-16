import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {SVG_XML_ASSERTION_SOURCES} from './npm-xml-assertion-guard.mjs';
import {executeXml} from './npm-xml-worker.mjs';
const proof=JSON.parse(readFileSync(new URL('./fixtures/next50-svg-host.json',import.meta.url)));
test('real SVG controls retain exact parser, assertion and split-Window evidence',()=>{
  assert.equal(proof.reports.length,6);
  for(const [file,hash]of Object.entries(proof.sourceHashes))assert.equal(createHash('sha256').update(readFileSync(new URL(file,import.meta.url))).digest('hex'),hash,file);
  for(const {mode,report}of proof.reports){
    assert.ok(['chrome-158','spec'].includes(mode));
    assert.equal(report.windowHost.model,'split-vm-global-real-window');
    assert.equal(report.windowHost.mime,'image/svg+xml');
    assert.equal(report.resources[report.file],SVG_XML_ASSERTION_SOURCES[report.file]);
    assert.equal(validWindowHost('npm',report),true);
    for(const mutate of [
      row=>{row.resources[row.file]='0'.repeat(64);},
      row=>{row.windowHost.model='npm-xml-node-main-realm-v1';},
      row=>{row.windowHost.mime='application/xhtml+xml';},
      row=>{row.windowHost.parserSha256='0'.repeat(64);},
      row=>{row.windowHost.parserDependencies.ed5='0'.repeat(64);},
      row=>{delete row.assertionHost;},
      row=>{row.assertionHost.engineRoots=false;},
    ]){const changed=structuredClone(report);mutate(changed);assert.equal(validWindowHost('npm',changed),false);}
  }
});
test('a different SVG source is not an executable XML route',async()=>{
  const report=await executeXml({root:'/unused',file:'dom/nodes/unknown.svg',variant:'/dom/nodes/unknown.svg',expected:{}});
  assert.equal(report.outcome,'unsupported');assert.deepEqual(report.results,[]);
});
