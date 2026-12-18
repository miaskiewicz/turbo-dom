import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const manifest=JSON.parse(readFileSync(new URL('./manifest.json',import.meta.url)));
for(const entry of Object.values(manifest.logs)) {
 const bytes=readFileSync(new URL(entry.file,import.meta.url));
 assert.equal(sha(bytes),entry.compressedSha256);assert.equal(sha(gunzipSync(bytes)),entry.uncompressedSha256);
}
assert.deepEqual(manifest.introducedFailures,[]);
const reports=['chrome158','npm-strict','npm-chrome'].map(name=>JSON.parse(readFileSync(new URL(`../../../../harness/webidl/results/npm-fixed/webidl-${name}.json`,import.meta.url))));
for(const report of reports) {
 assert.equal(report.controlVerified,true);assert.equal(report.complete.status,0);
 const measured=report.results.filter(row=>!row.name.startsWith('harness control '));
 assert.equal(measured.length,1504);assert.equal(new Set(measured.map(row=>row.name)).size,1504);
 assert.equal(measured.filter(row=>row.status===1).length,report.summary.fail);
 if(report.engine==='npm'){assert.equal(report.transport.verified,true);assert.equal(report.transport.exit,0);}
 assert.deepEqual(report.resources,reports[0].resources);
}
assert.deepEqual(reports.map(report=>report.summary.fail),[16,15,16]);
const reference=new Map(reports[0].results.map(row=>[row.name,row.status]));
assert.deepEqual(reports.slice(1).map(report=>report.results.filter(row=>reference.get(row.name)!==row.status).length),[3,2]);
console.log('Verified npm Web IDL reports and retained same-host test evidence');
