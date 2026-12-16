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
const base=new URL('./fixtures/historical/range-classic-parser-stages/',import.meta.url);
const hash=bytes=>createHash('sha256').update(bytes).digest('hex');
const snap=`Array.from(document.body.childNodes,n=>[n.nodeName,n.nodeType===3?n.data:null])`;
const first=`globalThis.__proof={first:${snap},events:[]};new MutationObserver(rs=>__proof.events.push(['mutation',rs.flatMap(r=>Array.from(r.addedNodes,n=>n.nodeName))])).observe(document.body,{childList:true});Promise.resolve().then(()=>__proof.events.push(['promise']));`;
const common=`__proof.common=${snap};__proof.commonEvents=JSON.parse(JSON.stringify(__proof.events));`;
const last=`__proof.last=${snap};__proof.lastEvents=JSON.parse(JSON.stringify(__proof.events));addEventListener('load',()=>{__proof.events.push(['load']);__proof.after=${snap};test(()=>{},JSON.stringify(__proof))});`;
function oracle(){const source=readFileSync(new URL('chrome-control.cjs',base)),bytes=readFileSync(new URL('chrome-158.json',base)),o=JSON.parse(bytes);assert.equal(hash(source),'448923530a61799709e91d82725dfb36a3632da663218958e9c10f4a070aa729');assert.equal(hash(bytes),'071a41fc896d1448fd90202704b38cee6e5c8f080e0e2d20eb190f88042aae62');assert.equal(o.sourceSha256,hash(source));assert.equal(o.chromeSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');assert.equal(o.resources['/dom/ranges/Range-set.html'],'be7f731024702b653db2f7ff91a580a89560279c2b5162b96e574af6baf9b6de');return o.result;}

test('Range stage Chrome evidence is pinned',()=>{const result=oracle();assert.deepEqual([result.first.length,result.common.length,result.last.length,result.after.length],[3,7,10,11]);assert.deepEqual(result.events,[['promise'],['mutation',['#text','SCRIPT']],['mutation',['#text','SCRIPT']],['mutation',['DIV']],['mutation',['#text','SCRIPT']],['mutation',['#text']],['load']]);const src=readFileSync(new URL('native-control.mjs',base)),bytes=readFileSync(new URL('native-result.json',base)),native=JSON.parse(bytes);assert.equal(hash(src),'82f54f26ea33ff72d6e4ea371d59b221cfe86a85be000662b7efcc7ddf04f675');assert.equal(hash(bytes),'6e49f707f1dbdc71ca88fd67ba6721ca1927c2670f6ee420d257aac2a560ea3b');assert.equal(native.sourceSha256,hash(src));assert.deepEqual(native.old.boundaries.map(x=>x.length),[9,9]);assert.deepEqual(native.candidate.boundaries,[result.first,result.common]);assert.deepEqual(native.old.resources,native.candidate.resources);});

test('five real Range workers match each staged boundary and checkpoint', {skip:!root||!probe},()=>{const expected=oracle();for(const file of files){const plan=nativeClassicPlan(root,file);plan.scripts[0]=first+'\n'+plan.scripts[0];plan.scripts[1]=common+'\n'+plan.scripts[1];plan.scripts[plan.scripts.length-1]=last;const result=runClassicProbe(plan,probe);assert.equal(result.complete?.status,0,file);assert.equal(result.classicHost.parserTail,'staged-range-origin-v4');assert.equal(result.classicHost.origin,'http://wpt.test/'+file);assert.equal(result.results.length,1);assert.deepEqual(JSON.parse(result.results[0].name),expected,file);}});

test('staged Range insertion fails closed on drift at every boundary', {skip:!root||!probe},()=>{
 for(const [index,inject] of [[0,`document.body.appendChild(document.createTextNode('early'));`],[1,`document.body.lastChild.remove();`],[2,`document.body.lastChild.remove();`]]){const plan=nativeClassicPlan(root,files[0]);plan.scripts[index]+='\n'+inject;const result=runClassicProbe(plan,probe);assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'staged Range insertion failed');assert.deepEqual(result.results,[]);assert.equal(result.complete,null);assert.equal(result.classicHost.parserTail,undefined);}
 for(const mutate of [html=>html.replace('<div id=log></div>','<div id=log></div>extra'),html=>html.replace('<script src=../common.js></script>','')]){const plan=nativeClassicPlan(root,files[0]);plan.html=mutate(plan.html);const result=runClassicProbe(plan,probe);assert.equal(result.outcome,'harness-error');assert.deepEqual(result.results,[]);assert.equal(result.complete,null);}
});

test('v1 and v2 proof is rejected for all five selected fixtures',()=>{for(const file of files){assert.equal(validClassicEvidence({model:'preparsed-document-output-suppressed',parserTail:'one-lf-after-final-script-v1'},file,'browserEnv'),false);assert.equal(validClassicEvidence({model:'preparsed-document-output-suppressed',parserTail:'staged-range-scripts-v2'},file,'browserEnv'),false);assert.equal(validClassicEvidence({model:'preparsed-document-output-suppressed',parserTail:'staged-range-lifecycle-v3'},file,'browserEnv'),false);assert.equal(validClassicEvidence(nativeClassicReceipt({parserTail:'staged-range-origin-v4',origin:'http://wpt.test/'+file}),file,'browserEnv'),true)}});

test('a v1 classic probe cannot supply v2 stage proof', {skip:!root||!probe},()=>{const dir=mkdtempSync(join(tmpdir(),'v1-range-probe-'));try{const wrapper=join(dir,'v1.cjs');writeFileSync(wrapper,`#!/usr/bin/env node\nconst {spawnSync}=require('node:child_process');const r=spawnSync(${JSON.stringify(probe)},[...process.argv.slice(2,4),'--defer-final-lf'],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??1);`,{mode:0o755});const plan=nativeClassicPlan(root,files[0]);plan.scripts[plan.scripts.length-1]=`test(()=>{},'plain');`;const result=runClassicProbe(plan,wrapper);assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'missing deferred-tail proof');assert.deepEqual(result.results,[]);assert.equal(result.complete,null);}finally{rmSync(dir,{recursive:true,force:true})}});

test('direct termination at a staged checkpoint never emits proof', {skip:!root||!probe},()=>{const dir=mkdtempSync(join(tmpdir(),'range-stage-terminate-'));try{const wrapper=join(dir,'terminate.cjs');writeFileSync(wrapper,`#!/usr/bin/env node\nconst {spawnSync}=require('node:child_process');const r=spawnSync(${JSON.stringify(probe)},process.argv.slice(2),{encoding:'utf8',env:{...process.env,TURBO_DOM_WPT_TEST_TERMINATE_STAGE:'1'}});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??1);`,{mode:0o755});const plan=nativeClassicPlan(root,files[0]);const result=runClassicProbe(plan,wrapper);assert.equal(result.outcome,'harness-error');assert.deepEqual(result.results,[]);assert.equal(result.complete,null);assert.equal(result.classicHost,undefined);assert.match(result.reason,/execution terminated/);}finally{rmSync(dir,{recursive:true,force:true})}});


test('saved staged Range runs match frozen Chrome rows and resources',()=>{
 const packed=readFileSync(new URL('five-runs.json.gz',base));assert.equal(hash(packed),'a5b416d39dbcceacee1f94031e333d95a10066813a8e2ea631ba89ea31b29a76');
 const saved=JSON.parse(gunzipSync(packed));assert.equal(saved.candidateBinarySha256,'ab1ac7f87cef0060131b219990eb73663ce898b72db14b8b890bcadb7689a447');
 const bytes=gunzipSync(readFileSync(new URL('./fixtures/historical/rerun-wpt-9a5b1cb47/chrome-report.json.gz',import.meta.url)));assert.equal(hash(bytes),'c0278890b418c29c240b321934a00aeee1e020bc63a244bb2c08755e7e7cb4aa');
 const chrome=JSON.parse(bytes);assert.equal(saved.reports.length,5);let count=0;
 for(const file of files){const a=saved.reports.find(row=>row.file===file),b=chrome.reports.find(row=>row.file===file);assert.ok(a&&b,file);assert.equal(a.complete.status,0);assert.equal(a.classicHost.parserTail,'staged-range-scripts-v2');assert.deepEqual(a.resources,b.resources);assert.equal(a.results.length,b.results.length);for(let i=0;i<a.results.length;i++){assert.equal(a.results[i].name,b.results[i].name);assert.equal(a.results[i].status,b.results[i].status);assert.equal(a.results[i].status,0)}count+=a.results.length;}assert.equal(count,33902);
});
