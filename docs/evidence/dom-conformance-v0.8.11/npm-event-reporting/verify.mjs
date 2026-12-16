import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gunzipSync} from 'node:zlib';
import {resolve} from 'node:path';
import assert from 'node:assert/strict';
const base=new URL('./',import.meta.url),read=name=>readFileSync(new URL(name,base)),hash=bytes=>createHash('sha256').update(bytes).digest('hex');
const manifest=JSON.parse(read('manifest.json'));
for(const[name,entry]of Object.entries(manifest.files)){
 const bytes=read(name);assert.equal(hash(bytes),entry.sha256,name);assert.equal(bytes.length,entry.bytes,name);
 if(entry.unpackedSha256){const raw=gunzipSync(bytes);assert.equal(hash(raw),entry.unpackedSha256,name);assert.equal(raw.length,entry.unpackedBytes,name);}
}
const archive=read(manifest.baselineArchive);assert.equal(hash(archive),manifest.baselineArchiveSha256);
const saved=JSON.parse(gunzipSync(archive)),build=JSON.parse(saved['build-provenance.json']);
assert.equal(manifest.binarySha256.parser,build.artifacts['turbo-dom-parser.darwin-arm64.node']);assert.equal(manifest.binarySha256.css,build.artifacts['turbo-dom-css.darwin-arm64.node']);assert.deepEqual(manifest.nativeSourceChangesFromBuild,[]);
const sources=JSON.parse(gunzipSync(read('source-files.json.gz')));for(const[name,sha]of Object.entries(manifest.sourceSha256))assert.equal(hash(sources[name]),sha,name);
for(const stem of ['event-dispatch','event-borrowed-window']){
 const control=JSON.parse(sources[`test/fixtures/${stem}-chrome158-v1.json`]);
 assert.equal(control.executableSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');assert.equal(control.browser,'158.0.8127.88');assert.equal(control.v8,'15.8.62.31');
 assert.equal(hash(sources[`scripts/${stem}-probe.js`]),control.probeSha256);assert.equal(hash(sources[`scripts/${stem}-chrome-control.mjs`]),control.collectorSha256);
}
const records=JSON.parse(gunzipSync(read('node-records.json.gz'))),unique=new Set();let rows=0,modeControls=0;
for(const[name,text]of Object.entries(records)){
 const mode=name.startsWith('chrome-158-')?'chrome-158':'spec',packet=JSON.parse(text),run=packet.run,data=JSON.parse(run.stdout);
 assert.equal(packet.source,manifest.sourceCommit);assert.equal(packet.sourceTree,manifest.sourceTree);assert.equal(packet.mode,mode);
 assert.equal(run.status,0,name);assert.equal(data.complete.status,0,name);assert.ok(!data.outcome||data.outcome==='complete');assert.equal(run.execution.traceTruncated,false);
 assert.ok(!run.execution.trace.some(row=>row.stage==='invalid-trace'));
 const controls=run.execution.trace.filter(row=>row.stage==='dom-conformance');assert.ok(controls.length);
 for(const row of controls){assert.equal(row.engine,'npm');assert.equal(row.mode,mode);assert.equal(row.control,'pi-replacement-character');assert.equal(row.accepted,mode==='spec');}modeControls+=controls.length;
 const expected=JSON.parse(saved[`npm-${mode}-report.json`]).reports.find(row=>row.file===data.file);assert.ok(expected);assert.deepEqual(packet.resourceSnapshotAtRun,expected.resources);assert.equal(packet.workerResourceEcho,data.resources!==undefined);if(data.resources!==undefined)assert.deepEqual(data.resources,expected.resources);else assert.ok(data.file.includes('Event-dispatch-throwing')||data.file==='dom/window-extends-event-target.html');assert.deepEqual(data.results.map(row=>row.name),expected.results.map(row=>row.name));
 let statuses;if(data.file.includes('Event-dispatch-click'))statuses=[0,0,0,0,1,1];else if(data.file.includes('Event-dispatch-throwing'))statuses=[0,0];else if(data.file.includes('event-global-set-before'))statuses=[mode==='spec'?0:1];else{assert.equal(data.file,'dom/window-extends-event-target.html');statuses=[1,1,0];}
 assert.deepEqual(data.results.map(row=>row.status),statuses,name);if(data.file.includes('Event-dispatch-click'))assert.ok(data.results.slice(4).every(row=>row.message==='assert_false: expected false got true'));
 const key=mode+'\0'+data.file;assert.ok(!unique.has(key));unique.add(key);rows+=data.results.length;
}
assert.equal(unique.size,manifest.runs);assert.equal(rows,manifest.originalRows);
const gate=gunzipSync(read('final-normal-hook.log.gz')).toString();for(const line of ['ℹ tests 2344','ℹ pass 2341','ℹ fail 0','97.51'])assert.ok(gate.includes(line),line);
const sourceIndex=process.argv.indexOf('--source');if(sourceIndex>=0){const root=process.argv[sourceIndex+1];assert.ok(root);for(const[name,sha]of Object.entries(manifest.sourceSha256))assert.equal(hash(readFileSync(resolve(root,name))),sha,name);}
console.log(JSON.stringify({source:manifest.sourceCommit,runs:unique.size,originalRows:rows,modeControls,sourceFiles:Object.keys(sources).length,scope:'bounded event reporting/private current-event/type-date cancellation; two Chrome variants remain held'}));
