import fs from 'node:fs';import path from 'node:path';import crypto from 'node:crypto';import zlib from 'node:zlib';import assert from 'node:assert/strict';import {fileURLToPath} from 'node:url';
const here=path.dirname(fileURLToPath(import.meta.url)),packet=path.join(here,'packet'),root=path.resolve(here,'../../../..'),hash=data=>crypto.createHash('sha256').update(data).digest('hex');
const read=name=>{const bytes=fs.readFileSync(path.join(packet,name));return name.endsWith('.gz')?zlib.gunzipSync(bytes):bytes;},json=name=>JSON.parse(read(name)),manifest=json('manifest.json');
assert.equal(manifest.schema,1);assert.deepEqual(fs.readdirSync(packet).sort(),[...Object.keys(manifest.files),'manifest.json'].sort());
for(const [name,expected] of Object.entries(manifest.files)){assert.equal(path.basename(name),name);const bytes=fs.readFileSync(path.join(packet,name));assert.equal(bytes.length,expected.bytes);assert.equal(hash(bytes),expected.sha256,name);}
if(process.argv.includes('--source'))for(const [name,expected] of Object.entries(json('source-freeze.json').fixedSourceSha256))assert.equal(hash(fs.readFileSync(path.join(root,name))),expected,name);
const before=json('before.json.gz'),after=json('after.json.gz');assert.equal(before.length,8);assert.equal(after.length,8);
for(const mode of ['chrome-158','spec']){
 let count=0,gains=0;const observed=after.filter(row=>row.mode===mode);assert.equal(observed.length,4);assert.equal(new Set(observed.map(row=>row.file)).size,4);
 for(const row of observed){const prior=before.find(old=>old.mode===mode&&old.file===row.file);assert.ok(prior);for(const execution of [prior,row]){assert.equal(execution.exit,0);assert.equal(execution.stderr,'');assert.equal(execution.actual.complete.status,0);assert.deepEqual(execution.actual.resources,execution.expectedResources);}assert.deepEqual(row.actual.resources,prior.actual.resources);assert.deepEqual(row.actual.results.map(item=>item.name),prior.actual.results.map(item=>item.name));
  row.actual.results.forEach((result,index)=>{assert.equal(result.status,0);const old=prior.actual.results[index];if(old.status!==0){assert.equal(old.status,1);assert.equal(old.message,'DocumentFragment is not defined');gains++;}count++;});
 }
 assert.equal(count,150);assert.equal(gains,6);
}
const audit=json('coverage-audit.json'),t=audit.totals;assert.equal(t.coveredLineCount,t.totalLineCount);assert.equal(t.coveredFunctionCount,t.totalFunctionCount);assert.ok(BigInt(t.coveredBranchCount)*1000n>=BigInt(t.totalBranchCount)*973n);
for(const row of json('source-freeze.json').inventoryAudit){assert.deepEqual(row.added,row.observable==='auto'?['DocumentFragment']:[]);assert.deepEqual(row.removed,[]);assert.equal(row.otherNamesAndOrderUnchanged,true);if(row.observable===false)assert.equal(row.explicitFalseExactArrayUnchanged,true);}
console.log(JSON.stringify({files:Object.keys(manifest.files).length,workers:8,assertionsPerMode:150,fixedPerMode:6,exactBranchPercent:audit.exactBranchPercent,scope:manifest.scope}));
