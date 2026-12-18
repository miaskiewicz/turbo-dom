import {compareNativeAssertionFixture as compareBattery,oracleNativeAssertionFixture as failureOracle,checkedNativeAssertionFixture as checkedBatteryOutcome,prepareNativeAssertionFixture as prepareBatteryReport,summarizeNativeAssertionFixture as summarizeBatteryReports,applyNativeAssertionFixture as applyRuntimeReports} from './test-support/native-assertion-unit-fixture.mjs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { CHROME_COLLECTOR, validChromeDelivery } from './chrome-delivery.mjs';




import { WPT_REVISION } from './official-manifest.mjs';
const sha = value => createHash('sha256').update(value).digest('hex');
const proof = JSON.parse(readFileSync(new URL('./fixtures/chrome-delivery-control.json',import.meta.url)));
const executable = '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97';
const fixture = () => structuredClone(proof.reports[0].report);
function pair(control) {
  const row = {...structuredClone(control),outcome:'complete'};
  return [{engine:'browserEnv',revision:WPT_REVISION,scope:'dom',totals:{fail:0},reports:[structuredClone(row)]},
    {engine:'chrome',revision:WPT_REVISION,scope:'dom',binaryHashes:{chrome:executable},reports:[row]}];
}
test('retained real Chrome controls bind five routes and both worker helper loads', () => {
  assert.equal(proof.chromeExecutableSha256,executable);
  assert.equal(proof.wptRevision,WPT_REVISION);
  for (const [file, hash] of Object.entries(proof.sourceHashes)) assert.equal(sha(readFileSync(new URL('./'+file,import.meta.url))),hash,file);
  assert.equal(proof.reports.length,12);
  assert.equal(new Set(proof.reports.map(row=>row.worker)).size,5);
  for (const {worker,report} of proof.reports) {
    assert.equal(report.browserVersion,'158.0.8127.88');
    assert.equal(report.chromeDelivery.route,worker);
    assert.equal(validChromeDelivery(report),true,worker);
    for (const response of report.chromeDelivery.responses.filter(row=>row.kind==='instrumented-upstream')) {
      assert.equal(response.prefixSha256,report.resources['resources/testharness.js']);
      assert.equal(response.appendSha256,sha(CHROME_COLLECTOR));
      assert.notEqual(response.sha256,response.prefixSha256);
    }
  }
  const worker=proof.reports.find(row=>row.worker==='dedicated-worker.mjs').report;
  assert.equal(worker.chromeDelivery.responses.filter(row=>row.kind==='instrumented-upstream').length,2);
});
test('real SVG delivery keeps XML route, MIME and original body bytes',()=>{
  const control=proof.reports.find(({report})=>report.file==='dom/nodes/Element-childElementCount-dynamic-add-svg.svg').report;
  const main=control.chromeDelivery.responses.find(response=>response.mainDocument);
  assert.equal(control.chromeDelivery.route,'xml-chrome-worker.mjs');
  assert.equal(main.contentType,'image/svg+xml');
  assert.equal(main.sha256,control.resources[control.file]);
  assert.equal(main.bodySource,'Fetch.getResponseBody/base64');
  assert.equal(main.continuedUnchanged,true);
  assert.equal(validChromeDelivery(control),true);
  assert.equal(checkedBatteryOutcome(control,'chrome',control.file),'complete');
  for(const mutate of [
    row=>{row.chromeDelivery.route='chrome-worker.mjs';},
    ...['text/html','application/xhtml+xml','application/xml'].map(mime=>row=>{
      const response=row.chromeDelivery.responses.find(response=>response.mainDocument);
      response.contentType=mime;
      response.headers.find(header=>header.name.toLowerCase()==='content-type').value=mime;
    }),
    row=>{row.chromeDelivery.responses.find(response=>response.mainDocument).sha256='0'.repeat(64);},
  ]){
    const changed=structuredClone(control);mutate(changed);
    assert.equal(validChromeDelivery(changed),false);
    assert.equal(checkedBatteryOutcome(changed,'chrome',control.file),'harness-error');
  }
});
test('missing, foreign, truncated and altered delivery evidence fails closed', () => {
  const mutations = [
    row=>{delete row.chromeDelivery;}, row=>{row.chromeDelivery.schema=1;}, row=>{row.chromeDelivery.route='foreign.mjs';},
    row=>{row.chromeDelivery.model='playwright-response-bodies-v1';}, row=>{row.chromeDelivery.transport.encoding='utf8';}, row=>{row.chromeDelivery.transport.rewrites=true;},
    row=>{row.chromeDelivery.initScript.sha256='0'.repeat(64);}, row=>{row.chromeDelivery.instrumentation.sha256='0'.repeat(64);},
    row=>{row.chromeDelivery.instrumented['resources/testharness.js'].sha256='0'.repeat(64);},
    row=>{row.chromeDelivery.responses.find(r=>r.kind==='instrumented-upstream').bodySource='renderer-text';},
    row=>{row.chromeDelivery.responses.find(r=>r.kind==='instrumented-upstream').continuedUnchanged=false;},
    row=>{row.chromeDelivery.responses.find(r=>r.kind==='instrumented-upstream').sha256='0'.repeat(64);},
    row=>{row.chromeDelivery.responses.find(r=>r.kind==='instrumented-upstream').prefixSha256='0'.repeat(64);},
    row=>{row.chromeDelivery.responses.find(r=>r.kind==='instrumented-upstream').appendSha256='0'.repeat(64);},
    row=>{row.chromeDelivery.responses.find(r=>r.kind==='instrumented-upstream').appendBytes--;},
    row=>{row.chromeDelivery.responses.find(r=>r.kind==='instrumented-upstream').contentType='text/plain';},
    row=>{row.chromeDelivery.responses.find(r=>r.kind==='instrumented-upstream').url='http://elsewhere.test/resources/testharness.js';},
    row=>{row.chromeDelivery.responses[1].captureId=row.chromeDelivery.responses[0].captureId;},
    row=>{row.chromeDelivery.responses=row.chromeDelivery.responses.filter(r=>r.resource!==row.file);},
    row=>{row.chromeDelivery.responses.find(r=>r.mainDocument).mainDocument=false;},
    row=>{row.chromeDelivery.notObserved.push('foreign.js');}, row=>{row.chromeDelivery.errors.push('body unavailable');},
    row=>{row.chromeDelivery.responses.push({...row.chromeDelivery.responses[0],resource:'foreign.js'});},
  ];
  for (const mutate of mutations) {const row=fixture();mutate(row);assert.equal(validChromeDelivery(row),false);}
  const generated=structuredClone(proof.reports[1].report);
  generated.chromeDelivery.generated[generated.variant].sha256='0'.repeat(64);
  assert.equal(validChromeDelivery(generated),false);
});
test('all report consumers reject old reports without delivery proof', () => {
  const control=fixture(), [candidate,chrome]=pair(control), source=control.file;
  assert.equal(compareBattery(candidate,chrome).variants[0].outcome,'compared');
  assert.equal(checkedBatteryOutcome(control,'chrome',source),'complete');
  delete control.chromeDelivery; delete chrome.reports[0].chromeDelivery;
  assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing or invalid Chrome delivery evidence');
  assert.equal(checkedBatteryOutcome(control,'chrome',source),'harness-error');
  const row={source,url:control.variant,type:'testharness'};
  assert.equal(prepareBatteryReport(control,'chrome',row,control.resources,true).outcome,'harness-error');
  assert.equal(summarizeBatteryReports([row],[{...control,outcome:'complete'}],'chrome').pass,0);
  candidate.reports[0].results[0].status=1;candidate.totals.fail=1;
  assert.equal(failureOracle(candidate,chrome).failures[0].controlState,'incomplete-or-mismatched-control');
  const identity={implementation:'fixture',sourceState:{trackedDiffSha256:'d'.repeat(64)}};
  const make=(engine,report)=>({...identity,engine,scope:'dom',revision:WPT_REVISION,binaryHashes:engine==='chrome'?{chrome:executable}:{},reports:[{...report,type:'testharness',outcome:'complete'}]});
  const resources=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${control.variant}`,control.resources]));
  const report=applyRuntimeReports({records:[]},[row],{browserEnv:make('browserEnv',control),npm:make('npm',{...control,classicHost:{model:'preparsed-document-output-suppressed'}}),chrome:make('chrome',control)},resources);
  assert.ok(report.records.some(row=>row.engine==='chrome'&&row.category==='runtime-unverified'));
  assert.ok(report.records.some(row=>row.engine==='browserEnv'&&row.category==='runtime-unverified'));
});
test('valid delivery does not excuse dropped or duplicate Chrome subtests', () => {
  for (const mutation of [row=>row.results.pop(),row=>{row.results[1].name=row.results[0].name;}]) {
    const [candidate,chrome]=pair(fixture());mutation(chrome.reports[0]);
    assert.equal(validChromeDelivery(chrome.reports[0]),true);
    assert.equal(compareBattery(candidate,chrome).variants[0].outcome,'uncomparable');
  }
});

test('queried authored routes preserve identity through ingestion even without a worker variant label', () => {
  const controls=proof.reports.filter(row=>row.report.variant.includes('?mode='));
  assert.equal(controls.length,2);
  for (const {report} of controls) {
    assert.equal(validChromeDelivery(report),true);
    assert.ok(report.chromeDelivery.responses.some(row=>row.mainDocument&&row.path===report.variant));
    const row={source:report.file,url:report.variant,type:'testharness'};
    assert.equal(prepareBatteryReport(report,'chrome',row,report.resources,true).outcome,'complete');
    const unlabeled=structuredClone(report);delete unlabeled.variant;
    assert.equal(prepareBatteryReport(unlabeled,'chrome',row,report.resources,true).outcome,'complete');
    const other=controls.find(control=>control.report.variant!==report.variant).report;
    assert.equal(prepareBatteryReport(unlabeled,'chrome',{...row,url:other.variant},report.resources,true).outcome,'harness-error');
  }
});
