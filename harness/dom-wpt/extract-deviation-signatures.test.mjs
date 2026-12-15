import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { extractSignatures } from './extract-deviation-signatures.mjs';

test('extracts exact complete WPT failures and rejects drift', () => {
  const registry=JSON.parse(readFileSync('harness/dom-wpt/deviations.json','utf8'));
  registry.records=registry.records.filter(row=>row.id==='pi-replacement-character');
  const entry=registry.records[0], signatures=JSON.parse(readFileSync(entry.candidateProbe.wptEvidence,'utf8'));
  const control=signatures.controls.find(row=>row.id===entry.id);
  const row={file:entry.test.source,variant:entry.test.variant,outcome:'complete',complete:{status:0},resources:control.resources,
    results:[{name:entry.test.subtest,status:1,message:control.candidateMessage}]};
  const other=structuredClone(row);other.browserVersion='158.0.8127.88';other.results[0].message=control.chromeMessage;
  const candidate={engine:'browserEnv',scope:'dom',revision:entry.test.revision,implementation:'1'.repeat(40),binaryHashes:{documentProbe:'2'.repeat(64)},reports:[row]};
  const empty='e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855';
  candidate.sourceState={dirty:false,trackedDiffSha256:empty};candidate.buildClaim={sourceCommit:candidate.implementation,trackedDiffSha256:empty};
  const chrome={engine:'chrome',scope:'dom',revision:entry.test.revision,binaryHashes:{chrome:signatures.chromeExecutableSha256},reports:[other]};
  const bytes=value=>Buffer.from(JSON.stringify(value));
  const extract=()=>extractSignatures(bytes(candidate),bytes(chrome),registry,'3'.repeat(64));
  assert.deepEqual(extract().controls[0],control);
  other.resources['dom/nodes/Document-createProcessingInstruction.js']='0'.repeat(64);
  assert.throws(extract,/resource or host mismatch/);
  other.resources=structuredClone(control.resources);
  other.results[0].status=0;
  assert.throws(extract,/ambiguous failure/);
});
