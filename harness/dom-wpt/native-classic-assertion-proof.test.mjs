import {checkedBatteryOutcome} from './battery-run.mjs';
import {specBatteryReport} from './battery-spec-report.mjs';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,mkdtempSync,writeFileSync,rmSync} from 'node:fs';
import {join} from 'node:path';
import {tmpdir} from 'node:os';
import {gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {CLASSIC_ASSERTIONS,CLASSIC_ASSERTION_SCRIPT,CLASSIC_ASSERTION_ROWS} from './npm-classic-assertion-proof.mjs';
import {nativeClassicScripts,splitNativeClassicAssertions,validNativeClassicAssertion,NATIVE_CLASSIC_ASSERTION_MODEL,NATIVE_CLASSIC_ASSERTION_SHA256} from './native-classic-assertion-proof.mjs';
import {nativeClassicPlan,runClassicProbe} from './ranges-classic-worker.mjs';
const rows=()=>CLASSIC_ASSERTION_ROWS.map(row=>({...row}));
const host=()=>({assertion:NATIVE_CLASSIC_ASSERTION_MODEL,assertionSourceSha256:NATIVE_CLASSIC_ASSERTION_SHA256,assertionResults:rows()});
test('native control leaves original script bodies and parser indexes intact',()=>{
 const scripts=['harness','setup()','test(()=>{},"fixture")'],copy=scripts.slice(),delivered=nativeClassicScripts(scripts);
 assert.deepEqual(scripts,copy);assert.equal(delivered.length,scripts.length);assert.equal(delivered[1],scripts[1]);
 assert.equal(delivered[2],scripts[2]+'\n;'+CLASSIC_ASSERTION_SCRIPT+'\n');
 assert.throws(()=>nativeClassicScripts(['harness']));
 assert.throws(()=>nativeClassicScripts(['harness',"test(()=>{},'__npm_classic_assert_true__')"]),/reserved/);
});
test('native evidence requires all nine captured failures and preserves fixture rows',()=>{
 const a={name:'actual fixture',status:1,message:'original WPT failure'},b={name:'load fixture',status:0};
 const result=splitNativeClassicAssertions([a,...rows(),b]);assert.equal(result.valid,true);assert.deepEqual(result.fixture,[a,b]);assert.equal(result.assertions.length,9);
 assert.equal(validNativeClassicAssertion(host()),true);
 for(const mutate of [h=>delete h.assertion,h=>h.assertionSourceSha256='bad',h=>h.assertionResults.pop(),h=>h.assertionResults[0].status=0,h=>h.assertionResults[0].message='wrong']){const h=host();mutate(h);assert.equal(validNativeClassicAssertion(h),false);}
 assert.equal(splitNativeClassicAssertions(null).valid,false);assert.equal(splitNativeClassicAssertions([{name:'actual',status:0}]).valid,false);
});
const root=process.env.WPT_ROOT,probe=process.env.WPT_CLASSIC_PROBE;
const cases=['dom/nodes/Node-contains.html','dom/traversal/NodeIterator-removal.html','dom/ranges/Range-collapse.html'];
test('real native nodes, traversal and Range retain every original f5 assertion in both modes',{skip:!root||!probe,timeout:120000},()=>{
 const raw=JSON.parse(gunzipSync(readFileSync(new URL('../../docs/evidence/dom-conformance-v0.8.11/full-mode-candidates-f5f396777/raw-files.json.gz',import.meta.url))));
 const original=process.env.TURBO_DOM_WPT_CONFORMANCE;
 try {for(const mode of ['chrome-158','spec']){
  process.env.TURBO_DOM_WPT_CONFORMANCE=mode;
  const baseline=JSON.parse(raw[`browserEnv-${mode}-report.json`]);
  for(const file of cases){const expected=baseline.reports.find(row=>row.file===file),plan=nativeClassicPlan(root,file),result=runClassicProbe(plan,probe);
   assert.equal(result.complete?.status,0,file);assert.deepEqual(result.resources,expected.resources);assert.deepEqual(result.results,expected.results,file+':'+mode);
   assert.equal(validNativeClassicAssertion(result.classicHost),true);assert.equal(result.classicHost.assertionResults.length,9);
  }
 }}finally{if(original===undefined)delete process.env.TURBO_DOM_WPT_CONFORMANCE;else process.env.TURBO_DOM_WPT_CONFORMANCE=original;}
});
test('real native proof rejects neutralized assertions, dropped rows and flipped failures',{skip:!root||!probe,timeout:120000},()=>{
 const dir=mkdtempSync(join(tmpdir(),'native-classic-assertion-fault-'));
 try {
  const plan=nativeClassicPlan(root,'dom/ranges/Range-collapse.html');
  for(const fault of [...Object.keys(CLASSIC_ASSERTIONS),'drop','flip']) {
   const wrapper=join(dir,fault+'.cjs');
   writeFileSync(wrapper,`#!/usr/bin/env node
const fs=require('node:fs'),cp=require('node:child_process');const args=process.argv.slice(2),fault=${JSON.stringify(fault)},control=${JSON.stringify(CLASSIC_ASSERTION_SCRIPT)},scripts=JSON.parse(fs.readFileSync(args[0],'utf8'));if(fault!=='drop'&&fault!=='flip'){const tail='\\n;'+control+'\\n';if(!scripts.at(-1).endsWith(tail))process.exit(91);scripts[scripts.length-1]=scripts.at(-1).slice(0,-tail.length)+'\\n;'+fault+'=()=>{};\\n'+control+'\\n';fs.writeFileSync(args[0],JSON.stringify(scripts));}const r=cp.spawnSync(${JSON.stringify(probe)},args,{encoding:'utf8'});process.stderr.write(r.stderr);if(r.status!==0)process.exit(r.status??92);const d=JSON.parse(r.stdout);if(fault==='drop')d.results=d.results.filter(row=>row.name!=='__npm_classic_assert_true__');if(fault==='flip')d.results.find(row=>row.name==='__npm_classic_assert_true__').status=0;process.stdout.write(JSON.stringify(d));`,{mode:0o755});
   const result=runClassicProbe(plan,wrapper);assert.equal(result.outcome,'harness-error',fault);assert.equal(result.complete,null);assert.equal(result.results.length,186,fault);assert.equal(result.partialResults,undefined);assert.equal(checkedBatteryOutcome(result,'browserEnv',plan.file),'harness-error');const score=specBatteryReport({kind:'WPT variant battery',engine:'browserEnv',domConformance:'spec',reports:[{...result,variant:'/'+plan.file}]});assert.equal(score.observedCounts.subtests,186);assert.equal(score.counts.subtests,0);assert.equal(score.counts.unscoredSubtests,186);assert.equal(result.hostAssertionResults.length,fault==='drop'?8:9,fault);assert.equal(result.classicHost,undefined);
  }
 }finally{rmSync(dir,{recursive:true,force:true});}
});
