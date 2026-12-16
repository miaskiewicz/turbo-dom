import {readFileSync}from'node:fs';
import {gunzipSync}from'node:zlib';
import {createHash}from'node:crypto';
import {fileURLToPath,pathToFileURL}from'node:url';
import {resolve,dirname}from'node:path';
import assert from'node:assert/strict';
const dir=dirname(fileURLToPath(import.meta.url)),manifest=JSON.parse(readFileSync(resolve(dir,'validation-manifest.json')));
const digest=b=>createHash('sha256').update(b).digest('hex');
for(const[name,sha]of Object.entries(manifest.packed)){
 const bytes=readFileSync(resolve(dir,name));assert.equal(digest(bytes),sha,name);assert.equal(digest(gunzipSync(bytes)),manifest.unpacked[name],name+' unpacked');
}
const unpack=name=>JSON.parse(gunzipSync(readFileSync(resolve(dir,name))));
const oracle=unpack('frozen-chrome-five-variants.json.gz');let rows=0;
for(const mode of ['chrome-158','spec'])for(const reference of oracle){
 const name=reference.file.split('/').at(-1),actual=unpack('wpt-'+mode+'-'+name+'.json.gz');
 assert.deepEqual(actual.resources,reference.resources);assert.equal(actual.complete.status,0);assert.equal(actual.execution.traceTruncated,false);
 const trace=actual.execution.trace.filter(t=>t.stage==='dom-conformance');assert.equal(trace.length,1);assert.equal(trace[0].engine,'browserEnv');assert.equal(trace[0].mode,mode);assert.equal(trace[0].accepted,mode==='spec');
 assert.deepEqual(actual.results.map(t=>t.name),reference.results.map(t=>t.name));rows+=actual.results.length;
 const expected=reference.results.map(t=>({...t}));
 if(mode==='spec'&&name==='HTMLCollection-as-prototype.html'){expected[1].status=0;expected[1].message=null;}
 assert.deepEqual(actual.results.map(t=>t.status),expected.map(t=>t.status));
}
assert.equal(rows,54);
const arg=process.argv.indexOf('--source');
if(arg!==-1){const root=resolve(process.argv[arg+1]);for(const[path,sha]of Object.entries(manifest.sourceHashes))assert.equal(digest(readFileSync(resolve(root,path))),sha,path);
 const{validModeEvidence}=await import(pathToFileURL(resolve(root,'harness/dom-wpt/conformance-mode.mjs')));
 for(const mode of ['chrome-158','spec'])for(const reference of oracle){const actual=unpack('wpt-'+mode+'-'+reference.file.split('/').at(-1)+'.json.gz');assert.equal(validModeEvidence(actual.execution,'browserEnv',mode),true);}
}
console.log(`Verified ${Object.keys(manifest.packed).length} packed/raw hashes, 54 original WPT rows, 10 actual mode controls${arg===-1?'':', and source hashes'}. Scope remains bounded and provisional.`);
