import {prepareNativeAssertionFixture as prepareBatteryReport,summarizeNativeAssertionFixture as summarizeBatteryReports,compareNativeAssertionFixture as compareBattery,oracleNativeAssertionFixture as failureOracle,applyNativeAssertionFixture as applyRuntimeReports} from './test-support/native-assertion-unit-fixture.mjs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { XML_CONTAINS_SOURCE as file, XML_PARSER_SHA256, XML_DEPENDENCY_SHA256 } from './cohorts/npm-xml.mjs';
import { validWindowHost } from './cohorts/npm-window-events.mjs';
import { expectsClassicHost, validClassicEvidence } from './cohorts/range-classic.mjs';




import { WPT_REVISION } from './official-manifest.mjs';

const variant='/'+file, row={source:file,url:variant,type:'testharness'};
const resources={[file]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
const npmHost={model:'split-vm-global-real-window',xmlParser:'saxes-6.0.0-preparsed',namespaceAttributes:'namespace-aware',inputEncoding:'not-modeled',parserSha256:XML_PARSER_SHA256,parserDependencies:{...XML_DEPENDENCY_SHA256},mime:'application/xml'};
const nativeHost={model:'preparsed-document-output-suppressed'};
const results=[{name:'pass',status:0},{name:'fail',status:1,message:'observed failure'}];
const item={file,variant,type:'testharness',outcome:'complete',complete:{status:0},resources,results};
const make=(engine,report)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},totals:{fail:0,...(engine==='npm'?{windowHostFail:1}:engine==='browserEnv'?{classicHostFail:1}:{})},reports:[report]});
const chrome=make('chrome',{...item,browserVersion:'158.0.8127.88',results:results.map(x=>({...x,status:0}))});

test('conditional fragment evidence invalidates old or skipped outcomes without losing failures',()=>{
 assert.equal(expectsClassicHost('browserEnv',file),true);
 for(const value of [undefined,'absent','error']){
  const n={...npmHost,...(value===undefined?{}:{contextualFragment:value})};
  const b={...nativeHost,...(value===undefined?{}:{contextualFragment:value})};
  assert.equal(validWindowHost('npm',{file,windowHost:n}),false);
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
 }
});


