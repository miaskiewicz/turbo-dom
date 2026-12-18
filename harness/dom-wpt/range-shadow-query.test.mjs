import {nativeLoadReceipt} from './test-support/native-load-receipt.mjs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { SOURCE, VARIANTS, isShadowQuery, allowedShadowRequest, validShadowQueryEvidence } from './range-shadow-query.mjs';
import { createEnvironment } from '../../src/runtime/index.mjs';
import { dispatch } from './dispatch.mjs';
import { plan, readCohorts, provisionalHost } from './battery-plan.mjs';
import { fileURLToPath } from 'node:url';

test('only the two exact query variants reach the hosts', async () => {
  const urls=[...VARIANTS,`/${SOURCE}?mode=other`,`/${SOURCE}?mode=open&x=1`,`/${SOURCE}`];
  const rows=plan([{path:SOURCE,type:'testharness',variants:urls.map(url=>({url,metadata:[]}))}],await readCohorts(fileURLToPath(new URL('./cohorts',import.meta.url))));
  for (const [index,row] of rows.entries()) {
    assert.equal(isShadowQuery(SOURCE,row.url),index<2);
    assert.equal(row.support.npm,index<2?'reviewed':'unsupported');
    assert.equal(row.support.chrome,index<2?'reviewed':'unsupported');
    assert.equal(row.support.browserEnv,index<2?'reviewed':'unsupported');
    const route=dispatch(row,'browserEnv',{documentProbe:'/doc'});
    assert.equal(Boolean(route),index<2);
    if(route)assert.equal(provisionalHost('browserEnv',route),'preparsed-classic-document');
    assert.equal(Boolean(dispatch(row,'npm',{})),index<2);
    assert.equal(Boolean(dispatch(row,'chrome',{chrome:'chrome',playwright:'playwright'})),index<2);
  }
});
test('document, window and served URL retain the exact query', () => {
  for(const variant of VARIANTS) {
    const env=createEnvironment('<html><body></body></html>',{url:'http://localhost'+variant});
    assert.equal(env.document.location.pathname+env.document.location.search,variant);
    assert.equal(env.window.location.pathname+env.window.location.search,variant);
    const url=new URL(variant,'http://wpt.invalid');
    assert.equal(allowedShadowRequest(SOURCE,variant,url.pathname,url.search),true);
    assert.equal(allowedShadowRequest(SOURCE,variant,url.pathname,'?mode=other'),false);
    assert.equal(allowedShadowRequest(SOURCE,variant,'/other',url.search),false);
  }
});

test('native evidence must bind the exact query', () => {
  const row={file:SOURCE,variant:VARIANTS[0],queryHost:{model:'synthetic-location-search',variant:VARIANTS[0],...nativeLoadReceipt()}};
  assert.equal(validShadowQueryEvidence('browserEnv',row),true);
  assert.equal(validShadowQueryEvidence('browserEnv',{...row,queryHost:{...row.queryHost,variant:VARIANTS[1]}}),false);
  assert.equal(validShadowQueryEvidence('browserEnv',{...row,queryHost:null}),false);
});

test('native prelude exposes only the selected exact query', async () => {
  const {shadowQueryPrelude}=await import('./range-shadow-native-worker.mjs');
  const vm=await import('node:vm');
  for(const variant of VARIANTS){
    const context={location:{},document:{}};
    vm.runInNewContext(shadowQueryPrelude(variant),context);
    assert.equal(context.document.location,context.location);
    assert.equal(context.document.location.pathname+context.document.location.search,variant);
  }
  assert.throws(()=>shadowQueryPrelude(`/${SOURCE}?mode=open&extra=1`));
});

test('native query outcomes require evidence and stay provisional', async () => {
  const {prepareBatteryReport,summarizeBatteryReports}=await import('./test-support/native-assertion-unit-adapters.mjs');
  const row={source:SOURCE,url:VARIANTS[0],type:'testharness'};
  const data={file:SOURCE,resources:{},results:[{name:'a',status:0}],complete:{status:0},classicHost:{model:'preparsed-document-output-suppressed'}};
  assert.equal(prepareBatteryReport(data,'browserEnv',row,{}).outcome,'harness-error');
  const report=prepareBatteryReport({...data,queryHost:{model:'synthetic-location-search',variant:row.url,...nativeLoadReceipt()}},'browserEnv',row,{});
  assert.equal(report.outcome,'complete');
  const totals=summarizeBatteryReports([row],[report],'browserEnv');
  assert.equal(totals.pass,0);
  assert.equal(totals.classicHostPass,1);
});

test('native query host suppresses output and preserves timeout evidence', async () => {
  const {nativeShadowResult}=await import('./range-shadow-native-worker.mjs');
  const {makeRangeProbe}=await import('./ranges-load-worker.mjs');
  assert.match(makeRangeProbe([],{suppressOutput:true}),/setup\(\{explicit_done:true,output:false\}\)/);
  assert.match(makeRangeProbe([]),/setup\(\{explicit_done:true\}\)/);
  const result=nativeShadowResult({error:{code:'ETIMEDOUT'}},SOURCE,VARIANTS[0],{a:'hash'});
  assert.equal(result.outcome,'timeout');
  assert.equal(result.queryHost.variant,VARIANTS[0]);
  assert.equal(result.classicHost.model,'preparsed-document-output-suppressed');
  assert.deepEqual(result.resources,{a:'hash'});
});
