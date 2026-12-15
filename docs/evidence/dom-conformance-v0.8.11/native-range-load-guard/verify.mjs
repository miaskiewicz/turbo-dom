import {readFileSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {resolve} from 'node:path';
import assert from 'node:assert/strict';
const base=new URL('./',import.meta.url),read=name=>readFileSync(new URL(name,base));
const hash=b=>createHash('sha256').update(b).digest('hex'),manifest=JSON.parse(read('manifest.json'));
for(const [name,entry] of Object.entries(manifest.files)){
 const bytes=read(name);assert.equal(hash(bytes),entry.sha256,name);assert.equal(bytes.length,entry.bytes,name);
 if(entry.unpackedSha256){const raw=gunzipSync(bytes);assert.equal(hash(raw),entry.unpackedSha256,name);assert.equal(raw.length,entry.unpackedBytes,name);}
}
const archive=read(manifest.baselineArchive);assert.equal(hash(archive),manifest.baselineArchiveSha256);
const baseline=JSON.parse(gunzipSync(archive)),saved=JSON.parse(gunzipSync(read('native-records.json.gz'))),capture=JSON.parse(saved['manifest.json']);
assert.equal(capture.source,manifest.sourceCommit);assert.equal(capture.sourceTree,manifest.sourceTree);assert.equal(capture.records.length,24);
const unique=new Set();let originalRows=0,hostRows=0;
for(const item of capture.records){
 const row=JSON.parse(saved[item.name]),expected=JSON.parse(baseline[`browserEnv-${row.mode}-report.json`]).reports.find(test=>test.file===row.file&&test.variant===row.variant);
 assert.ok(expected);assert.equal(row.source,manifest.sourceCommit);assert.equal(row.probeSha256,manifest.probeSha256);assert.equal(row.status,0);
 const key=row.mode+'\0'+row.variant;assert.ok(!unique.has(key));unique.add(key);
 assert.deepEqual(row.result.resources,expected.resources);assert.deepEqual(row.result.results,expected.results);assert.equal(row.result.complete.status,0);
 const host=row.result.loadHost??row.result.queryHost,proof=host.nativeLoadProof;
 assert.equal(proof.model,'captured-native-load-event-v1');assert.equal(proof.sourceSha256,manifest.loadSourceSha256);assert.equal(proof.observed,1);assert.equal(proof.failed,false);
 for(const field of ['targetWindow','typeLoad','inFlightWindowPath','finiteTimeStamp'])assert.equal(proof[field],true);
 assert.deepEqual(host.nativeLoadAssertions.assertionResults,manifest.assertionExpectedRows);assert.equal(host.nativeLoadAssertions.assertionSourceSha256,manifest.assertionSourceSha256);
 assert.equal(row.execution.traceTruncated,false);const controls=row.execution.trace.filter(event=>event.stage==='dom-conformance');assert.equal(controls.length,1);
 assert.ok(controls.every(event=>event.engine==='browserEnv'&&event.mode===row.mode&&event.control==='pi-replacement-character'&&event.accepted===(row.mode==='spec')));
 originalRows+=row.result.results.length;hostRows+=host.nativeLoadAssertions.assertionResults.length;
}
assert.equal(originalRows,manifest.originalRows);assert.equal(hostRows,manifest.capturedHostFailureRows);
const sources=JSON.parse(gunzipSync(read('source-files.json.gz')));
for(const [name,sha] of Object.entries(manifest.sourceSha256))assert.equal(hash(sources[name]),sha,name);
const sourceIndex=process.argv.indexOf('--source');if(sourceIndex>=0){const root=process.argv[sourceIndex+1];assert.ok(root);for(const [name,sha] of Object.entries(manifest.sourceSha256))assert.equal(hash(readFileSync(resolve(root,name))),sha,name);}
console.log(JSON.stringify({source:manifest.sourceCommit,runs:24,originalRows,hostRows,scope:'bounded synthetic load and assertion delivery only'}));
