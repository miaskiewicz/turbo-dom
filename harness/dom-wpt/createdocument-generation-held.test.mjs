import {test} from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {HELD_CREATEDOCUMENT_SOURCE as file, heldCreateDocument} from './createdocument-generation-held.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {prepareBatteryReport} from './battery-run.mjs';
import {compareBattery} from './battery-compare.mjs';
import {failureOracle} from './failure-oracle.mjs';
import {applyRuntimeReports} from './uncovered-report.mjs';
import {dispatch} from './dispatch.mjs';
import {WPT_REVISION} from './official-manifest.mjs';
const variant='/'+file, row={source:file,url:variant,type:'testharness'};
const results=[{name:'pass',status:0},{name:'fail',status:1,message:'existing failure'}];
const item={file,variant,type:'testharness',outcome:'complete',complete:{status:0},resources:{},results};
const report=engine=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},totals:{fail:1},reports:[item]});
test('affected routes and old reports fail closed without losing rows',()=>{
 for(const engine of ['npm','browserEnv']){
  assert.equal(heldCreateDocument(engine,file),true);
  assert.equal(validWindowHost(engine,item),false);
  assert.equal(dispatch({...row,support:{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'}},engine,{documentProbe:'probe',probe:'probe'}),null);
  const prepared=prepareBatteryReport(item,engine,row,{});
  assert.equal(prepared.outcome,'harness-error');assert.deepEqual(prepared.results,results);
  const battery=report(engine), chrome=report('chrome');
  assert.equal(compareBattery(battery,chrome).variants[0].outcome,'uncomparable');
  assert.match(failureOracle(battery,chrome).failures[0].attribution,/evidence-missing/);
  const batteries={npm:report('npm'),browserEnv:report('browserEnv'),chrome};
  const wanted=new Map(['npm','browserEnv','chrome'].map(e=>[`${e}\0${file}\0${variant}`,{}]));
  const uncovered=applyRuntimeReports({records:[]},[row],batteries,wanted);
  assert.equal(uncovered.records.find(x=>x.engine===engine).category,'runtime-unverified');
 }
 assert.equal(heldCreateDocument('chrome',file),false);
 assert.equal(validWindowHost('chrome',item),true);
 assert.equal(heldCreateDocument('npm','dom/nodes/other.html'),false);
});
test('direct local workers reject the held source before opening inputs',()=>{
 for(const [name,args] of [['worker.mjs',['/missing',file,'{}']],['nodes-document-worker.mjs',['/missing',file,'/missing','{}']],['nodes-npm-authored-worker.mjs',['/missing',file]]]){
  const run=spawnSync(process.execPath,[fileURLToPath(new URL('./'+name,import.meta.url)),...args],{encoding:'utf8',timeout:5000});
  assert.equal(run.status,0,run.stderr);const value=JSON.parse(run.stdout);assert.equal(value.outcome,'unsupported');assert.deepEqual(value.results,[]);
 }
});
