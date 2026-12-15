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
const base=new URL('../../docs/evidence/dom-conformance-v0.8.11/range-classic-lifecycle/',import.meta.url),hash=bytes=>createHash('sha256').update(bytes).digest('hex');
function oracle(){const source=readFileSync(new URL('chrome-control.cjs',base)),bytes=readFileSync(new URL('chrome-158.json',base)),o=JSON.parse(bytes);assert.equal(hash(source),'43b339e49d5d1de61a4db2a1f385c9633dec95c660fc0c4d0aca8a53aa3fdd83');assert.equal(hash(bytes),'4740b6fb87538082a330e18de37600cf811f0eda03c7df82e665919e6d95546b');assert.equal(o.sourceSha256,hash(source));assert.equal(o.chromeSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');assert.equal(o.resources['/dom/ranges/Range-set.html'],'be7f731024702b653db2f7ff91a580a89560279c2b5162b96e574af6baf9b6de');return {first:o.result.first[0],common:o.result.common[0],last:o.result.last[0],events:o.result.events};}
const first=`if('__wptTestTerminate' in globalThis)throw Error('test hook leaked');globalThis.__proof={first:document.readyState,events:[]};for(const type of ['readystatechange','DOMContentLoaded'])document.addEventListener(type,e=>{__proof.events.push([type,document.readyState,e.isTrusted,e.target===document,e.bubbles]);Promise.resolve().then(()=>__proof.events.push(['micro',type,document.readyState]))});addEventListener('load',e=>{__proof.events.push(['load',document.readyState,e.isTrusted,e.target===window,e.target===document,e.currentTarget===window,e.bubbles]);Promise.resolve().then(()=>__proof.events.push(['micro','load',document.readyState]))});`;
const common=`__proof.common=document.readyState;`;
const last=`__proof.last=document.readyState;addEventListener('load',()=>Promise.resolve().then(()=>test(()=>{},JSON.stringify(__proof))));`;

test('Range lifecycle Chrome evidence is pinned',()=>{const o=oracle();assert.deepEqual([o.first,o.common,o.last],['loading','loading','loading']);assert.equal(o.events.length,8);const src=readFileSync(new URL('native-control.mjs',base)),bytes=readFileSync(new URL('native-result.json',base)),native=JSON.parse(bytes);assert.equal(hash(src),'932d8f41a942eead36f1bee843590a0d818dc8b2a7b2ddcef64e2263bcfeb3ff');assert.equal(hash(bytes),'1588cd5905ee3742cb967f5fee0f286101d484e655677d434ff8977c5480d124');assert.equal(native.sourceSha256,hash(src));assert.deepEqual(native.old.boundaries,['complete','complete','complete']);assert.deepEqual(native.candidate.boundaries,[o.first,o.common,o.last]);assert.deepEqual(native.old.resources,native.candidate.resources);});
test('five real Range workers match readiness, trusted event targets and checkpoints', {skip:!root||!probe},()=>{const expected=oracle();for(const file of files){const plan=nativeClassicPlan(root,file);plan.scripts[0]=first+'\n'+plan.scripts[0];plan.scripts[1]=common+'\n'+plan.scripts[1];plan.scripts[plan.scripts.length-1]=last;const result=runClassicProbe(plan,probe);assert.equal(result.complete?.status,0,file);assert.equal(result.classicHost.parserTail,'staged-range-origin-v4');assert.equal(result.classicHost.origin,'http://wpt.test/'+file);assert.equal(result.results.length,1);assert.deepEqual(JSON.parse(result.results[0].name),expected,file);}});

test('Range lifecycle rejects reentry, changed body, readiness overrides and handler errors', {skip:!root||!probe},()=>{
 for(const [inject,reason] of [
  [`document.addEventListener('readystatechange',()=>document.open(),{once:true})`,'host parser lifecycle retired'],
  [`document.addEventListener('readystatechange',()=>document.body.remove(),{once:true})`,'host parser lifecycle body changed'],
  [`document.addEventListener('readystatechange',()=>Object.defineProperty(document,'readyState',{configurable:true,value:'complete'}),{once:true})`,'host parser lifecycle retired'],
  [`document.addEventListener('readystatechange',()=>Object.defineProperty(Document.prototype,'readyState',{configurable:true,value:'complete'}),{once:true})`,'host parser lifecycle retired'],
  [`document.addEventListener('readystatechange',()=>{throw Error('handler')},{once:true})`,'host parser lifecycle event failed'],
 ]){const plan=nativeClassicPlan(root,files[0]);plan.scripts[plan.scripts.length-1]=`test(()=>{},'before');${inject};`;const result=runClassicProbe(plan,probe);assert.equal(result.outcome,'harness-error',inject);assert.equal(result.reason,reason,inject);assert.deepEqual(result.results,[]);assert.equal(result.complete,null);assert.equal(result.classicHost.parserTail,undefined);}
});

test('v1 and v2 Range evidence cannot claim v3 lifecycle',()=>{for(const file of files)for(const model of ['one-lf-after-final-script-v1','staged-range-scripts-v2','staged-range-lifecycle-v3'])assert.equal(validClassicEvidence({model:'preparsed-document-output-suppressed',parserTail:model},file,'browserEnv'),false)});

test('v2 classic probe cannot supply v3 lifecycle proof', {skip:!root||!probe},()=>{const dir=mkdtempSync(join(tmpdir(),'v2-range-probe-'));try{const wrapper=join(dir,'v2.cjs');writeFileSync(wrapper,`#!/usr/bin/env node\nconst {spawnSync}=require('node:child_process');const r=spawnSync(${JSON.stringify(probe)},[...process.argv.slice(2,4),'--stage-range-scripts'],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??1);`,{mode:0o755});const plan=nativeClassicPlan(root,files[0]);plan.scripts[plan.scripts.length-1]=`test(()=>{},'plain');`;const result=runClassicProbe(plan,wrapper);assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'missing deferred-tail proof');assert.deepEqual(result.results,[]);assert.equal(result.complete,null);}finally{rmSync(dir,{recursive:true,force:true})}});

test('direct lifecycle handler termination emits no proof', {skip:!root||!probe},()=>{const dir=mkdtempSync(join(tmpdir(),'range-life-terminate-'));try{const wrapper=join(dir,'terminate.cjs');writeFileSync(wrapper,`#!/usr/bin/env node\nconst {spawnSync}=require('node:child_process');const r=spawnSync(${JSON.stringify(probe)},process.argv.slice(2),{encoding:'utf8',env:{...process.env,TURBO_DOM_WPT_TEST_TERMINATE_LIFECYCLE:'1'}});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??1);`,{mode:0o755});const plan=nativeClassicPlan(root,files[0]);plan.scripts[plan.scripts.length-1]=`document.addEventListener('readystatechange',()=>__wptTestTerminate(),{once:true});`;const result=runClassicProbe(plan,wrapper);assert.equal(result.outcome,'harness-error');assert.deepEqual(result.results,[]);assert.equal(result.complete,null);assert.equal(result.classicHost,undefined);assert.match(result.reason,/execution terminated/);}finally{rmSync(dir,{recursive:true,force:true})}});

test('missing event records and invalid targets cannot emit lifecycle proof', {skip:!root||!probe},()=>{
 const dir=mkdtempSync(join(tmpdir(),'range-life-dispatch-'));
 try {for(const fault of ['record','target']){const wrapper=join(dir,fault+'.cjs');writeFileSync(wrapper,`#!/usr/bin/env node\nconst {spawnSync}=require('node:child_process');const r=spawnSync(${JSON.stringify(probe)},process.argv.slice(2),{encoding:'utf8',env:{...process.env,TURBO_DOM_WPT_TEST_LIFECYCLE_FAULT:${JSON.stringify(fault)}}});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??1);`,{mode:0o755});const plan=nativeClassicPlan(root,files[0]);plan.scripts[plan.scripts.length-1]=`test(()=>{},'before');`;const result=runClassicProbe(plan,wrapper);assert.equal(result.outcome,'harness-error',fault);assert.equal(result.reason,'host parser lifecycle event failed',fault);assert.deepEqual(result.results,[]);assert.equal(result.complete,null);assert.equal(result.classicHost.parserTail,undefined);assert.deepEqual(result.partialResults.map(({name})=>name),['before']);}}
 finally{rmSync(dir,{recursive:true,force:true})}
});


test('saved lifecycle Range runs match frozen Chrome rows and resources',()=>{
 const packed=readFileSync(new URL('five-runs.json.gz',base));assert.equal(hash(packed),'873b0827a14eb7b35024051d5d58cf7e077e5b7bd8aa05fc3e4c36c1cbc679d0');
 const saved=JSON.parse(gunzipSync(packed));assert.equal(saved.candidateBinarySha256,'3d6b09aac300cd9b6e06ab92070845deb46823c1c633a4b2ab2c19a13e929e2d');
 const bytes=gunzipSync(readFileSync(new URL('../../docs/evidence/dom-conformance-v0.8.11/rerun-wpt-9a5b1cb47/chrome-report.json.gz',import.meta.url)));assert.equal(hash(bytes),'c0278890b418c29c240b321934a00aeee1e020bc63a244bb2c08755e7e7cb4aa');
 const chrome=JSON.parse(bytes);assert.equal(saved.reports.length,5);let count=0;
 for(const file of files){const a=saved.reports.find(row=>row.file===file),b=chrome.reports.find(row=>row.file===file);assert.ok(a&&b,file);assert.equal(a.complete.status,0);assert.equal(a.classicHost.parserTail,'staged-range-lifecycle-v3');assert.deepEqual(a.resources,b.resources);assert.equal(a.results.length,b.results.length);for(let i=0;i<a.results.length;i++){assert.equal(a.results[i].name,b.results[i].name);assert.equal(a.results[i].status,b.results[i].status);assert.equal(a.results[i].status,0)}count+=a.results.length;}assert.equal(count,33902);
});
