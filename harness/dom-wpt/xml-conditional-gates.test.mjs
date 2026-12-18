import {prepareNativeAssertionFixture as prepareBatteryReport,summarizeNativeAssertionFixture as summarizeBatteryReports,compareNativeAssertionFixture as compareBattery,oracleNativeAssertionFixture as failureOracle,applyNativeAssertionFixture as applyRuntimeReports} from './test-support/native-assertion-unit-fixture.mjs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import { XML_CONTAINS_SOURCE as file } from './cohorts/npm-xml.mjs';
import { validWindowHost } from './cohorts/npm-window-events.mjs';
import { expectsClassicHost, validClassicEvidence } from './cohorts/range-classic.mjs';




import { WPT_REVISION } from './official-manifest.mjs';

const variant='/'+file, row={source:file,url:variant,type:'testharness'};
// Unit-only schema clone. Never present it as a new execution receipt.
const schema=JSON.parse(readFileSync(new URL('./fixtures/xml-node-main-schema-v1.json',import.meta.url)));
const resources=structuredClone(schema.row.resources);
const npmHost=structuredClone(schema.row.windowHost);
const nativeHost={model:'preparsed-document-output-suppressed'};
const results=structuredClone(schema.row.results);
results.at(-1).status=1;results.at(-1).message='observed failure';
const item={file,variant,type:'testharness',outcome:'complete',complete:{status:0},resources,results};
const make=(engine,report)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},totals:{fail:0,...(engine==='npm'?{windowHostFail:1}:engine==='browserEnv'?{classicHostFail:1}:{})},reports:[report]});
const chrome=make('chrome',{...item,browserVersion:'158.0.8127.88',results:results.map(x=>({...x,status:0}))});

test('conditional fragment evidence invalidates old or skipped outcomes without losing failures',()=>{
 assert.equal(expectsClassicHost('browserEnv',file),true);
 assert.equal(validWindowHost('npm',{...item,windowHost:npmHost}),true);
 assert.equal(validClassicEvidence({...nativeHost,contextualFragment:'present'},file,'browserEnv'),true);
 for(const value of [undefined,'absent','error']){
  const n={...npmHost};
  if(value===undefined)delete n.contextualFragment;else n.contextualFragment=value;
  const b={...nativeHost,...(value===undefined?{}:{contextualFragment:value})};
  assert.equal(validWindowHost('npm',{...item,windowHost:n}),false);
  assert.equal(validClassicEvidence(b,file,'browserEnv'),false);
  for(const [engine,hostField,host] of [['npm','windowHost',n],['browserEnv','classicHost',b]]){
   const raw={...item,[hostField]:host}, report=prepareBatteryReport(raw,engine,row,resources);
   assert.equal(report.outcome,'harness-error');assert.deepEqual(report.results,results);
   const battery=make(engine,raw);assert.equal(compareBattery(battery,chrome).variants[0].outcome,'uncomparable');
   assert.match(failureOracle(battery,chrome).failures[0].attribution,/evidence-missing/);
   const batteries={npm:make('npm',{...item,windowHost:n}),browserEnv:make('browserEnv',{...item,classicHost:b}),chrome};
   const wanted=new Map(['browserEnv','npm','chrome'].map(e=>[`${e}\0${file}\0${variant}`,resources]));
   const uncovered=applyRuntimeReports({records:[]},[row],batteries,wanted);
   assert.equal(uncovered.records.find(x=>x.engine===engine).category,'runtime-unverified');
  }
 }
 for(const [engine,field,host] of [['npm','windowHost',{...npmHost,contextualFragment:'present'}],['browserEnv','classicHost',{...nativeHost,contextualFragment:'present'}]]){
  const report=prepareBatteryReport({...item,[field]:host},engine,row,resources),totals=summarizeBatteryReports([row],[report],engine);
  assert.equal(totals.pass,0);assert.equal(totals.fail,0);
  assert.equal(engine==='npm'?totals.windowHostFail:totals.classicHostFail,1);
  assert.equal(engine==='npm'?totals.windowHostPass:totals.classicHostPass,results.length-1);
 }
});


