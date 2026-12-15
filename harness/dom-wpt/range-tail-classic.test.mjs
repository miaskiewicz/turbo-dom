import {nativeClassicReceipt} from './test-support/native-classic-receipt.mjs';
import { chromeDeliveryFixture } from './test-support/chrome-delivery-fixture.mjs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { gunzipSync } from 'node:zlib';
import { nativeClassicPlan, runClassicProbe } from './ranges-classic-worker.mjs';
import { validClassicEvidence } from './cohorts/range-classic.mjs';
import { prepareBatteryReport } from './battery-run.mjs';
import { compareBattery } from './battery-compare.mjs';
import { failureOracle } from './failure-oracle.mjs';
import { applyRuntimeReports } from './uncovered-report.mjs';
import { WPT_REVISION } from './official-manifest.mjs';

const root=process.env.WPT_CHECKOUT, probe=process.env.WPT_CLASSIC_PROBE;
const files=['Range-set.html','Range-compareBoundaryPoints.html','Range-isPointInRange.html','Range-comparePoint.html','Range-intersectsNode.html'].map(x=>`dom/ranges/${x}`);
const hash=bytes=>createHash('sha256').update(bytes).digest('hex');
const base=new URL('../../docs/evidence/dom-conformance-v0.8.11/range-classic-parser-tail/',import.meta.url);
const control=`test(()=>assert_equals(document.body.childNodes.length,10),'before tail');
globalThis.tailEvents=[];new MutationObserver(()=>tailEvents.push('mutation')).observe(document.body,{childList:true});
Promise.resolve().then(()=>tailEvents.push('promise'));
addEventListener('load',()=>{tailEvents.push('load');test(()=>{assert_equals(document.body.childNodes.length,11);assert_equals(document.body.lastChild.nodeName,'#text');assert_equals(document.body.lastChild.data,'\\n');assert_array_equals(tailEvents,['promise','mutation','load'])},'after tail')});`;

test('range parser-tail Chrome control is pinned',()=>{
 const source=readFileSync(new URL('chrome-control.cjs',base)),json=readFileSync(new URL('chrome-158.json',base)),oracle=JSON.parse(json);
 assert.equal(hash(source),'4caf4b2f1c90aade902b4dad3c19238753ee8fdb7c78aa95757d028ff48b1749');
 assert.equal(hash(json),'3fb8dfde6c15fc1a98b7a1e961ffe0e920dd50498c3d7d03324966dd466c7f4f');
 assert.equal(oracle.sourceSha256,hash(source));
 assert.equal(oracle.chromeSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
 assert.equal(oracle.resources['/dom/ranges/Range-set.html'],'be7f731024702b653db2f7ff91a580a89560279c2b5162b96e574af6baf9b6de');
 assert.deepEqual(oracle.result,{before:[10,'SCRIPT'],events:['promise','mutation','load'],after:[11,'#text','\n']});
 const nativeSource=readFileSync(new URL('native-control.mjs',base)),nativeBytes=readFileSync(new URL('native-result.json',base)),native=JSON.parse(nativeBytes);
 assert.equal(hash(nativeSource),'d05eac24bed174581cdb8722b943f066aaa3d4d62c9a9da940b986dc817c0a68');
 assert.equal(hash(nativeBytes),'97bae5cfb8b977e1aa8ad5f3d46ad05a60ee9b1e0651f4684c94bee5e45380df');
 assert.equal(native.sourceSha256,hash(nativeSource));assert.deepEqual(native.old.setup,[11,'#text']);assert.deepEqual(native.candidate.setup,[10,'SCRIPT']);
 assert.equal(native.old.tail,null);assert.equal(native.candidate.tail,'one-lf-after-final-script-v1');assert.deepEqual(native.old.resources,native.candidate.resources);
});

test('all five pinned Range workers defer exactly one final LF', {skip:!root||!probe},()=>{
 for(const file of files){
  const plan=nativeClassicPlan(root,file);assert.equal(plan.deferredTail,'staged-range-origin-v4');plan.scripts[plan.scripts.length-1]=control;
  const result=runClassicProbe(plan,probe);assert.equal(result.complete?.status,0,file);assert.equal(result.classicParserTail,'staged-range-origin-v4');assert.equal(result.classicHost.parserTail,'staged-range-origin-v4');assert.equal(result.classicHost.origin,'http://wpt.test/'+file);
  assert.deepEqual(result.results.map(({name,status})=>({name,status})),[{name:'before tail',status:0},{name:'after tail',status:0}],file);
 }
});

test('Range tail checks detect early, missing, and duplicate insertion', {skip:!root||!probe},()=>{
 const injections=[
  `document.body.appendChild(document.createTextNode('\\n'));`,
  `new MutationObserver(()=>{const n=document.body.lastChild;if(n.nodeType===3&&n.data==='\\n')n.remove()}).observe(document.body,{childList:true});`,
  `Promise.resolve().then(()=>document.body.appendChild(document.createTextNode('\\n')));`,
 ];
 for(const injection of injections){const plan=nativeClassicPlan(root,files[0]);plan.scripts[plan.scripts.length-1]=injection+control;const result=runClassicProbe(plan,probe);if(result.outcome==='harness-error'){assert.equal(result.complete,null);assert.deepEqual(result.results,[]);assert.equal(result.classicHost.parserTail,undefined)}else{assert.equal(result.complete?.status,0);assert.ok(result.results.some(row=>row.status===1),injection)}}
});

test('an old classic probe without tail proof is rejected', {skip:!root||!probe},()=>{
 const dir=mkdtempSync(join(tmpdir(),'old-classic-probe-'));
 try {const wrapper=join(dir,'old.cjs');writeFileSync(wrapper,`#!/usr/bin/env node\nconst {spawnSync}=require('node:child_process');const r=spawnSync(${JSON.stringify(probe)},process.argv.slice(2,4),{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??1);`,{mode:0o755});
  const plan=nativeClassicPlan(root,files[0]);plan.scripts[plan.scripts.length-1]=`test(()=>{},'plain');`;const result=runClassicProbe(plan,wrapper);assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'missing deferred-tail proof');assert.deepEqual(result.results,[]);assert.equal(result.complete,null);
 } finally {rmSync(dir,{recursive:true,force:true});}
});


test('removing, replacing, or moving the parser body fails closed', {skip:!root||!probe},()=>{
 for(const source of [`document.body.remove()`,`document.body.replaceWith(document.createElement('body'))`,`document.head.appendChild(document.body)`]){
  const plan=nativeClassicPlan(root,files[0]);plan.scripts[plan.scripts.length-1]=`test(()=>{},'before');${source};`;
  const result=runClassicProbe(plan,probe);assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'staged Range insertion failed');
  assert.deepEqual(result.results,[]);assert.equal(result.complete,null);assert.equal(result.classicHost.parserTail,undefined);
 }
});

test('old Range reports lack required tail evidence in every consumer',()=>{
 for(const file of files){
  const url='/'+file,resources={[file]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)},host={model:'preparsed-document-output-suppressed'};
  const row={source:file,url,type:'testharness',metadata:[],support:{browserEnv:'reviewed'}};
  const item={file,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:1}],classicHost:host};
  const chromeItem={...structuredClone(item),results:[{name:'a',status:0}],browserVersion:'158.0.8127.88'};
  const make=(engine,report)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:[engine==='chrome'?chromeDeliveryFixture(report):report]});
  const a=make('browserEnv',item),b=make('chrome',chromeItem);a.totals={fail:1};
  assert.equal(validClassicEvidence(host,file,'browserEnv'),false);
  assert.equal(prepareBatteryReport(item,'browserEnv',row,resources).outcome,'harness-error');
  assert.equal(compareBattery(a,b).variants[0].reason,'missing classic host evidence');
  assert.equal(failureOracle(a,b).failures[0].attribution,'classic-host-evidence-missing');
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${file}\0${url}`,resources]));
  const npm={...make('npm',item),reports:[]};
  const uncovered=applyRuntimeReports({records:[]},[row],{browserEnv:a,npm,chrome:b},expected);
  assert.ok(uncovered.records.some(record=>record.engine==='browserEnv'&&record.category==='runtime-unverified'));
  host.parserTail='one-lf-after-final-script-v1';assert.equal(validClassicEvidence(host,file,'browserEnv'),false);
  host.parserTail='staged-range-scripts-v2';assert.equal(validClassicEvidence(host,file,'browserEnv'),false);
  host.parserTail='staged-range-lifecycle-v3';assert.equal(validClassicEvidence(host,file,'browserEnv'),false);
  host.parserTail='staged-range-origin-v4';assert.equal(validClassicEvidence(host,file,'browserEnv'),false);host.origin='http://wpt.test/'+file;
  assert.equal(validClassicEvidence(host,file,'browserEnv'),false,'origin alone is not assertion delivery proof');
  Object.assign(host,nativeClassicReceipt({parserTail:'staged-range-origin-v4',origin:'http://wpt.test/'+file}));
  assert.equal(validClassicEvidence(host,file,'browserEnv'),true);
  assert.equal(prepareBatteryReport(item,'browserEnv',row,resources).outcome,'complete');
  assert.equal(compareBattery(a,b).subtests[0].outcome,'classic-host-needs-confirmation');
  assert.equal(failureOracle(a,b).failures[0].attribution,'classic-host-needs-confirmation');
  const provisional=applyRuntimeReports({records:[]},[row],{browserEnv:a,npm,chrome:b},expected);
  assert.ok(provisional.records.some(record=>record.engine==='browserEnv'&&record.category==='runtime-classic-host-needs-confirmation'));
 }
});


test('saved five-fixture runs match the frozen Chrome rows',()=>{
 const packed=readFileSync(new URL('five-runs.json.gz',base));
 assert.equal(hash(packed),'92ac7ded23ecc2ab7c2e19d409100650340aae7262c5bcf3a14493a5789a1f71');
 const saved=JSON.parse(gunzipSync(packed));
 const chromeBytes=gunzipSync(readFileSync(new URL('../../docs/evidence/dom-conformance-v0.8.11/rerun-wpt-9a5b1cb47/chrome-report.json.gz',import.meta.url)));
 assert.equal(hash(chromeBytes),'c0278890b418c29c240b321934a00aeee1e020bc63a244bb2c08755e7e7cb4aa');
 const chrome=JSON.parse(chromeBytes);assert.equal(saved.reports.length,5);let count=0;
 for(const file of files){const a=saved.reports.find(row=>row.file===file),b=chrome.reports.find(row=>row.file===file);assert.ok(a&&b,file);assert.equal(a.complete.status,0);assert.equal(a.classicHost.parserTail,'one-lf-after-final-script-v1');assert.equal(a.results.length,b.results.length);assert.deepEqual(a.resources,b.resources);
  for(let i=0;i<a.results.length;i++){assert.equal(a.results[i].name,b.results[i].name);assert.equal(a.results[i].status,b.results[i].status);assert.equal(a.results[i].status,0)}count+=a.results.length;
 }
 assert.equal(count,33902);assert.equal(saved.candidateBinarySha256,'2332e2e80ad0b5d5f50abf2256a395fb56adc5b358aa02fc1920cffaa200fc0a');
});
