import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gunzipSync} from 'node:zlib';
import {dirname,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import assert from 'node:assert/strict';
const dir=dirname(fileURLToPath(import.meta.url)),hash=b=>createHash('sha256').update(b).digest('hex');
const m=JSON.parse(readFileSync(resolve(dir,'manifest.json'))),bytes=readFileSync(resolve(dir,'raw-proof.json.gz'));assert.equal(hash(bytes),m.archiveSha256);
const packed=JSON.parse(gunzipSync(bytes));
for(const[name,row]of Object.entries(m.packed)){const b=Buffer.from(packed[name].base64,'base64');assert.equal(b.length,row.bytes);assert.equal(hash(b),row.sha256,name);}
if(process.argv.includes('--source'))for(const[name,digest]of Object.entries(m.sourceHashes))assert.equal(hash(readFileSync(resolve(process.argv[process.argv.indexOf('--source')+1],name))),digest,name);
const json=name=>JSON.parse(Buffer.from(packed[name].base64,'base64'));
const baseline=json('native-collections-dispatch-wpt-v1.json'),current=json('collection-fallback-dispatch-wpt-v1.json'),wasm=json('collection-fallback-wasm-dispatch-wpt-v2.json');
assert.equal(current.length,48);assert.equal(wasm.length,48);let gains=0;
function check(r){assert.equal(r.exit,0);assert.equal(r.prepared.outcome,'complete');assert.equal(r.report.complete.status,0);assert.deepEqual(r.report.resources,r.preflight.resources);const pi=r.modeAttestation.trim().split('\n').map(s=>JSON.parse(s)).filter(r=>r.stage==='dom-conformance');assert.deepEqual(pi,[{stage:'dom-conformance',engine:'npm',mode:r.mode,control:'pi-replacement-character',accepted:r.mode==='spec'}]);}
for(let i=0;i<48;i++){const a=baseline[i],b=current[i];check(b);assert.deepEqual([a.backend,a.mode,a.row.url],[b.backend,b.mode,b.row.url]);assert.deepEqual(a.report.resources,b.report.resources);assert.equal(a.report.results.length,b.report.results.length);for(let n=0;n<a.report.results.length;n++){const old=a.report.results[n],now=b.report.results[n];assert.equal(old.name,now.name);if(old.status===0)assert.equal(now.status,0,'regression');if(old.status!==0&&now.status===0){assert.equal(b.backend,'js');assert.equal(b.mode,'spec');gains++;}}}
assert.equal(gains,7);
const totals={};
for(const r of wasm){check(r);const inventory=JSON.parse(r.addonInventory);assert.equal(r.args[0],'--no-addons');assert(inventory.execArgv.includes('--no-addons'));assert.equal(inventory.parserMode,'wasm');assert.equal(r.env.TURBO_DOM_PARSER,'wasm');assert.deepEqual(inventory.addons,[]);assert(!r.modeAttestation.includes('collection-backend'));const js=current.find(x=>x.backend==='js'&&x.mode===r.mode&&x.row.url===r.row.url);assert.deepEqual(r.report.results,js.report.results);const key=r.backend+'/'+r.mode,t=totals[key]??={pass:0,fail:0};for(const row of r.report.results)t[row.status===0?'pass':'fail']++;}
assert.deepEqual(totals,{'js/spec':{pass:109,fail:0},'js/chrome-158':{pass:101,fail:8},'auto/spec':{pass:109,fail:0},'auto/chrome-158':{pass:101,fail:8}});
console.log(JSON.stringify({sourceCommit:m.sourceCommit,packed:Object.keys(packed).length,sourceHashes:Object.keys(m.sourceHashes).length,workers:96,gains,wasm:totals}));
