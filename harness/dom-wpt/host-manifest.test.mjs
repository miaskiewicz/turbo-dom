import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {buildHostManifest,precheckHostManifest,verifyHostManifestBytes} from './host-manifest.mjs';
import {selectedListDigest} from './common-selection.mjs';
import {WPT_REVISION} from './official-manifest.mjs';
const sha=x=>createHash('sha256').update(x).digest('hex'),engines=['npm','browserEnv','chrome'];
function fixture() {
 const source='dom/example.html',url='/dom/example.html',hash=sha('fixture');
 const row={source,url,type:'testharness',support:Object.fromEntries(engines.map(x=>[x,'reviewed']))};
 const frozen={wptRevision:WPT_REVISION,count:1,variants:[{source,url}]};frozen.selectionSha256=selectedListDigest(frozen.variants);
 const identity={implementation:'a'.repeat(40),sourceTree:'b'.repeat(40),trackedDiffSha256:sha(''),wptRevision:WPT_REVISION};
 const preflight={kind:'WPT execution plan; no tests executed',preflight:true,revision:WPT_REVISION,implementation:identity.implementation,trackedDiffSha256:identity.trackedDiffSha256,preflightResults:engines.map(engine=>({source,variant:url,engine,status:'ready',resources:{[source]:hash}}))};
 const artifacts=Object.fromEntries(['npmParser','npmCss','native','nativeDocument','nativeClassic','nativeAsync','chrome','playwright','node'].map(name=>[name,{path:'/tmp/'+name,sha256:sha(name)}]));
 return {frozen,preflight,identity,rows:[row],artifacts,inputHashes:{frozenSha256:sha('frozen'),preflightSha256:sha('preflight')},expectedCount:1,expectedDigest:frozen.selectionSha256,routeFor:(row,engine)=>({script:engine+'-worker.mjs',args:[row.source]}),preflightFor:()=>({status:'ready',resources:{[source]:hash}}),resourceHash:()=>hash,workerHash:()=>sha('worker')};
}
test('inventory retains exact identities but never certifies hosts',()=>{
 const args=fixture(),m=buildHostManifest(args);assert.equal(m.variants.length,1);assert.equal(m.selection.sha256,args.expectedDigest);
 for(const engine of engines) {const host=m.variants[0].hosts[engine];assert.equal(host.status,'unproven');assert.equal(host.preflight,'ready');assert.equal(host.resources[args.rows[0].source],sha('fixture'));assert.equal(host.workerSha256,sha('worker'));}
 for(const artifact of Object.values(m.artifacts))assert.equal(artifact.sourceProvenance,'unverified');
});
test('inventory rejects missing, stale and duplicate source evidence',()=>{
 let x=fixture();x.identity.implementation='c'.repeat(40);assert.throws(()=>buildHostManifest(x),/identity mismatch/);
 x=fixture();x.identity.trackedDiffSha256=sha('dirty');assert.throws(()=>buildHostManifest(x),/clean source/);
 x=fixture();x.frozen.variants=[];assert.throws(()=>buildHostManifest(x),/frozen selection/);
 x=fixture();x.rows=[];assert.throws(()=>buildHostManifest(x),/variant missing/);
 x=fixture();x.rows.push(x.rows[0]);assert.throws(()=>buildHostManifest(x),/duplicate plan/);
 x=fixture();x.preflight.preflightResults.push(x.preflight.preflightResults[0]);assert.throws(()=>buildHostManifest(x),/duplicate preflight/);
 x=fixture();x.preflight.preflightResults.pop();assert.throws(()=>buildHostManifest(x),/unavailable/);
 x=fixture();x.routeFor=()=>null;assert.throws(()=>buildHostManifest(x),/unavailable/);
 x=fixture();x.preflightFor=()=>({status:'unsupported'});assert.throws(()=>buildHostManifest(x),/closure drift/);
 x=fixture();x.preflightFor=()=>({status:'ready',resources:{'dom/example.html':sha('changed')}});assert.throws(()=>buildHostManifest(x),/closure drift/);
 x=fixture();x.resourceHash=()=>sha('changed');assert.throws(()=>buildHostManifest(x),/resource drift/);
 x=fixture();x.workerHash=()=>null;assert.throws(()=>buildHostManifest(x),/worker identity/);
 x=fixture();delete x.artifacts.nativeDocument;assert.throws(()=>buildHostManifest(x),/artifact identity/);
 x=fixture();delete x.inputHashes.preflightSha256;assert.throws(()=>buildHostManifest(x),/input file identity/);
});

test('verification refuses any changed manifest bytes',()=>{
 const base=JSON.stringify(buildHostManifest(fixture()),null,2)+'\n';
 assert.equal(verifyHostManifestBytes(base,base),true);
 for(const field of ['workerSha256','resources','route','artifacts','selection','status']) {
   const changed=base.replace(`"${field}"`,`"changed-${field}"`);assert.notEqual(changed,base);assert.throws(()=>verifyHostManifestBytes(base,changed),/drift/);
 }
 assert.throws(()=>verifyHostManifestBytes(null,base),/drift/);
});

test('verification precheck rejects worker, resource, artifact and evidence drift',()=>{
 const args=fixture(),base=buildHostManifest(args),check=manifest=>precheckHostManifest(manifest,args);
 assert.equal(check(base),true);
 for(const mutate of [
  m=>{m.variants[0].hosts.npm.workerSha256=sha('other')},
  m=>{m.variants[0].hosts.npm.resources['dom/example.html']=sha('other')},
  m=>{m.artifacts.native.sha256=sha('other')},
  m=>{m.variants[0].hosts.npm.status='certified'},
  m=>{delete m.variants[0].hosts.chrome},
  m=>{m.inputs.preflightSha256=sha('other')},
 ]) {const changed=structuredClone(base);mutate(changed);assert.throws(()=>check(changed),/drift/);}
 const noWorker={...args,workerHash:()=>sha('changed')};assert.throws(()=>precheckHostManifest(base,noWorker),/worker drift/);
 const noResource={...args,resourceHash:()=>sha('changed')};assert.throws(()=>precheckHostManifest(base,noResource),/resource drift/);
});
