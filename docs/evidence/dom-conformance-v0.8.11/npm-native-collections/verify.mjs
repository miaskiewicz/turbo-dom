import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gunzipSync} from 'node:zlib';
import {fileURLToPath} from 'node:url';
import {resolve,dirname} from 'node:path';
import assert from 'node:assert/strict';
const dir=dirname(fileURLToPath(import.meta.url));
const hash=b=>createHash('sha256').update(b).digest('hex');
const manifest=JSON.parse(readFileSync(resolve(dir,'manifest.json')));
const packed=readFileSync(resolve(dir,'raw-proof.json.gz'));
assert.equal(hash(packed),manifest.archiveSha256);
const raw=JSON.parse(gunzipSync(packed));
for(const [name,row] of Object.entries(manifest.packed)) {
 const bytes=Buffer.from(raw[name].base64,'base64');
 assert.equal(bytes.length,row.bytes,name);assert.equal(hash(bytes),row.sha256,name);
}
const source=process.argv.indexOf('--source');
if(source!==-1) for(const [name,digest] of Object.entries(manifest.sourceHashes)) assert.equal(hash(readFileSync(resolve(process.argv[source+1],name))),digest,name);
const json=name=>JSON.parse(Buffer.from(raw[name].base64,'base64'));
const rows=json('native-collections-dispatch-wpt-v1.json');assert.equal(rows.length,48);
const totals={};const pairs=new Map();let gains=0;
for(const row of rows){
 assert.equal(row.exit,0);assert.equal(row.prepared.outcome,'complete');
 assert.equal(row.report.complete.status,0);
 assert.deepEqual(row.report.resources,row.preflight.resources);
 assert.equal(row.env.TURBO_DOM_WPT_CONFORMANCE,row.mode);
 const receipts=row.modeAttestation.trim().split('\n').map(s=>JSON.parse(s));
 assert(receipts.some(r=>r.stage==='dom-conformance'&&r.mode===row.mode&&r.accepted===(row.mode==='spec')));
 if(row.backend==='auto')assert(receipts.some(r=>r.stage==='collection-backend'&&r.control==='genuine-native-wrapper'&&r.accepted));
 if(row.row.source.includes('HTMLCollection-as-prototype'))assert.equal(row.route.script,'npm-event-same-realm-worker.mjs');
 const key=row.backend+'/'+row.mode;const t=totals[key]??={rows:0,pass:0,fail:0};t.rows++;
 for(const r of row.report.results){t[r.status===0?'pass':'fail']++;const k=row.mode+'/'+row.row.url+'/'+r.name;const p=pairs.get(k)??{};p[row.backend]=r.status;pairs.set(k,p);}
}
for(const p of pairs.values()){assert(!(p.js===0&&p.auto!==0),'regression');if(p.js!==0&&p.auto===0)gains++;}
assert.equal(gains,14);
assert.deepEqual(totals,{'js/spec':{rows:12,pass:102,fail:7},'js/chrome-158':{rows:12,pass:101,fail:8},'auto/spec':{rows:12,pass:109,fail:0},'auto/chrome-158':{rows:12,pass:108,fail:1}});
const pkg=json('package/package-identity.json');assert.equal(pkg.tarballSha256,manifest.packageTarballSha256);assert.equal(pkg.receipt.apiVersion,2);
assert.equal(pkg.receipt.sourceSha256,manifest.sourceHashes['native-collections/collection_host.cc']);
assert.equal(pkg.files['native-collections/collection-host.node-v147.darwin-arm64.node'],pkg.receipt.binarySha256);
console.log(JSON.stringify({packed:Object.keys(raw).length,sourceHashes:Object.keys(manifest.sourceHashes).length,totals,gains,sourceCommit:manifest.sourceCommit}));
