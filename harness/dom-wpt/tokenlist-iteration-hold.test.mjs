import {test} from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {TOKENLIST_ITERATION_SOURCE as file} from './tokenlist-iteration-hold.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {prepareBatteryReport} from './battery-run.mjs';
import {compareBattery} from './battery-compare.mjs';
import {failureOracle} from './failure-oracle.mjs';
import {applyRuntimeReports} from './uncovered-report.mjs';
import {plan,readCohorts} from './battery-plan.mjs';
import {loadOfficialManifest,WPT_REVISION} from './official-manifest.mjs';
const variant='/'+file,row={source:file,url:variant,type:'testharness'},resources={[file]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
const results=[{name:'pass',status:0},{name:'fail',status:1,message:'observed failure'}];
const item={file,variant,type:'testharness',outcome:'complete',complete:{status:0},resources,results};
const make=(engine,report)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},totals:{fail:1},reports:[report]});
const chrome=make('chrome',{...item,browserVersion:'158.0.8127.88',results:results.map(x=>({...x,status:0}))});
test('old local DOMTokenList results fail closed without losing failures',()=>{
 for(const engine of ['npm','browserEnv']){const saved={...item},battery=make(engine,saved),batteries={npm:make('npm',item),browserEnv:make('browserEnv',item),chrome},wanted=new Map(['npm','browserEnv','chrome'].map(e=>[`${e}\0${file}\0${variant}`,resources]));assert.equal(validWindowHost(engine,saved),false);const report=prepareBatteryReport(saved,engine,row,resources);assert.equal(report.outcome,'harness-error');assert.deepEqual(report.results,results);assert.equal(compareBattery(battery,chrome).variants[0].outcome,'uncomparable');assert.match(failureOracle(battery,chrome).failures[0].attribution,/evidence-missing/);assert.equal(applyRuntimeReports({records:[]},[row],batteries,wanted).records.find(x=>x.engine===engine).category,'runtime-unverified')}
 assert.equal(validWindowHost('chrome',chrome.reports[0]),true);
});
test('both direct workers reject the unproven fixture',{skip:!process.env.WPT_ROOT},()=>{
 for(const [name,args] of [['worker.mjs',['/unused',file,'{}']],['nodes-document-worker.mjs',['/unused',file,'/unused','{}']]]){const run=spawnSync(process.execPath,[fileURLToPath(new URL('./'+name,import.meta.url)),...args],{encoding:'utf8',timeout:5000});assert.equal(run.status,0,run.stderr);const out=JSON.parse(run.stdout);assert.equal(out.outcome,'unsupported');assert.deepEqual(out.results,[])}
});
test('combined plan keeps Chrome and holds both local hosts',{skip:!process.env.WPT_ROOT},async()=>{const root=process.env.WPT_ROOT,files=loadOfficialManifest(new URL('./official-dom-manifest.json',import.meta.url).pathname,root),rows=plan(files,await readCohorts(new URL('./cohorts',import.meta.url).pathname));const found=rows.find(x=>x.source===file&&x.url===variant);assert.ok(found);assert.deepEqual(found.support,{npm:'unsupported',browserEnv:'unsupported',chrome:'reviewed'})});
