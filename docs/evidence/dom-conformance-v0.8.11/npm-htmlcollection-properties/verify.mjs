import {readFileSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {resolve} from 'node:path';
import assert from 'node:assert/strict';
const base=new URL('./',import.meta.url),read=name=>readFileSync(new URL(name,base)),hash=bytes=>createHash('sha256').update(bytes).digest('hex');
const manifest=JSON.parse(read('validation-manifest-v1.json'));
for(const [name,entry]of Object.entries(manifest.files)){const bytes=read(name);assert.equal(hash(bytes),entry.sha256,name);if(entry.rawSha256)assert.equal(hash(gunzipSync(bytes)),entry.rawSha256,name);}
const raw=read(manifest.baselineArchive);assert.equal(hash(raw),manifest.baselineArchiveSha256);const baseline=JSON.parse(gunzipSync(raw));
const old=JSON.parse(baseline['npm-chrome-158-report.json']),chrome=JSON.parse(baseline['chrome-report.json']);
const saved=JSON.parse(gunzipSync(read('wpt-records-v1.json.gz'))),capture=JSON.parse(saved['manifest.json']);assert.equal(capture.source,manifest.featureCommit);assert.equal(capture.saved.length,6);
const unique=new Set();let rows=0;
for(const item of capture.saved){const record=JSON.parse(saved[item.name]),row=record.row,key=record.mode+'\0'+row.file;assert.ok(!unique.has(key));unique.add(key);assert.equal(record.source,manifest.featureCommit);const original=old.reports.find(r=>r.file===row.file),control=chrome.reports.find(r=>r.file===row.file);assert.deepEqual(row.resources,original.resources);assert.deepEqual(row.results.map(t=>t.name),original.results.map(t=>t.name));assert.equal(row.complete.status,0);rows+=row.results.length;
 const modes=record.execution.trace.filter(e=>e.stage==='dom-conformance');assert.equal(record.execution.traceTruncated,false);assert.equal(modes.length,1);assert.equal(modes[0].engine,'npm');assert.equal(modes[0].mode,record.mode);assert.equal(modes[0].control,'pi-replacement-character');assert.equal(modes[0].accepted,record.mode==='spec');
 if(row.file.endsWith('HTMLCollection-delete.html'))assert.deepEqual(row.results,control.results);
 else if(row.file.endsWith('HTMLCollection-as-prototype.html')){assert.equal(row.results[0].status,1);assert.equal(row.results[1].status,record.mode==='spec'?0:control.results[1].status);}
 else {assert.deepEqual(row.results,original.results);assert.equal(row.results.find(t=>t.name==='Iterator behavior of Node.childNodes').status,1);}
}
assert.equal(rows,24);
const index=process.argv.indexOf('--source');if(index>=0){const root=process.argv[index+1];assert.ok(root);for(const [name,sha]of Object.entries(manifest.sourceSha256))assert.equal(hash(readFileSync(resolve(root,name))),sha,name);}
console.log(JSON.stringify({source:manifest.featureCommit,runs:6,originalRows:rows,scope:'named deletion and npm inherited-write policy only; known realm/exotic gaps remain'}));
