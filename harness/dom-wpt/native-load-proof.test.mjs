import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdtempSync,rmSync} from 'node:fs';
import {join} from 'node:path';
import {tmpdir} from 'node:os';
import {spawnSync} from 'node:child_process';
import {gunzipSync} from 'node:zlib';
import {CLASSIC_ASSERTION_ROWS,CLASSIC_ASSERTION_SCRIPT} from './npm-classic-assertion-proof.mjs';
import {makeRangeProbe,makeVerifiedRangeProbe} from './ranges-load-worker.mjs';
import {NATIVE_LOAD_MODEL,NATIVE_LOAD_SOURCE_SHA256,nativeLoadData,validNativeLoadData,validNativeLoadObservation} from './native-load-proof.mjs';
import {rangeLoadHost,validRangeLoad} from './range-load-evidence.mjs';
import {documentScripts} from './browser-env-document.mjs';
import {runWorker} from './worker-process.mjs';
import {validModeEvidence} from './conformance-mode.mjs';
const observation=()=>({model:NATIVE_LOAD_MODEL,sourceSha256:NATIVE_LOAD_SOURCE_SHA256,observed:1,targetWindow:true,typeLoad:true,inFlightWindowPath:true,finiteTimeStamp:true,failed:false});
const raw=()=>({nativeLoadProof:observation(),complete:{status:0},results:[{name:'original fixture',status:1,message:'original WPT failure'},...CLASSIC_ASSERTION_ROWS.map(row=>({...row}))]});
test('native load rejects descriptive-only, missing, mixed and stale receipts',()=>{
 const good=nativeLoadData(raw());assert.equal(validNativeLoadData(good),true);assert.equal(good.results.length,1);assert.equal(good.results[0].status,1);
 for(const mutate of [d=>delete d.nativeLoadProof,d=>d.nativeLoadProof.observed=0,d=>d.nativeLoadProof.observed=2,d=>d.nativeLoadProof.targetWindow=false,d=>d.nativeLoadProof.typeLoad=false,d=>d.nativeLoadProof.inFlightWindowPath=false,d=>d.nativeLoadProof.finiteTimeStamp=false,d=>d.nativeLoadProof.failed=true,d=>d.nativeLoadProof.sourceSha256='bad',d=>d.results.pop(),d=>d.results[1].status=0]){
  const data=raw();data.nativeLoadAssertions=good.nativeLoadAssertions;mutate(data);const out=nativeLoadData(data);
  assert.equal(out.outcome,'harness-error');assert.equal(out.complete,null);assert.equal(out.results.length,1);assert.equal(out.partialResults,undefined);assert.equal(validNativeLoadData(out),false);
 }
 assert.equal(validNativeLoadObservation(null),false);
 const file='dom/ranges/Range-intersectsNode-2.html';assert.equal(validRangeLoad('browserEnv',{file,loadHost:rangeLoadHost('browserEnv',file)}),false);assert.equal(validRangeLoad('npm',{file,loadHost:rangeLoadHost('npm',file)}),true);assert.equal(validRangeLoad('browserEnv',{file,loadHost:rangeLoadHost('browserEnv',file,good)}),true);
});
test('verified load preserves original script bytes and refuses ambiguous host boundaries',()=>{
 const scripts=['harness','test(()=>{},"original")'];const legacy=makeRangeProbe(scripts),verified=makeVerifiedRangeProbe(scripts);
 assert.ok(legacy.includes(JSON.stringify(scripts)));assert.ok(verified.includes(JSON.stringify(scripts)));
 assert.throws(()=>makeVerifiedRangeProbe(['harness',"dispatchEvent(new Event('load'));" ]),/boundary/);
 assert.throws(()=>makeVerifiedRangeProbe(['harness','__loadObserve()']),/reserved/);
});
const root=process.env.WPT_ROOT,probe=process.env.WPT_DOCUMENT_PROBE;
const baseline=()=>JSON.parse(gunzipSync(readFileSync(new URL('../../docs/evidence/dom-conformance-v0.8.11/full-mode-candidates-f5f396777/raw-files.json.gz',import.meta.url))));
test('all twelve real native load/query variants keep original f5 rows in both modes',{skip:!root||!probe,timeout:120000},async()=>{
 const saved=baseline();
 for(const mode of ['chrome-158','spec'])for(const row of JSON.parse(saved[`browserEnv-${mode}-report.json`]).reports.filter(row=>['ranges-load-worker.mjs','range-shadow-native-worker.mjs'].some(name=>row.execution.script.endsWith('/'+name)))){
  const query=row.execution.script.endsWith('/range-shadow-native-worker.mjs'),script=new URL(query?'./range-shadow-native-worker.mjs':'./ranges-load-worker.mjs',import.meta.url).pathname;
  const args=query?[root,row.file,row.variant,probe,JSON.stringify(row.resources)]:[root,row.file,probe,JSON.stringify(row.resources)];
  const run=await runWorker(script,args,{timeout:15000,env:{TURBO_DOM_WPT_CONFORMANCE:mode}});assert.equal(run.status,0,run.stderr);
  const result=JSON.parse(run.stdout);assert.deepEqual(result.results,row.results,row.variant+':'+mode);assert.deepEqual(result.resources,row.resources);assert.equal(result.complete.status,0);assert.equal(validModeEvidence(run.execution,'browserEnv',mode),true);assert.equal(validNativeLoadData(query?result.queryHost:result.loadHost),true);
 }
});
test('real native load faults cannot certify a surviving synchronous fixture row',{skip:!root||!probe,timeout:120000},()=>{
 const file='dom/ranges/Range-intersectsNode-2.html',html=readFileSync(join(root,file),'utf8'),harness=readFileSync(join(root,'resources/testharness.js'),'utf8'),scripts=[harness,...documentScripts(html).filter(block=>!block.source).map(block=>block.inline)],dir=mkdtempSync(join(tmpdir(),'native-load-fault-'));
 try {
  const p=join(dir,'probe.js'),d=join(dir,'fixture.html');writeFileSync(d,html);
  const source=makeVerifiedRangeProbe(scripts);
  const variants={
   noDispatch:source.replace('__loadApply(__loadDispatch,__loadGlobal,[__loadEvent]);',''),
   fakeEvent:source.replace("__loadEvent=new __loadEventConstructor('load');","__loadEvent={type:'load',target:__loadGlobal};"),
   noObserver:source.replace("__loadApply(__loadAdd,__loadGlobal,['load',__loadObserve]);",''),
   doubleDispatch:source.replace('__loadApply(__loadDispatch,__loadGlobal,[__loadEvent]);','__loadApply(__loadDispatch,__loadGlobal,[__loadEvent]);__loadApply(__loadDispatch,__loadGlobal,[__loadEvent]);'),
   swallowedAssertions:source.replace(JSON.stringify(CLASSIC_ASSERTION_SCRIPT),JSON.stringify('assert_true=()=>{};'+CLASSIC_ASSERTION_SCRIPT)),
  };
  for(const [name,js] of Object.entries(variants)){
   assert.notEqual(js,source,name);writeFileSync(p,js);const run=spawnSync(probe,[p,d],{encoding:'utf8',timeout:12000});assert.equal(run.status,0,run.stderr);const data=nativeLoadData(JSON.parse(run.stdout));assert.equal(data.outcome,'harness-error',name);assert.equal(data.complete,null);assert.equal(data.results.length,1,name);assert.equal(data.results[0].status,0);assert.equal(validNativeLoadData(data),false);
  }
  const poisoned=makeVerifiedRangeProbe([scripts[0],scripts[1]+"\ndispatchEvent=()=>true;Event=class {};JSON.stringify=()=>'{fake}';Reflect.apply=()=>{throw Error('fake apply')};eval=()=>{};"]);
  writeFileSync(p,poisoned);const run=spawnSync(probe,[p,d],{encoding:'utf8',timeout:12000});assert.equal(run.status,0,run.stderr);const data=nativeLoadData(JSON.parse(run.stdout));assert.equal(validNativeLoadData(data),true);assert.equal(data.results.length,1);
 }finally{rmSync(dir,{recursive:true,force:true});}
});
