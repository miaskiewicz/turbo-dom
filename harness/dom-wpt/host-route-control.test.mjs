import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {validateRouteControl} from './host-route-control.mjs';
const hash='a'.repeat(64), file='dom/nodes/example.html', variant='/'+file;
const resources={[file]:hash,'resources/testharness.js':hash};
const sentinel={name:'route assertion sentinel',message:'assert_true: route sentinel expected true got false'};
const row={name:'existing test',status:1,message:'existing failure'}, identity={implementation:'b'.repeat(40),sourceTree:'c'.repeat(40),wptRevision:'d'.repeat(40),trackedDiffSha256:hash}, route={script:'worker.mjs',args:['fixture']};
const manifest={schema:1,kind:'source-pinned host inventory; not certification',identity,selection:{count:1,sha256:hash},artifacts:{probe:{sha256:hash,sourceProvenance:'unverified'}},variants:[{source:file,url:variant,hosts:{npm:{status:'unproven',preflight:'ready',workerSha256:hash,resources,route}}}]};
const manifestBytes=JSON.stringify(manifest),manifestSha256=createHash('sha256').update(manifestBytes).digest('hex');
const report=results=>({file,resources:{...resources},results,complete:{status:0}});
const make=()=>({manifestBytes,manifestSha256,host:'npm',variant,observed:{identity,route,workerSha256:hash,resources,artifactSha256:{probe:hash}},sentinel,baseline:report([{...row}]),fault:report([{...row},{...sentinel,status:1}])});
test('route evidence preserves failures and remains unproven',()=>{
 assert.deepEqual(validateRouteControl(make()),{manifestSha256,file,variant,host:'npm',sentinel:sentinel.name,certification:'unproven'});
});
test('route evidence rejects missing, swallowed, duplicated and altered reports',()=>{
 for(const breakIt of [x=>x.fault.results.pop(),x=>x.fault.results[1].status=0,x=>x.fault.results.push({...x.fault.results[1]}),x=>x.fault.results[1].message='wrong assertion',x=>x.fault.results[0].status=0,x=>x.fault.complete.status=1,x=>x.fault.outcome='timeout',x=>delete x.fault.resources[file],x=>x.fault.resources.extra=hash,x=>x.fault.resources[file]='b'.repeat(64),x=>x.manifestSha256='b'.repeat(64),x=>x.manifestBytes='tampered',x=>x.baseline.results=[],x=>x.baseline.results.push({...x.baseline.results[0]}),x=>x.variant='/wrong',x=>x.host='chrome',x=>x.observed={...x.observed,workerSha256:'b'.repeat(64)},x=>x.observed={...x.observed,route:{script:'wrong.mjs',args:['fixture']}},x=>x.observed={...x.observed,artifactSha256:{probe:'b'.repeat(64)}},x=>x.observed={...x.observed,identity:{implementation:'other'}},x=>x.observed={...x.observed,identity:undefined}]) {const x=make();breakIt(x);assert.equal(validateRouteControl(x),null);}
});

test('route evidence rejects malformed manifest even when its digest matches',()=>{
 for(const mutate of [m=>{m.identity=undefined},m=>{m.identity.sourceTree='invalid'},m=>{m.variants[0].hosts.npm.status='certified'},m=>{delete m.variants[0].hosts.npm.resources[file]}]) {
  const x=make(), m=JSON.parse(x.manifestBytes);mutate(m);x.manifestBytes=JSON.stringify(m);x.manifestSha256=createHash('sha256').update(x.manifestBytes).digest('hex');
  if(!m.identity) x.observed={...x.observed,identity:undefined};
  assert.equal(validateRouteControl(x),null);
 }
 const x=make();x.manifestBytes='null';x.manifestSha256=createHash('sha256').update(x.manifestBytes).digest('hex');assert.equal(validateRouteControl(x),null);
});
