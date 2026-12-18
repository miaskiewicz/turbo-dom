import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
const read=name=>readFileSync(new URL(name,import.meta.url));
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const manifest=JSON.parse(read('manifest.json')),compressed=read('packet.json.gz');
assert.equal(sha(compressed),manifest.compressedSha256);
assert.equal(compressed.length,manifest.compressedBytes);
const bytes=gunzipSync(compressed);assert.equal(sha(bytes),manifest.uncompressedSha256);assert.equal(bytes.length,manifest.uncompressedBytes);
const packet=JSON.parse(bytes),files=new Map();
assert.equal(packet.testedSourceCommit,manifest.testedSourceCommit);
for(const entry of packet.files){assert.ok(!files.has(entry.path));const data=Buffer.from(entry.text);assert.equal(data.length,entry.bytes);assert.equal(sha(data),entry.sha256);files.set(entry.path,entry);}
assert.equal(files.size,manifest.files.length);
for(const entry of manifest.files)assert.deepEqual({path:files.get(entry.path)?.path,sha256:files.get(entry.path)?.sha256,bytes:files.get(entry.path)?.bytes},entry);
const json=name=>JSON.parse(files.get(name).text),frozen=json('matrix/frozen-selection.json'),added=json('matrix/next50-selection.json');
assert.equal(frozen.count,451);assert.equal(added.count,50);
const expected=new Set(frozen.variants.map(row=>JSON.stringify([row.source,row.url]))),extra=new Set(added.variants.map(row=>JSON.stringify([row.source,row.url])));
const counts={};let baseline;
for(const id of ['chrome','npm-chrome-158','browserEnv-chrome-158','npm-spec','browserEnv-spec']){
 const report=json('matrix/'+id+'-report.json'),journal=files.get('matrix/'+id+'-journal.jsonl').text.trim().split('\n').map(line=>JSON.parse(line));
 assert.equal(report.implementation,packet.testedSourceCommit);assert.equal(report.sourceState.dirty,false);assert.equal(report.reports.length,451);assert.equal(report.selection.sha256,frozen.selectionSha256);assert.equal(journal.at(-1).kind,'complete');assert.deepEqual(journal.filter(row=>row.kind==='variant').map(row=>row.report),report.reports);
 const pairs=new Set(report.reports.map(row=>JSON.stringify([row.file,row.variant])));assert.deepEqual(pairs,expected);
 const raw={pass:0,fail:0,newPass:0,newFail:0};const signatures={};
 for(const row of report.reports){if(row.outcome!=='complete'){assert.ok(id.startsWith('npm-'));assert.equal(row.reason,'owned-global private identity failed');continue;}assert.equal(row.complete.status,0);signatures[row.variant]=row.results.map(test=>[test.name,test.status]).sort((a,b)=>JSON.stringify(a).localeCompare(JSON.stringify(b)));for(const test of row.results){assert.ok(test.status===0||test.status===1);raw[test.status===0?'pass':'fail']++;if(extra.has(JSON.stringify([row.file,row.variant])))raw[test.status===0?'newPass':'newFail']++;}}
 assert.equal(raw.pass+raw.fail,id.startsWith('npm-')?52531:52537);assert.equal(raw.newPass,5489);assert.equal(raw.newFail,0);
 if(id==='chrome')baseline=signatures;else{assert.equal(report.domConformance,id.endsWith('spec')?'spec':'chrome-158');if(id.endsWith('chrome-158'))for(const [url,rows] of Object.entries(signatures))assert.deepEqual(rows,baseline[url]);}
 counts[id]=raw;
}
const summary=json('comparisons/summary.json');assert.equal(summary.buildIdentity.sourceCommit,packet.testedSourceCommit);
for(const scope of Object.values(summary.scopes))for(const lane of Object.values(scope.adapterQualification))assert.deepEqual(lane.guardFailureCounts,{});
for(const engine of ['npm','browserEnv'])assert.equal(summary.scopes.all451.comparisons[engine+'SpecVsReviewedWpt'].conservative.expectations.accepted,engine==='browserEnv');
console.log(JSON.stringify({verified:true,source:packet.testedSourceCommit,files:files.size,packetSha256:manifest.compressedSha256,counts},null,2));
