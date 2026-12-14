import { test } from 'node:test';
import { spawnSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { HISTORICAL_MUTATION as file } from './cohorts/observer-authored-async.mjs';
import { validWindowHost } from './cohorts/npm-window-events.mjs';
import { prepareBatteryReport } from './battery-run.mjs';
import { compareBattery } from './battery-compare.mjs';
import { failureOracle } from './failure-oracle.mjs';
import { applyRuntimeReports } from './uncovered-report.mjs';
import { plan, readCohorts } from './battery-plan.mjs';
import { loadOfficialManifest, WPT_REVISION } from './official-manifest.mjs';
const variant='/'+file,row={source:file,url:variant,type:'testharness'};
const resources={[file]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
const results=[{name:'pass',status:0},{name:'fail',status:1,message:'observed failure'}];
const item={file,variant,type:'testharness',outcome:'complete',complete:{status:0},resources,results};
const make=(engine,report)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},totals:{fail:0,...(engine==='npm'?{windowHostFail:1}:engine==='browserEnv'?{virtualClockFail:1}:{})},reports:[report]});
const chrome=make('chrome',{...item,browserVersion:'158.0.8127.88',results:results.map(x=>({...x,status:0}))});
test('historical mutation saved local outcomes are held without hiding failures',()=>{
 const npm={...item,windowHost:{model:'split-vm-global-real-window'}},native={...item,clock:'virtual'};
 const batteries={npm:make('npm',npm),browserEnv:make('browserEnv',native),chrome};
 const wanted=new Map(['browserEnv','npm','chrome'].map(e=>[`${e}\0${file}\0${variant}`,resources]));
 for(const engine of ['npm','browserEnv']){
  const saved=batteries[engine].reports[0];assert.equal(validWindowHost(engine,saved),false);
  const report=prepareBatteryReport(saved,engine,row,resources);assert.equal(report.outcome,'harness-error');assert.deepEqual(report.results,results);
  assert.equal(compareBattery(batteries[engine],chrome).variants[0].outcome,'uncomparable');
  assert.match(failureOracle(batteries[engine],chrome).failures[0].attribution,/evidence-missing/);
  const uncovered=applyRuntimeReports({records:[]},[row],batteries,wanted);assert.equal(uncovered.records.find(x=>x.engine===engine).category,'runtime-unverified');
 }
 assert.equal(validWindowHost('chrome',chrome.reports[0]),true);
});
test('combined plan holds local historical mutation routes',{skip:!process.env.WPT_ROOT},async()=>{
 const root=process.env.WPT_ROOT,files=loadOfficialManifest(new URL('./official-dom-manifest.json',import.meta.url).pathname,root),rows=plan(files,await readCohorts(new URL('./cohorts',import.meta.url).pathname));
 const found=rows.find(x=>x.source===file&&x.url===variant);assert.ok(found);assert.deepEqual(found.support,{npm:'unsupported',browserEnv:'unsupported',chrome:'reviewed'});
});

test('direct workers refuse held source before loading or executing it',()=>{
 const native=fileURLToPath(new URL('./observer-authored-async-worker.mjs',import.meta.url));
 const npm=fileURLToPath(new URL('./npm-window-event-worker.mjs',import.meta.url));
 for(const [worker,args] of [[native,[tmpdir(),file,variant,'/unused','{}']],[npm,[tmpdir(),file]]]) {
  const run=spawnSync(process.execPath,[worker,...args],{encoding:'utf8',timeout:5000});assert.equal(run.status,0,run.stderr);
  const result=JSON.parse(run.stdout);assert.equal(result.outcome,'unsupported');assert.deepEqual(result.results,[]);
 }
});
