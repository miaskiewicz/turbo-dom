import {scopedFaultPreload} from './test-support/npm-scoped-fault.mjs';
import {prepareNativeAssertionFixture as prepareBatteryReport,summarizeNativeAssertionFixture as summarizeBatteryReports,compareNativeAssertionFixture as compareBattery,oracleNativeAssertionFixture as failureOracle,applyNativeAssertionFixture as applyRuntimeReports} from './test-support/native-assertion-unit-fixture.mjs';
import { chromeDeliveryFixture } from './test-support/chrome-delivery-fixture.mjs';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {mkdtempSync,mkdirSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname,join} from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {COLLECTION_ITERABLE_SOURCE as file,COLLECTION_PROOF_MODEL,COLLECTION_PROOF_EVIDENCE,validCollectionResources,guardCollectionScript,consumeCollectionSentinel} from './collection-iteration-proof.mjs';
import {makeDocumentProbe} from './nodes-document-worker.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';




import {provisionalHost,readCohorts,plan} from './battery-plan.mjs';
import {dispatch} from './dispatch.mjs';
import {loadOfficialManifest} from './official-manifest.mjs';
import {WPT_REVISION} from './official-manifest.mjs';
const names=[file,'resources/testharness.js','resources/testharnessreport.js'],hash=x=>createHash('sha256').update(x).digest('hex');
const target='HTMLCollection is iterable via for-of loop.';
test('guard rejects changed shape and only consumes exact WPT failure',()=>{
 assert.throws(()=>guardCollectionScript('other'),/loop shape/);
 const row={name:'__wpt_collection_sentinel__',status:1,message:'assert_equals: collection assertion sentinel expected "__collection_guard__" but got "1"'};
 const rows=[{name:'prior',status:1},row];assert.equal(consumeCollectionSentinel(rows,1),true);assert.deepEqual(rows,[{name:'prior',status:1}]);
 for(const x of [[],[{...row,status:0}],[{...row,message:'wrong'}],[row,row]])assert.equal(consumeCollectionSentinel([...x],0),false);
 assert.equal(validCollectionResources({}),false);
});
test('old reports fail closed; guarded proof remains provisional',()=>{
 const variant='/'+file,row={source:file,url:variant,type:'testharness'},resources={[file]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
 const results=[{name:'pass',status:0},{name:'fail',status:1,message:'existing failure'}], item={file,variant,type:'testharness',outcome:'complete',complete:{status:0},resources,results};
 const make=(engine,r)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},totals:{fail:1},reports:[engine==='chrome'?chromeDeliveryFixture(r):r]});
 const chrome=make('chrome',{...item,browserVersion:'158.0.8127.88',results:results.map(x=>({...x,status:0}))});
 for(const engine of ['npm','browserEnv']){
  const battery=make(engine,item);assert.equal(validWindowHost(engine,item),false);const prepared=prepareBatteryReport(item,engine,row,resources);assert.equal(prepared.outcome,'harness-error');assert.deepEqual(prepared.results,results);assert.equal(compareBattery(battery,chrome).variants[0].outcome,'uncomparable');assert.match(failureOracle(battery,chrome).failures[0].attribution,/evidence-missing/);
  const wanted=new Map(['npm','browserEnv','chrome'].map(e=>[`${e}\0${file}\0${variant}`,resources]));const uncovered=applyRuntimeReports({records:[]},[row],{npm:make('npm',item),browserEnv:make('browserEnv',item),chrome},wanted);assert.equal(uncovered.records.find(x=>x.engine===engine).category,'runtime-unverified');
  const proof={...item,windowHost:COLLECTION_PROOF_EVIDENCE,outputSuppressed:true};assert.equal(validWindowHost(engine,proof),true);assert.equal(provisionalHost(engine,{args:[file]}),'guarded-collection-iteration');const totals=summarizeBatteryReports([row],[prepareBatteryReport(proof,engine,row,resources)],engine);assert.equal(totals.pass,0);assert.equal(totals.fail,0);assert.equal(totals.windowHostPass,1);assert.equal(totals.windowHostFail,1);const compared=compareBattery(make(engine,proof),chrome);assert.equal(compared.variants[0].outcome,'compared');assert.ok(compared.subtests.every(x=>x.outcome==='window-host-needs-confirmation'));assert.equal(failureOracle(make(engine,proof),chrome).failures[0].attribution,'window-host-needs-confirmation');const proofBatteries={npm:make('npm',proof),browserEnv:make('browserEnv',proof),chrome};const provisional=applyRuntimeReports({records:[]},[row],proofBatteries,wanted);assert.equal(provisional.records.find(x=>x.engine===engine).category,'runtime-window-host-needs-confirmation');for(const key of Object.keys(COLLECTION_PROOF_EVIDENCE)){const bad={...COLLECTION_PROOF_EVIDENCE};delete bad[key];assert.equal(validWindowHost(engine,{...proof,windowHost:bad}),false)}
 }
 assert.equal(validWindowHost('chrome',chrome.reports[0]),true);
});
test('npm route catches empty collection and swallowed assertions',{skip:!process.env.WPT_ROOT,timeout:30000},()=>{
 const root=process.env.WPT_ROOT,dir=mkdtempSync(join(tmpdir(),'wpt-collection-npm-')),worker=fileURLToPath(new URL('./worker.mjs',import.meta.url));const resources=Object.fromEntries(names.map(name=>[name,hash(readFileSync(join(root,name)))]));assert.equal(validCollectionResources(resources),true);
 try {const runtime=pathToFileURL(fileURLToPath(new URL('../../src/runtime/index.mjs',import.meta.url))).href;
 for(const [mode,patch] of [
 ['healthy',''],
 ['empty',scopedFaultPreload(file,`const old=Document.prototype.getElementsByTagName;let count=0;Document.prototype.getElementsByTagName=function(s){if(s==='p'&&count++===0)return [];return Reflect.apply(old,this,[s])};`)],
 ['swallow',`import vm from 'node:vm';const old=vm.runInContext;vm.runInContext=function(code,ctx,opts){const value=Reflect.apply(old,this,[code,ctx,opts]);if(opts?.filename==='resources/testharness.js')Reflect.apply(old,this,['assert_equals=()=>{}',ctx]);return value};`],
 ]){const preload=join(dir,mode+'.mjs');writeFileSync(preload,patch);const run=spawnSync(process.execPath,['--import',preload,worker,root,file,JSON.stringify(resources)],{encoding:'utf8',timeout:8000});assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout);if(mode==='healthy'){assert.equal(result.complete.status,0);assert.equal(result.windowHost.model,COLLECTION_PROOF_MODEL);assert.equal(result.results.length,6);}else if(mode==='empty'){assert.equal(result.complete.status,0);const row=result.results.find(x=>x.name===target);assert.equal(row.status,1);assert.match(row.message,/collection iteration count guard/);}else{assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'HTMLCollection assertion sentinel failed');assert.equal(result.results.length,6);}}
 }finally{rmSync(dir,{recursive:true,force:true})}
});
test('native real harness catches empty collection and swallowed assertions',{skip:!process.env.WPT_ROOT || !process.env.WPT_NATIVE_DOCUMENT_PROBE,timeout:30000},()=>{
 const root=process.env.WPT_ROOT,html=readFileSync(join(root,file),'utf8'),harness=readFileSync(join(root,names[1]),'utf8'),dir=mkdtempSync(join(tmpdir(),'wpt-collection-native-'));const scripts=[...html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)].filter(x=>!x[1].includes('src')).map(x=>guardCollectionScript(x[2]));assert.equal(scripts.length,1);
 try {const doc=join(dir,'fixture.html');writeFileSync(doc,html);for(const [mode,patch] of [ ['healthy',''], ['empty',`{const old=document.getElementsByTagName.bind(document);let count=0;document.getElementsByTagName=function(s){if(s==='p'&&count++===0)return [];return old(s)}}`], ['swallow','assert_equals=()=>{};'] ]){const probe=join(dir,mode+'.js');writeFileSync(probe,makeDocumentProbe([harness,patch,...scripts],false,0,false,false,false,false,false,false,false,true));const run=spawnSync(process.env.WPT_NATIVE_DOCUMENT_PROBE,[probe,doc],{encoding:'utf8',timeout:8000});assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout);const observed=result.outcome==='harness-error'?result.partialResults:result.results;if(result.outcome==='harness-error')assert.deepEqual(result.results,[]);if(mode==='healthy'){assert.equal(result.complete.status,0);assert.equal(observed.length,6);}else if(mode==='empty'){assert.equal(result.complete.status,0);const row=observed.find(x=>x.name===target);assert.equal(row.status,1);assert.match(row.message,/collection iteration count guard/);}else{assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'HTMLCollection assertion sentinel failed');assert.equal(observed.length,6);}}
 }finally{rmSync(dir,{recursive:true,force:true})}
});
test('both workers reject changed fixture or harness',{skip:!process.env.WPT_ROOT,timeout:15000},()=>{
 const root=mkdtempSync(join(tmpdir(),'wpt-collection-pin-')),original={};try {for(const name of names){const bytes=readFileSync(join(process.env.WPT_ROOT,name));original[name]=bytes;mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),bytes)}for(const name of names){writeFileSync(join(root,name),Buffer.concat([original[name],Buffer.from(' ')]));const resources=Object.fromEntries(names.map(n=>[n,hash(readFileSync(join(root,n)))]));for(const [worker,args] of [['worker.mjs',[root,file,JSON.stringify(resources)]],['browser-env-document.mjs',[root,file,'/unused',JSON.stringify(resources)]]]){const run=spawnSync(process.execPath,[fileURLToPath(new URL('./'+worker,import.meta.url)),...args],{encoding:'utf8',timeout:5000});assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout);assert.equal(result.outcome,'unsupported');assert.deepEqual(result.results,[])}writeFileSync(join(root,name),original[name]);}}finally{rmSync(root,{recursive:true,force:true})}
});

test('actual browser document worker emits proof only on exact successful route',{skip:!process.env.WPT_ROOT || !process.env.WPT_NATIVE_DOCUMENT_PROBE,timeout:15000},()=>{
 const resources=Object.fromEntries(names.map(name=>[name,hash(readFileSync(join(process.env.WPT_ROOT,name)))]));
 const run=spawnSync(process.execPath,[fileURLToPath(new URL('./browser-env-document.mjs',import.meta.url)),process.env.WPT_ROOT,file,process.env.WPT_NATIVE_DOCUMENT_PROBE,JSON.stringify(resources)],{encoding:'utf8',timeout:12000});
 assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout);assert.equal(result.complete.status,0);assert.equal(result.results.length,6);assert.deepEqual(result.windowHost,COLLECTION_PROOF_EVIDENCE);assert.equal(result.outputSuppressed,true);
});

test('planner routes exact fixture for both local engines and Chrome',{skip:!process.env.WPT_ROOT},async()=>{
 const rows=plan(loadOfficialManifest(new URL('./official-dom-manifest.json',import.meta.url).pathname,process.env.WPT_ROOT),await readCohorts(new URL('./cohorts',import.meta.url).pathname));const row=rows.find(x=>x.source===file&&x.url==='/'+file);assert.ok(row);assert.deepEqual(row.support,{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'});const tools={chrome:'configured',playwright:'configured',probe:'configured',documentProbe:'configured'};for(const engine of ['npm','browserEnv']){const route=dispatch(row,engine,tools);assert.ok(route);assert.equal(provisionalHost(engine,route),'guarded-collection-iteration')}assert.ok(dispatch(row,'chrome',tools));
});

test('actual browser worker reports the guarded empty-loop failure',{skip:!process.env.WPT_ROOT || !process.env.WPT_NATIVE_DOCUMENT_PROBE,timeout:15000},()=>{
 const dir=mkdtempSync(join(tmpdir(),'wpt-collection-route-'));
 try {
  const wrapper=join(dir,'probe.cjs'), real=process.env.WPT_NATIVE_DOCUMENT_PROBE;
  const patch=`{const old=document.getElementsByTagName.bind(document);let count=0;document.getElementsByTagName=function(s){if(s==='p'&&count++===0)return [];return old(s)}}`;
  writeFileSync(wrapper,`#!/usr/bin/env node\nconst fs=require('node:fs'),cp=require('node:child_process');const [probe,doc]=process.argv.slice(2);let source=fs.readFileSync(probe,'utf8');const needle='    const scripts=';if(source.split(needle).length!==2)process.exit(91);source=source.replace(needle,${JSON.stringify(patch)}+'\\n'+needle);fs.writeFileSync(probe,source);const r=cp.spawnSync(${JSON.stringify(real)},[probe,doc],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??92);`,{mode:0o755});
  const resources=Object.fromEntries(names.map(name=>[name,hash(readFileSync(join(process.env.WPT_ROOT,name)))]));
  const run=spawnSync(process.execPath,[fileURLToPath(new URL('./browser-env-document.mjs',import.meta.url)),process.env.WPT_ROOT,file,wrapper,JSON.stringify(resources)],{encoding:'utf8',timeout:12000});
  assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout),row=result.results.find(x=>x.name===target);assert.equal(row.status,1);assert.match(row.message,/collection iteration count guard/);assert.deepEqual(result.windowHost,COLLECTION_PROOF_EVIDENCE);assert.equal(result.outputSuppressed,true);
 } finally {rmSync(dir,{recursive:true,force:true})}
});
