import {nativeClassicReceipt} from './test-support/native-classic-receipt.mjs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { gunzipSync } from 'node:zlib';
import { nativeClassicPlan, runClassicProbe } from './ranges-classic-worker.mjs';
import { validClassicEvidence } from './cohorts/range-classic.mjs';
const root=process.env.WPT_CHECKOUT, probe=process.env.WPT_CLASSIC_PROBE;
const files=['Range-set.html','Range-compareBoundaryPoints.html','Range-isPointInRange.html','Range-comparePoint.html','Range-intersectsNode.html'].map(x=>`dom/ranges/${x}`);
const base=new URL('../../docs/evidence/dom-conformance-v0.8.11/range-classic-url-opener/',import.meta.url),hash=bytes=>createHash('sha256').update(bytes).digest('hex');
function evidence(){const source=readFileSync(new URL('chrome-control.cjs',base),'utf8'),bytes=readFileSync(new URL('chrome-158.json',base)),o=JSON.parse(bytes);assert.equal(hash(source),'914431a0b8bfb2aab653063ac8a00169d0c3069bd4b6fc5b0cee8ef02aa008e1');assert.equal(hash(bytes),'1c62a7c1e5eb97c1ca1a21bf6ee056992b401bcf1555a6854b661281e7c8c0c7');assert.equal(o.sourceSha256,hash(source));assert.equal(o.chromeSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');assert.equal(o.resources['/dom/ranges/Range-set.html'],'be7f731024702b653db2f7ff91a580a89560279c2b5162b96e574af6baf9b6de');const control=source.match(/const control=`([\s\S]*?)`;/)?.[1];assert.ok(control);return {control:control.replace("throw Error('control stops fixture');",''),result:o.result};}

test('Range URL and opener Chrome evidence is pinned',()=>{const {result}=evidence();assert.equal(result.before[0],'http://wpt.test/dom/ranges/Range-set.html');assert.equal(result.before[8],true);assert.equal(result.changed[0],'http://wpt.test/dom/ranges/Range-set.html?changed=1#h');assert.equal(result.withBase[1],'http://wpt.test/dom/base/');assert.deepEqual(result.opener,[["get opener","set opener",true,true,"TypeError"],[true,false,false,true,true,true],[true,false,false,true,true,true]]);});

test('five real Range workers match Chrome URL, history, base, clone and opener controls', {skip:!root||!probe},()=>{const {control,result}=evidence();for(const file of files){const name=file.split('/').pop(),expected=JSON.parse(JSON.stringify(result).replaceAll('Range-set.html',name));const plan=nativeClassicPlan(root,file);plan.scripts[plan.scripts.length-1]=control.replaceAll('Range-set.html',name)+`test(()=>{},JSON.stringify(__proof));`;const data=runClassicProbe(plan,probe);assert.equal(data.complete?.status,0,file);assert.equal(data.classicHost.parserTail,'staged-range-origin-v4');assert.equal(data.classicHost.origin,'http://wpt.test/'+file);assert.equal(data.results.length,1);assert.deepEqual(JSON.parse(data.results[0].name),expected,file);}});

test('Range origin drift and descriptor changes fail closed', {skip:!root||!probe},()=>{for(const inject of [`history.replaceState(null,'','?drift=1')`,`window.opener=window`,`const b=document.createElement('base');b.href='../other/';document.head.append(b)`,`Object.defineProperty(Document.prototype,'URL',{configurable:true,get(){throw Error('guest getter')}})`]){const plan=nativeClassicPlan(root,files[0]);plan.scripts[plan.scripts.length-1]=`test(()=>{},'before');${inject};`;const data=runClassicProbe(plan,probe);assert.equal(data.outcome,'harness-error',inject);assert.equal(data.reason,'fixture origin changed',inject);assert.deepEqual(data.results,[]);assert.equal(data.complete,null);assert.equal(data.classicHost.parserTail,undefined);}});

test('Range completion callbacks and queued tasks cannot change origin proof', {skip:!root||!probe},()=>{
 for(const schedule of ['add_completion_callback','setTimeout'])for(const change of [`history.replaceState(null,'','?late=1')`,`window.opener=window`]){
  const plan=nativeClassicPlan(root,files[0]);
  plan.scripts[plan.scripts.length-1]=`test(()=>{},'before');${schedule}(()=>{${change}});`;
  const data=runClassicProbe(plan,probe);
  assert.equal(data.outcome,'harness-error',`${schedule}: ${change}`);assert.equal(data.reason,'fixture origin changed');
  assert.deepEqual(data.results,[]);assert.equal(data.complete,null);assert.equal(data.classicHost.parserTail,undefined);
  assert.deepEqual(data.partialResults.map(({name})=>name),['before']);
 }
});

test('Range completion cannot retire parser lifecycle proof', {skip:!root||!probe},()=>{
 const plan=nativeClassicPlan(root,files[0]);
 plan.scripts[plan.scripts.length-1]=`test(()=>{},'before');add_completion_callback(()=>document.open());`;
 const data=runClassicProbe(plan,probe);
 assert.equal(data.outcome,'harness-error');assert.equal(data.reason,'host parser lifecycle retired');
 assert.deepEqual(data.results,[]);assert.equal(data.complete,null);assert.equal(data.classicHost.parserTail,undefined);
 assert.deepEqual(data.partialResults.map(({name})=>name),['before']);
});

test('Range completion cannot remove the parser body', {skip:!root||!probe},()=>{
 const plan=nativeClassicPlan(root,files[0]);
 plan.scripts[plan.scripts.length-1]=`test(()=>{},'before');add_completion_callback(()=>document.body.remove());`;
 const data=runClassicProbe(plan,probe);
 assert.equal(data.outcome,'harness-error');assert.equal(data.reason,'host parser lifecycle body changed');
 assert.deepEqual(data.results,[]);assert.equal(data.complete,null);assert.equal(data.classicHost.parserTail,undefined);
 assert.deepEqual(data.partialResults.map(({name})=>name),['before']);
});

test('old, missing and wrong Range origin evidence is rejected',()=>{for(const file of files){const model='preparsed-document-output-suppressed';for(const parserTail of ['one-lf-after-final-script-v1','staged-range-scripts-v2','staged-range-lifecycle-v3'])assert.equal(validClassicEvidence({model,parserTail},file,'browserEnv'),false);assert.equal(validClassicEvidence({model,parserTail:'staged-range-origin-v4'},file,'browserEnv'),false);assert.equal(validClassicEvidence({model,parserTail:'staged-range-origin-v4',origin:'http://wpt.test/wrong'},file,'browserEnv'),false);for(const other of files)if(other!==file)assert.equal(validClassicEvidence({model,parserTail:'staged-range-origin-v4',origin:'http://wpt.test/'+other},file,'browserEnv'),false);assert.equal(validClassicEvidence(nativeClassicReceipt({parserTail:'staged-range-origin-v4',origin:'http://wpt.test/'+file}),file,'browserEnv'),true)}});

test('v3 probe and missing or forged origin proofs fail closed', {skip:!root||!probe},()=>{const dir=mkdtempSync(join(tmpdir(),'range-origin-proof-'));try{for(const mode of ['v3','missing','wrong']){const wrapper=join(dir,mode+'.cjs'),body=mode==='v3'?`const args=[...process.argv.slice(2,4),'--stage-range-lifecycle'];`:`const args=process.argv.slice(2);`;const alter=mode==='v3'?'':`const x=JSON.parse(out);${mode==='missing'?'delete x.classicOrigin;':"x.classicOrigin='http://wpt.test/wrong';"}out=JSON.stringify(x);`;writeFileSync(wrapper,`#!/usr/bin/env node\nconst {spawnSync}=require('node:child_process');${body}const r=spawnSync(${JSON.stringify(probe)},args,{encoding:'utf8'});let out=r.stdout;${alter}process.stdout.write(out);process.stderr.write(r.stderr);process.exit(r.status??1);`,{mode:0o755});const plan=nativeClassicPlan(root,files[0]);plan.scripts[plan.scripts.length-1]=`test(()=>{},'plain');`;const data=runClassicProbe(plan,wrapper);assert.equal(data.outcome,'harness-error',mode);assert.equal(data.reason,'missing deferred-tail proof',mode);assert.deepEqual(data.results,[]);assert.equal(data.complete,null);}}finally{rmSync(dir,{recursive:true,force:true})}});

test('failed native URL and Window setup cannot emit proof', {skip:!root||!probe},()=>{const dir=mkdtempSync(join(tmpdir(),'range-origin-fail-'));try{for(const fault of ['seed','window']){const wrapper=join(dir,fault+'.cjs');writeFileSync(wrapper,`#!/usr/bin/env node\nconst {spawnSync}=require('node:child_process');const r=spawnSync(${JSON.stringify(probe)},process.argv.slice(2),{encoding:'utf8',env:{...process.env,TURBO_DOM_WPT_TEST_ORIGIN_FAULT:${JSON.stringify(fault)}}});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??1);`,{mode:0o755});const plan=nativeClassicPlan(root,files[0]);plan.scripts[plan.scripts.length-1]=`test(()=>{},'not reached');`;const data=runClassicProbe(plan,wrapper);assert.equal(data.outcome,'harness-error',fault);assert.match(data.reason,/fixture origin setup failed/);assert.deepEqual(data.results,[]);assert.equal(data.complete,null);assert.equal(data.classicHost,undefined);}}finally{rmSync(dir,{recursive:true,force:true})}});


test('saved Range origin runs match frozen Chrome rows and resources',()=>{
 const packed=readFileSync(new URL('five-runs.json.gz',base));assert.equal(hash(packed),'79ecb835a8855848b329980f6e673d49e019f344e572fba2ebb009c5fff9318c');
 const saved=JSON.parse(gunzipSync(packed));assert.equal(saved.probeSha256,'217b3b53872bd874da90f7c98485bd001cb89874744ff978b352cbbc4469a4de');
 const bytes=gunzipSync(readFileSync(new URL('../../docs/evidence/dom-conformance-v0.8.11/rerun-wpt-9a5b1cb47/chrome-report.json.gz',import.meta.url)));assert.equal(hash(bytes),saved.chromeReportSha256);assert.equal(hash(bytes),'c0278890b418c29c240b321934a00aeee1e020bc63a244bb2c08755e7e7cb4aa');
 const chrome=JSON.parse(bytes);assert.equal(Object.keys(saved.reports).length,5);let count=0;
 for(const file of files){const a=saved.reports[file.split('/').pop()],b=chrome.reports.find(row=>row.file===file);assert.ok(a&&b,file);assert.equal(a.file,file);assert.equal(a.complete.status,0);assert.equal(a.classicHost.parserTail,'staged-range-origin-v4');assert.equal(a.classicHost.origin,'http://wpt.test/'+file);assert.deepEqual(a.resources,b.resources);assert.equal(a.results.length,b.results.length);for(let i=0;i<a.results.length;i++){assert.equal(a.results[i].name,b.results[i].name);assert.equal(a.results[i].status,b.results[i].status);assert.equal(a.results[i].status,0)}count+=a.results.length;}assert.equal(count,33902);
});
