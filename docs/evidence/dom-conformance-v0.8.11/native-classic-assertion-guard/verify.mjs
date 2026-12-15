import {readFileSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
import {resolve} from 'node:path';
const base=new URL('./',import.meta.url),read=name=>readFileSync(new URL(name,base));
const hash=b=>createHash('sha256').update(b).digest('hex'),manifest=JSON.parse(read('manifest.json'));
for(const [name,entry] of Object.entries(manifest.files)){
 const bytes=read(name);assert.equal(hash(bytes),entry.sha256,name);assert.equal(bytes.length,entry.bytes,name);
 if(entry.unpackedSha256){const raw=gunzipSync(bytes);assert.equal(hash(raw),entry.unpackedSha256,name);assert.equal(raw.length,entry.unpackedBytes,name);}
}
const archive=read(manifest.baselineArchive);assert.equal(hash(archive),manifest.baselineArchiveSha256);
const baseline=JSON.parse(gunzipSync(archive)),saved=JSON.parse(gunzipSync(read('native-records.json.gz')));
const capture=JSON.parse(saved['manifest.json']);assert.equal(capture.source,manifest.sourceCommit);assert.equal(capture.records.length,6);
let originalRows=0,hostRows=0;
for(const item of capture.records){
 const row=JSON.parse(saved[item.name]),expected=JSON.parse(baseline[`browserEnv-${row.mode}-report.json`]).reports.find(test=>test.file===row.file);
 assert.equal(row.source,manifest.sourceCommit);assert.equal(row.probeSha256,manifest.probeSha256);assert.equal(row.status,0);
 assert.deepEqual(row.result.resources,expected.resources);assert.deepEqual(row.result.results,expected.results);assert.equal(row.result.complete.status,0);
 assert.deepEqual(row.result.classicHost.assertionResults,manifest.assertionExpectedRows);assert.equal(row.result.classicHost.assertionSourceSha256,manifest.assertionSourceSha256);
 assert.equal(row.execution.traceTruncated,false);const controls=row.execution.trace.filter(event=>event.stage==='dom-conformance');assert.equal(controls.length,1);
 assert.ok(controls.every(event=>event.engine==='browserEnv'&&event.mode===row.mode&&event.control==='pi-replacement-character'&&event.accepted===(row.mode==='spec')));
 originalRows+=row.result.results.length;hostRows+=row.result.classicHost.assertionResults.length;
}
assert.equal(originalRows,manifest.originalRows);assert.equal(hostRows,manifest.capturedHostFailureRows);
const inventory=JSON.parse(gunzipSync(read('host-inventory.json.gz')));assert.equal(inventory.scopeVariants,303);assert.equal(inventory.resourceFiles,322);assert.deepEqual(inventory.resourceMismatches,[]);assert.ok(inventory.variants.every(row=>!row.auditState.includes('certified')));
const sourceIndex=process.argv.indexOf('--source');if(sourceIndex>=0){const root=process.argv[sourceIndex+1];assert.ok(root);for(const [name,expected] of Object.entries(manifest.sourceSha256))assert.equal(hash(readFileSync(resolve(root,name))),expected,name);}
console.log(JSON.stringify({files:Object.keys(manifest.files).length,source:manifest.sourceCommit,runs:6,originalRows,hostRows,inventory:303,resources:322,scope:'bounded assertion delivery only'}));
