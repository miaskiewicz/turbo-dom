// Synthetic canonical metadata for consumer schema tests, not execution evidence.
import canceledAssertion from './fixtures/native-assertion-delivery-canonical.json' with {type:'json'};
import {CANCELED_SOURCE,CANCELED_RESOURCES} from './canceled-assertion-guard.mjs';
// Synthetic canonical metadata for consumer schema tests, not execution evidence.
import takeRecordsAssertion from './fixtures/native-assertion-delivery-canonical.json' with {type:'json'};
import {TAKE_RECORDS_RESOURCES} from './takerecords-assertion-guard.mjs';
import {ownedGlobalReceipt} from './test-support/owned-global-receipt.mjs';
import {nodeMainUnitFixture} from './test-support/node-main-unit-fixture.mjs';
import {nativeClassicReceipt} from './test-support/native-classic-receipt.mjs';
import {nativeLoadReceipt} from './test-support/native-load-receipt.mjs';
import {removedImageResources} from './test-support/chrome-delivery-fixture.mjs';
import {CLASSIC_ASSERTION_MODEL,CLASSIC_ASSERTION_ROWS} from './npm-classic-assertion-proof.mjs';
import { chromeDeliveryFixture } from './test-support/chrome-delivery-fixture.mjs';
import { SAME_REALM_SIGNAL_EVIDENCE } from './npm-event-same-realm.mjs';
import { SAME_REALM_EVENT_EVIDENCE, SAME_REALM_CUSTOM_PROOF } from './npm-event-same-realm.mjs';
import { HELD_LISTENER_SOURCES, HELD_NPM_LISTENER_SOURCES } from './listener-held.mjs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { uncoveredReport, markdownReport, assumedTools } from './test-support/native-assertion-unit-adapters.mjs';
import { dispatch } from './dispatch.mjs';

test('reports exact per-engine variants without claiming execution', () => {
  const rows = [
    { source:'dom/example.any.js', variant:'ignored', url:'/dom/example.any.worker.html', type:'testharness', metadata:[], support:{browserEnv:'unsupported', npm:'unsupported', chrome:'reviewed'} },
    { source:'dom/example.html', url:'/dom/example.html', type:'reftest', metadata:[], support:{browserEnv:'unsupported', npm:'unsupported', chrome:'unsupported'} },
  ];
  const cohorts = [{ path:rows[0].source, reason:'Worker host not reviewed.', support:{browserEnv:'unreviewed', npm:'unsupported', chrome:'unreviewed'} }];
  const report = uncoveredReport(rows, cohorts, () => true);
  assert.equal(report.records.length, 5);
  assert.deepEqual(report.records.filter(r => r.source === rows[0].source).map(r => r.engine), ['browserEnv', 'npm']);
  assert.ok(report.records.some(r => r.reasons.includes('Worker host not reviewed.')));
  assert.ok(report.records.some(r => r.category === 'unsupported-test-type'));
  assert.match(markdownReport(report), /plan, not a test result/);
});

test('preflight rejections stay in the uncovered report', () => {
  const row = { source:'dom/a.html', url:'/dom/a.html', type:'testharness', metadata:[], support:{browserEnv:'reviewed', npm:'reviewed', chrome:'reviewed'} };
  const report = uncoveredReport([row], [], (_row, engine) => engine === 'browserEnv' ? {status:'unsupported', reason:'frame required'} : {status:'ready'});
  assert.equal(report.records.length, 1);
  assert.equal(report.records[0].category, 'preflight-unsupported');
  assert.ok(report.records[0].reasons.includes('frame required'));
});

test('runtime inventory counts failures as covered and missing cases as unrun', async () => {
  const { applyRuntimeReports } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const { WPT_REVISION } = await import('./official-manifest.mjs');
  const rows = [{ source:'dom/a.html', url:'/dom/a.html', type:'testharness', metadata:[] }];
  const item = { file:'dom/a.html', variant:'/dom/a.html', type:'testharness', outcome:'complete', complete:{status:0}, resources:{'dom/a.html':'a'.repeat(64), 'resources/testharness.js':'b'.repeat(64)}, results:[{name:'a', status:1}] };
  const make = (engine, reports) => ({ engine, scope:'dom', revision:WPT_REVISION, implementation:'abc', sourceState:{dirty:false, trackedDiffSha256:'d'.repeat(64)}, binaryHashes:engine === 'chrome' ? {chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'} : {}, reports:engine==='chrome'?reports.map(row=>chromeDeliveryFixture(row)):reports });
  const expected = new Map(['browserEnv','npm','chrome'].map(engine => [`${engine}\0dom/a.html\0/dom/a.html`, item.resources]));
  const report = applyRuntimeReports({records:[]}, rows, {browserEnv:make('browserEnv',[item]), npm:make('npm',[]), chrome:make('chrome',[item])}, expected);
  assert.equal(report.records.length, 1);
  assert.equal(report.records[0].category, 'runtime-not-run');
  assert.equal(report.records[0].engine, 'npm');
  const noHash = { ...item, resources:{} };
  const missingHash = applyRuntimeReports({records:[]}, rows, {browserEnv:make('browserEnv',[noHash]), npm:make('npm',[item]), chrome:make('chrome',[item])}, expected);
  assert.equal(missingHash.records[0].category, 'runtime-unverified');
  const duplicateNames = { ...item, results:[{name:'a', status:0}, {name:'a', status:1}] };
  const invalid = applyRuntimeReports({records:[]}, rows, {browserEnv:make('browserEnv',[duplicateNames]), npm:make('npm',[item]), chrome:make('chrome',[item])}, expected);
  assert.equal(invalid.records[0].category, 'runtime-unverified');
  const wrongHash = { ...item, resources:{...item.resources, 'dom/a.html':'c'.repeat(64)} };
  const wrong = applyRuntimeReports({records:[]}, rows, {browserEnv:make('browserEnv',[wrongHash]), npm:make('npm',[item]), chrome:make('chrome',[item])}, expected);
  assert.equal(wrong.records[0].category, 'runtime-unverified');
  const partial = { ...item, results:[{name:'other',status:0}] };
  const mismatch = applyRuntimeReports({records:[]}, rows, {browserEnv:make('browserEnv',[partial]), npm:make('npm',[item]), chrome:make('chrome',[item])}, expected);
  assert.equal(mismatch.records[0].category, 'runtime-unverified');
  assert.throws(() => applyRuntimeReports({records:[]}, rows, {browserEnv:make('browserEnv',[item,item]), npm:make('npm',[]), chrome:make('chrome',[item])}, expected), /duplicate/);
  assert.throws(() => applyRuntimeReports({records:[]}, rows, {browserEnv:make('browserEnv',[item]), npm:{...make('npm',[]), implementation:'different'}, chrome:make('chrome',[item])}, expected), /different implementations/);
  assert.throws(() => applyRuntimeReports({records:[]}, rows, {browserEnv:make('browserEnv',[item]), npm:make('npm',[item]), chrome:{...make('chrome',[item]), binaryHashes:{chrome:'bad'}}}, expected), /pinned binary/);
});

test('staged frames remain uncovered and evidence is required', async () => {
  const { applyRuntimeReports } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const { WPT_REVISION } = await import('./official-manifest.mjs');
  const source='dom/nodes/node-creation-realm.html', url='/'+source;
  const resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const host={model:'native-same-origin-blank-frame',frames:[{id:null,replaced:true}],namedGlobals:[]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  const rows=[{source,url,type:'testharness'}];
  let report=applyRuntimeReports({records:[]},rows,{browserEnv:make('browserEnv',[{...item,frameHost:host}]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected);
  assert.equal(report.records[0].category,'runtime-staged-frame-needs-confirmation');
  report=applyRuntimeReports({records:[]},rows,{browserEnv:make('browserEnv',[item]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected);
  assert.equal(report.records[0].category,'runtime-unverified');
});


test('classic Range fixtures are recognized as routed in uncovered reports', () => {
  const source='dom/ranges/Range-collapse.html';
  const row={source,url:`/${source}`,type:'testharness',support:{browserEnv:'reviewed'}};
  assert.equal(dispatch(row,'browserEnv',assumedTools)?.script,'ranges-classic-worker.mjs');
});

test('classic traversal result remains uncovered pending host confirmation', async () => {
  const { applyRuntimeReports } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const { WPT_REVISION } = await import('./official-manifest.mjs');
  const source='dom/traversal/NodeIterator.html', url='/'+source;
  const resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  const rows=[{source,url,type:'testharness'}];
  let report=applyRuntimeReports({records:[]},rows,{browserEnv:make('browserEnv',[{...item,classicHost:nativeClassicReceipt()}]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected);
  assert.equal(report.records[0].category,'runtime-classic-host-needs-confirmation');
  report=applyRuntimeReports({records:[]},rows,{browserEnv:make('browserEnv',[item]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected);
  assert.equal(report.records[0].category,'runtime-unverified');
});

test('virtual-clock passes and failures remain uncovered pending confirmation', async () => {
  const { applyRuntimeReports } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const { WPT_REVISION } = await import('./official-manifest.mjs');
  const source='dom/a.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  for(const status of [0,1]) {
    const virtual={...item,clock:'virtual',results:[{name:'a',status}]};
    const report=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[virtual]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected);
    assert.equal(report.records.length,1);
    assert.equal(report.records[0].category,'runtime-virtual-clock-needs-confirmation');
    assert.equal(report.records[0].clock,'virtual');
  }
});

test('expected virtual-clock route without evidence stays uncovered', async () => {
  const { applyRuntimeReports } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const { WPT_REVISION } = await import('./official-manifest.mjs');
  const source='dom/observable/tentative/observable-every.any.js',url='/dom/observable/tentative/observable-every.any.html',resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  const report=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[item]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected);
  assert.ok(report.records.some(row=>row.engine==='browserEnv'&&row.category==='runtime-unverified'));
});

test('split Window results stay uncovered and require evidence', async () => {
  const { applyRuntimeReports } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const { WPT_REVISION } = await import('./official-manifest.mjs');
  const source='dom/events/Event-dispatch-bubbles-true.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  const run=npm=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[item]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected);
  assert.equal(run(item).records[0].category,'runtime-unverified');
  for(const status of [0,1]) assert.equal(run({...item,windowHost:{model:'split-vm-global-real-window'},results:[{name:'a',status}]}).records[0].category,'runtime-window-host-needs-confirmation');
});

test('npm classic results stay uncovered with or without host evidence', async () => {
  const { applyRuntimeReports } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const { WPT_REVISION } = await import('./official-manifest.mjs');
  const source='dom/ranges/Range-collapse.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:1}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const chrome={...item,browserVersion:'158.0.8127.88',results:[{name:'a',status:0}]};
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  const rows=[{source,url,type:'testharness'}];
  const reports={browserEnv:make('browserEnv',[]),npm:make('npm',[{...item,classicHost:{model:'preparsed-document-output-suppressed',assertion:CLASSIC_ASSERTION_MODEL,assertionResults:CLASSIC_ASSERTION_ROWS}}]),chrome:make('chrome',[chrome])};
  let report=applyRuntimeReports({records:[]},rows,reports,expected);
  assert.equal(report.records.find(r=>r.engine==='npm').category,'runtime-classic-host-needs-confirmation');
  delete reports.npm.reports[0].classicHost;
  report=applyRuntimeReports({records:[]},rows,reports,expected);
  assert.equal(report.records.find(r=>r.engine==='npm').category,'runtime-unverified');
});

test('precreated load event remains uncovered and needs evidence', async () => {
  const { applyRuntimeReports }=await import('./test-support/native-assertion-unit-adapters.mjs');
  const { WPT_REVISION }=await import('./official-manifest.mjs');
  const source='dom/interface-objects.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  const run=native=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[native]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected);
  assert.ok(run(item).records.some(row=>row.engine==='browserEnv'&&row.category==='runtime-unverified'));
  for(const status of [0,1]) assert.ok(run({...item,outputSuppressed:true,loadHost:{model:'precreated-load-interface-objects-v3',assertion:'captured-wpt-failure',rows:'23-names',enumeration:'counted-sentinel'},results:[{name:'a',status}]}).records.some(row=>row.engine==='browserEnv'&&row.category==='runtime-precreated-load-needs-confirmation'));
});

test('synthetic DOMContentLoaded outcomes remain uncovered', async () => {
  const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');
  const {WPT_REVISION}=await import('./official-manifest.mjs');
  const source='dom/events/Event-dispatch-order.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  const chrome={...item,browserVersion:'158.0.8127.88'};
  for(const status of [0,1]) {
    const native={...item,loadHost:{model:'synthetic-dom-content-loaded'},results:[{name:'a',status}]};
    const report=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[native]),npm:make('npm',[item]),chrome:make('chrome',[chrome])},expected);
    assert.ok(report.records.some(row=>row.engine==='browserEnv'&&row.category==='runtime-synthetic-dom-content-loaded-needs-confirmation'));
  }
});

test('createDocument stays uncovered for both adapted hosts', async () => {
  const { applyRuntimeReports } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const { WPT_REVISION } = await import('./official-manifest.mjs');
  const source='dom/nodes/DOMImplementation-createDocument.html', url='/'+source;
  const resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  for (const engine of ['browserEnv','npm']) for (const status of [0,1]) {
    const result={...item,results:[{name:'a',status}],classicHost:nativeClassicReceipt(),outputSuppressed:true,windowHost:{model:'guarded-createdocument-generation-and-captured-assertion-v1',source:'exact-transformed',guard:'generation-count',assertion:'captured-wpt-failure',output:'suppressed'}};
    const reports={browserEnv:make('browserEnv',[]),npm:make('npm',[]),chrome:make('chrome',[item])};
    reports[engine]=make(engine,[result]);
    let report=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],reports,expected);
    assert.equal(report.records.find(row=>row.engine===engine).category,'runtime-window-host-needs-confirmation');
    delete result.windowHost;
    report=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],reports,expected);
    assert.equal(report.records.find(row=>row.engine===engine).category,'runtime-unverified');
    result.windowHost={model:'guarded-createdocument-generation-and-captured-assertion-v1',source:'exact-transformed',guard:'generation-count',assertion:'captured-wpt-failure',output:'suppressed'};
    delete result.classicHost;
    report=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],reports,expected);
    assert.equal(report.records.find(row=>row.engine===engine).category,'runtime-unverified');
  }
});

test('createHTMLDocument stays uncovered for both adapted hosts', async () => {
  const { applyRuntimeReports } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const { WPT_REVISION } = await import('./official-manifest.mjs');
  const source='dom/nodes/DOMImplementation-createHTMLDocument.html', url='/'+source;
  const resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={outputSuppressed:true,file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  for (const engine of ['browserEnv','npm']) for (const status of [0,1]) {
    const result={...item,results:[{name:'a',status}],classicHost:nativeClassicReceipt()};
    const reports={browserEnv:make('browserEnv',[]),npm:make('npm',[]),chrome:make('chrome',[item])};
    reports[engine]=make(engine,[result]);
    let report=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],reports,expected);
    assert.equal(report.records.find(row=>row.engine===engine).category,'runtime-classic-host-needs-confirmation');
    delete result.classicHost;
    report=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],reports,expected);
    assert.equal(report.records.find(row=>row.engine===engine).category,'runtime-unverified');
  }
});


test('native event subclass stays uncovered', async () => {
  const { applyRuntimeReports } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const { WPT_REVISION } = await import('./official-manifest.mjs');
  const source='dom/events/Event-subclasses-constructors.html', url='/'+source;
  const resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  for (const engine of ['browserEnv']) for (const status of [0,1]) {
    const result={...item,results:[{name:'a',status}],classicHost:nativeClassicReceipt()};
    const reports={browserEnv:make('browserEnv',[]),npm:make('npm',[]),chrome:make('chrome',[item])};
    reports[engine]=make(engine,[result]);
    let report=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],reports,expected);
    assert.equal(report.records.find(row=>row.engine===engine).category,'runtime-classic-host-needs-confirmation');
    delete result.classicHost;
    report=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],reports,expected);
    assert.equal(report.records.find(row=>row.engine===engine).category,'runtime-unverified');
  }
});


test('runtime MessageChannel evidence is required and stays uncovered', async () => {
  const { applyRuntimeReports } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const { WPT_REVISION } = await import('./official-manifest.mjs');
  const source='dom/events/Event-dispatch-order-at-target.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  const run=npm=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[{...item,classicHost:{model:'preparsed-document-output-suppressed',messageChannelProvider:'native-paired-ports',transfer:'arraybuffer-and-guarded-ports',queuedCrossRealm:'not-probed',queuedTransferredPorts:'not-probed',queueBudget:'post-serialization'}}]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected);
  assert.equal(run(item).records.find(record=>record.engine==='npm').category,'runtime-unverified');
  assert.equal(run({...item,windowHost:{model:'split-vm-global-real-window'}}).records.find(record=>record.engine==='npm').category,'runtime-unverified');
  assert.equal(run({...item,windowHost:{model:'split-vm-global-real-window',messageChannelProvider:'npm-runtime-message-channel'}}).records.find(record=>record.engine==='npm').category,'runtime-unverified');
  for(const status of [0,1]) assert.equal(run({...item,windowHost:{model:'split-vm-global-real-window',messageChannelProvider:'npm-runtime-message-channel-bindings-v2'},results:[{name:'a',status}]}).records.find(record=>record.engine==='npm').category,'runtime-window-host-needs-confirmation');
});


test('single-test error forwarding requires evidence and stays uncovered', async () => {
  const { applyRuntimeReports } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const { WPT_REVISION } = await import('./official-manifest.mjs');
  const source='dom/events/Event-stopImmediatePropagation.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  const run=npm=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[item]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected);
  assert.equal(run(item).records[0].category,'runtime-unverified');
  assert.equal(run({...item,windowHost:{model:'split-vm-global-real-window'}}).records[0].category,'runtime-unverified');
  for(const status of [0,1]) assert.equal(run({...item,windowHost:{model:'split-vm-global-real-window',errorForwarding:'synthetic-error-event',listenerThrowProbe:'passed'},results:[{name:'a',status}]}).records[0].category,'runtime-window-host-needs-confirmation');
});


test('touch feature branch stays uncovered and needs evidence', async () => {
  const { applyRuntimeReports } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const { WPT_REVISION } = await import('./official-manifest.mjs');
  const source='dom/nodes/Document-createEvent-touchevent.window.js',url='/dom/nodes/Document-createEvent-touchevent.window.html',resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  const run=npm=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[item]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected);
  assert.equal(run(item).records.find(r=>r.engine==='npm').category,'runtime-unverified');
  assert.equal(run({...item,windowHost:{model:'split-vm-global-real-window'}}).records.find(r=>r.engine==='npm').category,'runtime-unverified');
  for(const touchFeature of [true,false]) for(const status of [0,1]) assert.equal(run({...item,windowHost:{model:'split-vm-global-real-window',touchFeature},results:[{name:'a',status}]}).records.find(r=>r.engine==='npm').category,'runtime-window-host-needs-confirmation');
});


test('generated title cases stay uncovered for both hosts', async () => {
  const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');
  const {WPT_REVISION}=await import('./official-manifest.mjs');
  const source='dom/events/Event-constructors.any.js',url='/dom/events/Event-constructors.any.html',resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  const evidence={model:'generated-title',title:'Event constructors',eventTypeErrorMatchesVm:false};
  const run=(npm,native)=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[native]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected);
  assert.equal(run(item,{...item,windowHost:evidence}).records.find(x=>x.engine==='npm').category,'runtime-unverified');
  assert.equal(run({...item,windowHost:evidence},item).records.find(x=>x.engine==='browserEnv').category,'runtime-unverified');
  for(const status of [0,1]) {const adapted={...item,windowHost:evidence,results:[{name:'a',status}]}; assert.equal(run(adapted,adapted).records[0].category,'runtime-window-host-needs-confirmation');}
});


test('signal listener results stay uncovered with evidence', async () => {
  const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs'); const {WPT_REVISION}=await import('./official-manifest.mjs');
  const source='dom/events/AddEventListenerOptions-signal.any.js',url='/dom/events/AddEventListenerOptions-signal.any.html',resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  const run=npm=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[item]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected).records.find(row=>row.engine==='npm');
  assert.equal(run(item).category,'runtime-unverified');
  for(const status of [0,1]) assert.equal(run({...item,windowHost:SAME_REALM_SIGNAL_EVIDENCE,results:[{name:'a',status}]}).category,'runtime-window-host-needs-confirmation');
});


test('handleEvent lookup stays uncovered with evidence', async () => {
  const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');
  const source='dom/events/event-global-set-before-handleEvent-lookup.window.js',url='/dom/events/event-global-set-before-handleEvent-lookup.window.html',resources=ownedGlobalReceipt(source).resources;
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const make=(engine,rows)=>({engine,...(engine==='npm'?{domConformance:'chrome-158'}:{}),scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  const run=npm=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[item]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected).records.find(row=>row.engine==='npm');
  assert.equal(run(item).category,'runtime-unverified');
  assert.equal(run({...item,windowHost:{model:'split-vm-global-real-window',windowBinding:'runtime-window',listenerThrowProbe:'passed'}}).category,'runtime-unverified');
  for(const status of [0,1]) assert.equal(run({...item,...ownedGlobalReceipt(source),results:[{name:'a',status}]}).category,'runtime-window-host-needs-confirmation');
});


test('inert image result stays uncovered on both engines', async () => {
  const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const source='dom/nodes/ParentNode-querySelectorAll-removed-elements.html',url='/'+source,resources=removedImageResources();
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const run=(npm,native)=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[native]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected);
  const host={model:'inert-image-document',imageHost:'unavailable'};for(const engine of ['npm','browserEnv']){const missing=engine==='npm'?run(item,{...item,windowHost:host}):run({...item,windowHost:host},item);assert.equal(missing.records.find(x=>x.engine===engine).category,'runtime-unverified');}
  for(const status of [0,1]){const adapted={...item,windowHost:host,results:[{name:'a',status}]};for(const record of run(adapted,adapted).records)assert.equal(record.category,'runtime-window-host-needs-confirmation');}
});

test('old npm takeRecords report remains unverified', async () => {
  const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');
  const source='dom/nodes/MutationObserver-takeRecords.html',url='/'+source,resources={...TAKE_RECORDS_RESOURCES};
  const item={assertionHost:structuredClone(takeRecordsAssertion.receipt),file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'case',status:0}]};
  const make=(engine,reports)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'x',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?reports.map(row=>chromeDeliveryFixture(row)):reports});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  assert.equal(expected.has(`npm\0${source}\0${url}`),true);
  const result=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[]),npm:make('npm',[{...item,classicHost:nativeClassicReceipt()}]),chrome:make('chrome',[item])},expected);
  assert.equal(result.records.find(row=>row.engine==='npm').category,'runtime-unverified');
});

test('checkpointed npm takeRecords stays uncovered pending host confirmation', async () => {
  const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');
  const source='dom/nodes/MutationObserver-takeRecords.html',url='/'+source,resources={...TAKE_RECORDS_RESOURCES};
  const item={assertionHost:structuredClone(takeRecordsAssertion.receipt),file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'case',status:0}]};
  const make=(engine,reports)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'x',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?reports.map(row=>chromeDeliveryFixture(row)):reports});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  const host={model:'preparsed-document-output-suppressed',scriptCheckpoint:'node-drained-between-classic-scripts',brokenObserver:'detected'};
  const result=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[]),npm:make('npm',[{...item,classicHost:host}]),chrome:make('chrome',[item])},expected);
  assert.equal(result.records.find(row=>row.engine==='npm').category,'runtime-classic-host-needs-confirmation');
});


test('wheel sentinel result remains uncovered', async () => {
  const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const source='dom/events/event-handler-attribute-replace-preserves-passive.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  const run=native=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[native]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected).records.find(row=>row.engine==='browserEnv');
  assert.equal(run(item).category,'runtime-unverified');for(const status of [0,1])assert.equal(run({...item,windowHost:{model:'inline-handler-sentinel',body:'passed',root:'passed'},results:[{name:'a',status}]}).category,'runtime-window-host-needs-confirmation');
});


test('CustomEvent sentinel results stay uncovered', async () => {
  const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const source='dom/events/CustomEvent.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  const npmHost={...SAME_REALM_EVENT_EVIDENCE,customEventSentinel:SAME_REALM_CUSTOM_PROOF},nativeHost={model:'custom-event-sentinel',assertion:'captured-wpt-failure'};const run=(npm,native)=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[native]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected);
  assert.equal(run(item,{...item,windowHost:nativeHost}).records.find(r=>r.engine==='npm').category,'runtime-unverified');assert.equal(run({...item,windowHost:npmHost},item).records.find(r=>r.engine==='browserEnv').category,'runtime-unverified');
  for(const status of [0,1]){const results=[{name:'a',status}],a={...item,windowHost:npmHost,results},b={...item,windowHost:nativeHost,results};for(const record of run(a,b).records)assert.equal(record.category,'runtime-window-host-needs-confirmation');}
});


test('old srcElement results stay uncovered', async () => {
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const source='dom/events/event-src-element-nullable.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const report=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[item]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected);for(const engine of ['npm','browserEnv'])assert.equal(report.records.find(r=>r.engine===engine).category,'runtime-unverified');
});

test('listener assertion guard results stay uncovered', async () => {
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const source='dom/events/EventTarget-this-of-listener.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const run=native=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[native]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected).records.find(row=>row.engine==='browserEnv');assert.equal(run(item).category,'runtime-unverified');for(const status of [0,1])assert.equal(run({...item,windowHost:{model:'listener-assertion-probe',assertions:'ten-reported'},results:[{name:'a',status}]}).category,'runtime-window-host-needs-confirmation');
});

test('old window error results stay uncovered', async () => {
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const source='dom/events/window-event-restored-after-throwing-onerror.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const report=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[item]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected);for(const engine of ['npm','browserEnv'])assert.equal(report.records.find(r=>r.engine===engine).category,'runtime-unverified');
});

test('old window composed-path results stay uncovered', async () => {
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const source='dom/events/window-composed-path.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const report=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[item]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected);for(const engine of ['npm','browserEnv'])assert.equal(report.records.find(r=>r.engine===engine).category,'runtime-unverified');
});

test('old initEvent results stay uncovered', async () => {
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const source='dom/events/Event-initEvent.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const report=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[item]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected);for(const engine of ['npm','browserEnv'])assert.equal(report.records.find(r=>r.engine===engine).category,'runtime-unverified');
});


test('guarded srcElement results remain uncovered', async () => {
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const source='dom/events/event-src-element-nullable.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const npmHost={model:'src-element-assertion-probe',assertion:'failed-subtest'},nativeHost={model:'src-element-assertion-probe',assertion:'harness-error'};const run=(npm,native)=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[native]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected);for(const status of [0,1]){const results=[{name:'a',status}];for(const row of run({...item,windowHost:npmHost,results},{...item,windowHost:nativeHost,results}).records)assert.equal(row.category,'runtime-window-host-needs-confirmation');}
});

test('held batch results stay uncovered', async () => {
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');for(const source of HELD_LISTENER_SOURCES) { const url='/'+source.replace(/\.js$/,'.html'),resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const report=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[item]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected);for(const engine of ['npm','browserEnv'])assert.equal(report.records.find(r=>r.engine===engine).category,'runtime-unverified'); }
});

test('held npm-only results stay uncovered', async () => {
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');for(const source of HELD_NPM_LISTENER_SOURCES) { const url='/'+source.replace(/\.js$/,'.html'),resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const report=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[item]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected);for(const engine of ['npm'])assert.equal(report.records.find(r=>r.engine===engine).category,'runtime-unverified'); }
});

test('constructible results require guard and stay uncovered',async()=>{
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const {CONSTRUCTIBLE_SOURCE,CONSTRUCTIBLE_GUARD}=await import('./constructible-listener-guard.mjs');const source=CONSTRUCTIBLE_SOURCE,url='/dom/events/EventTarget-constructible.any.html',resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const check=host=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[{...item,...host}]),npm:make('npm',[{...item,...host}]),chrome:make('chrome',[item])},expected).records;
 for(const row of check({}))assert.equal(row.category,'runtime-unverified');
 for(const row of check({windowHost:{model:'constructible-listener-guard',assertion:CONSTRUCTIBLE_GUARD}}))assert.equal(row.category,'runtime-window-host-needs-confirmation');
});

test('guarded init event outcomes remain uncovered',async()=>{
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');
 for(const source of ['dom/events/Event-initEvent.html','dom/events/Event-init-while-dispatching.html']) {const url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const run=(npm,native)=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[native]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected);
 const npmHost=source.endsWith('Event-initEvent.html')?SAME_REALM_EVENT_EVIDENCE:{model:'split-vm-global-real-window',initAssertions:'captured-wpt-failures'},nativeHost={model:'init-event-assertion-probe',initAssertions:'captured-wpt-failures'};
 for(const status of [0,1]){const results=[{name:'a',status}];for(const row of run({...item,windowHost:npmHost,results},{...item,windowHost:nativeHost,results}).records)assert.equal(row.category,'runtime-window-host-needs-confirmation');for(const row of run({...item,results},{...item,results}).records.filter(r=>r.engine!=='chrome'))assert.equal(row.category,'runtime-unverified');}
 }
});

test('legacy activation guarded results remain uncovered',async()=>{
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const {LEGACY_ACTIVATION_SOURCE:source}=await import('./legacy-activation-sentinel.mjs');const url='/dom/events/legacy-pre-activation-behavior.window.html',resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const check=(npm,native)=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[native]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected).records;
 for(const row of check(item,item))assert.equal(row.category,'runtime-unverified');
 for(const status of [0,1]){const results=[{name:'a',status}],base={model:'legacy-activation-sentinel',assertion:'captured-wpt-failure'};for(const row of check({...item,results,windowHost:{...base,binding:'split-vm-global'}},{...item,results,windowHost:{...base,binding:'native-window'}}))assert.equal(row.category,'runtime-window-host-needs-confirmation');}
});

test('cancelBubble results require guard and stay uncovered',async()=>{
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const {CANCEL_SOURCE,CANCEL_GUARD}=await import('./cancel-bubble-guard.mjs');const source=CANCEL_SOURCE,url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const check=host=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[{...item,...host}]),npm:make('npm',[{...item,...host}]),chrome:make('chrome',[item])},expected).records;for(const row of check({}))assert.equal(row.category,'runtime-unverified');for(const row of check({windowHost:{model:'cancel-bubble-guard',assertion:CANCEL_GUARD}}))assert.equal(row.category,'runtime-window-host-needs-confirmation');
});

test('capture listener results require guard and stay uncovered',async()=>{
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const {CAPTURE_SOURCE,CAPTURE_GUARD}=await import('./capture-listener-guard.mjs');const source=CAPTURE_SOURCE,url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const check=host=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[{...item,...host}]),npm:make('npm',[{...item,...host}]),chrome:make('chrome',[item])},expected).records;for(const row of check({}))assert.equal(row.category,'runtime-unverified');for(const row of check({windowHost:{model:'capture-listener-guard',assertion:CAPTURE_GUARD}}))assert.equal(row.category,'runtime-window-host-needs-confirmation');
});

test('pre-stopped event proof remains uncovered',async()=>{
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const {PRESTOP_SOURCES,PRESTOP_MODEL}=await import('./prestopped-sentinel.mjs');
 for(const source of PRESTOP_SOURCES){const url='/'+source,resources=source===CANCELED_SOURCE?{...CANCELED_RESOURCES}:{[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const check=host=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[{...item,...host}]),npm:make('npm',[{...item,...host,...(source===CANCELED_SOURCE?{assertionHost:structuredClone(canceledAssertion.receipt)}:{})}]),chrome:make('chrome',[item])},expected).records;for(const row of check({}))assert.equal(row.category,'runtime-unverified');for(const row of check({windowHost:{model:PRESTOP_MODEL}}))assert.equal(row.category,'runtime-window-host-needs-confirmation');}
});

test('native signal results need the new guard and remain uncovered',async()=>{
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const {SIGNAL_GUARD_SOURCE,SIGNAL_GUARD}=await import('./signal-listener-guard.mjs');const source=SIGNAL_GUARD_SOURCE,url='/dom/events/AddEventListenerOptions-signal.any.html',resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const check=host=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[{...item,...host}]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected).records.find(row=>row.engine==='browserEnv');assert.equal(check({}).category,'runtime-unverified');assert.equal(check({windowHost:{model:'signal-listener-guard',assertion:SIGNAL_GUARD}}).category,'runtime-window-host-needs-confirmation');
});
test('guarded window path stays uncovered',async()=>{const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const source='dom/events/window-composed-path.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const run=(npm,native)=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[native]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected);for(const status of [0,1]){const results=[{name:'a',status}];for(const row of run({...item,windowHost:{model:'window-foo-assertion-v1',assertion:'failed-subtest'},results},{...item,windowHost:{model:'window-foo-assertion-v1',assertion:'harness-error'},results}).records)assert.equal(row.category,'runtime-window-host-needs-confirmation');for(const row of run({...item,results},{...item,results}).records.filter(r=>r.engine!=='chrome'))assert.equal(row.category,'runtime-unverified');}});

test('npm listener this results require guard and stay uncovered',async()=>{const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const {THIS_SOURCE,THIS_GUARD}=await import('./npm-listener-this-guard.mjs');const source=THIS_SOURCE,url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const check=host=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[item]),npm:make('npm',[{...item,...host}]),chrome:make('chrome',[item])},expected).records.find(row=>row.engine==='npm');assert.equal(check({}).category,'runtime-unverified');assert.equal(check({windowHost:{model:'listener-this-assertion-probe',assertion:THIS_GUARD}}).category,'runtime-window-host-needs-confirmation');});
test('tagName parser outcomes stay uncovered',async()=>{const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const source='dom/nodes/Element-tagName.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const run=(npm,native)=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[native]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected);for(const status of [0,1]){const results=[{name:'a',status}];for(const row of run({...item,windowHost:{model:'tagname-domparser-present-v1'},results},{...item,windowHost:{model:'tagname-domparser-present-v1'},results}).records)assert.equal(row.category,'runtime-window-host-needs-confirmation');for(const row of run({...item,results},{...item,results}).records.filter(r=>r.engine!=='chrome'))assert.equal(row.category,'runtime-unverified');}});

test('native touch feature stays uncovered',async()=>{const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const source='dom/nodes/Document-createEvent-touchevent.window.js',url='/dom/nodes/Document-createEvent-touchevent.window.html',resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const run=native=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[native]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected);for(const status of [0,1])for(const touchFeature of [true,false]){const results=[{name:'a',status}];assert.equal(run({...item,windowHost:{model:'native-touch-feature-v1',touchFeature},results}).records.find(r=>r.engine==='browserEnv').category,'runtime-window-host-needs-confirmation');assert.equal(run({...item,results}).records.find(r=>r.engine==='browserEnv').category,'runtime-unverified');}});

test('guarded native window error remains uncovered',async()=>{const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const source='dom/events/window-event-restored-after-throwing-onerror.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const run=native=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[native]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected);for(const status of [0,1]){const results=[{name:'a',status}];assert.equal(run({...item,windowHost:{model:'native-nested-window-error-v1',assertion:'captured-wpt-failure'},results}).records.find(r=>r.engine==='browserEnv').category,'runtime-window-host-needs-confirmation');assert.equal(run({...item,results}).records.find(r=>r.engine==='browserEnv').category,'runtime-unverified');}});

test('classList observer outcomes stay uncovered',async()=>{const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const source='dom/nodes/Element-classlist.html',url='/'+source,resources=nodeMainUnitFixture(source).resources;const item={outputSuppressed:true,file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const run=(npm,native)=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[native]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected);for(const status of [0,1]){const results=[{name:'a',status}],classicHost={model:'preparsed-document-output-suppressed'};for(const row of run({...item,...nodeMainUnitFixture(source),classicHost,results},{...item,windowHost:{model:'classlist-observer-records-v1'},classicHost,results}).records)assert.equal(row.category,'runtime-window-host-needs-confirmation');for(const row of run({...item,classicHost,results},{...item,classicHost,results}).records.filter(r=>r.engine!=='chrome'))assert.equal(row.category,'runtime-unverified');}});
test('detached activation remains uncovered',async()=>{const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const source='dom/events/Event-dispatch-detached-input-and-change.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const run=(npm,native)=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[native]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected);for(const status of [0,1]){const results=[{name:'a',status}];for(const row of run({...item,windowHost:{model:'attached-input-activation-v1'},results},{...item,windowHost:{model:'attached-input-activation-v1'},results}).records)assert.equal(row.category,'runtime-window-host-needs-confirmation');for(const row of run({...item,results},{...item,results}).records.filter(r=>r.engine!=='chrome'))assert.equal(row.category,'runtime-unverified');}});

test('native cloneNode outcomes remain uncovered', async () => {
  const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');
  const source='dom/nodes/Node-cloneNode.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={outputSuppressed:true,file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  const run=native=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[native]),npm:make('npm',[item]),chrome:make('chrome',[item])},expected).records.find(r=>r.engine==='browserEnv');
  for(const status of [0,1]){const results=[{name:'a',status}];assert.equal(run({...item,results}).category,'runtime-unverified');assert.equal(run({...item,results,classicHost:nativeClassicReceipt()}).category,'runtime-classic-host-needs-confirmation');}
});

test('npm XML clone results remain uncovered',async()=>{
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const {XML_CLONE_SOURCE:source,XML_CLONE_MODEL:model}=await import('./cohorts/npm-xml-clone.mjs');const url='/'+source.replace(/\.js$/,'.html'),resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
 const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));const check=npm=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[item]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected).records.find(row=>row.engine==='npm');
 for(const status of [0,1]){const results=[{name:'a',status}];assert.equal(check({...item,results}).category,'runtime-unverified');assert.equal(check({...item,results,windowHost:{model}}).category,'runtime-window-host-needs-confirmation');}
});

test('range load results need exact host evidence and remain uncovered', async () => {
  const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs'); const {WPT_REVISION}=await import('./official-manifest.mjs');
  const {rangeLoadHost,RANGE_LOAD_CASES}=await import('./range-load-evidence.mjs');
  const source=RANGE_LOAD_CASES[0],url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
  const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
  for(const engine of ['npm','browserEnv']) for(const status of [0,1]) {
    const run=loadHost=>{const reports={browserEnv:make('browserEnv',[]),npm:make('npm',[]),chrome:make('chrome',[{...item,browserVersion:'158.0.8127.88'}])};reports[engine]=make(engine,[{...item,loadHost,results:[{name:'a',status}]}]);return applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],reports,expected).records.find(row=>row.engine===engine).category;};
    assert.equal(run(undefined),'runtime-unverified');assert.equal(run(rangeLoadHost(engine,source,engine==='browserEnv'?nativeLoadReceipt():undefined)),'runtime-synthetic-range-load-needs-confirmation');
  }
});

test('held observable passive saved pass and failure remain unverified',async()=>{
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');
 const source='dom/observable/tentative/observable-event-target.window.js',url='/'+source.replace(/\.js$/,'.html'),resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
 const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'passive',status:0}]};
 const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
 const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
 for(const engine of ['npm','browserEnv']) for(const status of [0,1]){
  const reports={browserEnv:make('browserEnv',[]),npm:make('npm',[]),chrome:make('chrome',[{...item,browserVersion:'158.0.8127.88'}])};reports[engine]=make(engine,[{...item,results:[{name:'passive',status}]}]);
  const output=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],reports,expected);assert.equal(output.records.find(r=>r.engine===engine).category,'runtime-unverified');
 }
});

test('guarded observable passive pass and failure remain uncovered',async()=>{
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const {OBSERVABLE_PASSIVE_SOURCE:source,OBSERVABLE_PASSIVE_GUARD:assertion}=await import('./observable-passive-guard.mjs');
 const url='/'+source.replace(/\.js$/,'.html'),resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)},item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'passive',status:0}]};
 const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
 for(const engine of ['npm','browserEnv'])for(const status of [0,1])for(const host of [undefined,{model:'observable-passive-guard',assertion:'bad'},{model:'observable-passive-guard',assertion}]){
  const reports={browserEnv:make('browserEnv',[]),npm:make('npm',[]),chrome:make('chrome',[{...item,browserVersion:'158.0.8127.88'}])};reports[engine]=make(engine,[{...item,windowHost:host,results:[{name:'passive',status}]}]);const out=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],reports,expected);assert.equal(out.records.find(x=>x.engine===engine).category,engine==='browserEnv'&&host?.assertion===assertion?'runtime-window-host-needs-confirmation':'runtime-unverified');
 }
});


test('held observable map saved pass and failure remain unverified',async()=>{
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');
 const source='dom/observable/tentative/observable-map.any.js',url='/'+source.replace(/\.js$/,'.html'),resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
 const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'passive',status:0}]};
 const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
 const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
 for(const engine of ['npm','browserEnv']) for(const status of [0,1]){
  const reports={browserEnv:make('browserEnv',[]),npm:make('npm',[]),chrome:make('chrome',[{...item,browserVersion:'158.0.8127.88'}])};reports[engine]=make(engine,[{...item,results:[{name:'passive',status}]}]);
  const output=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],reports,expected);assert.equal(output.records.find(r=>r.engine===engine).category,'runtime-unverified');
 }
});


test('guarded observable map pass and failure remain uncovered',async()=>{
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const {OBSERVABLE_MAP_SOURCE:source,OBSERVABLE_MAP_GUARD:assertion}=await import('./observable-map-guard.mjs');
 const url='/'+source.replace(/\.js$/,'.html'),resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)},item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'passive',status:0}]};
 const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
 for(const engine of ['npm','browserEnv'])for(const status of [0,1])for(const host of [undefined,{model:'observable-map-guard',assertion:'bad'},{model:'observable-map-guard',assertion}]){
  const reports={browserEnv:make('browserEnv',[]),npm:make('npm',[]),chrome:make('chrome',[{...item,browserVersion:'158.0.8127.88'}])};reports[engine]=make(engine,[{...item,windowHost:host,results:[{name:'passive',status}]}]);const out=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],reports,expected);assert.equal(out.records.find(x=>x.engine===engine).category,engine==='browserEnv'&&host?.assertion===assertion?'runtime-window-host-needs-confirmation':'runtime-unverified');
 }
});

test('npm textContent pass and failure remain uncovered',async()=>{
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');const {NPM_TEXTCONTENT:source}=await import('./cohorts/npm-textcontent.mjs');
 const url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)},item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}]};
 const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
 for(const status of [0,1])for(const host of [undefined,{model:'preparsed-document-output-suppressed'}]){const reports={browserEnv:make('browserEnv',[]),npm:make('npm',[{...item,classicHost:host,results:[{name:'a',status}]}]),chrome:make('chrome',[{...item,browserVersion:'158.0.8127.88'}])};const out=applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],reports,expected);assert.equal(out.records.find(x=>x.engine==='npm').category,host?'runtime-classic-host-needs-confirmation':'runtime-unverified');}
});

test('npm interface precreated load evidence remains uncovered', async()=>{
 const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {WPT_REVISION}=await import('./official-manifest.mjs');
 const source='dom/interface-objects.html',url='/'+source,resources={[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
 const item={file:source,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'a',status:0}],windowHost:{model:'split-vm-global-real-window'}};
 const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
 const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${source}\0${url}`,resources]));
 const run=npm=>applyRuntimeReports({records:[]},[{source,url,type:'testharness'}],{browserEnv:make('browserEnv',[]),npm:make('npm',[npm]),chrome:make('chrome',[item])},expected);
 assert.ok(run(item).records.some(row=>row.engine==='npm'&&row.category==='runtime-unverified'));
 for(const status of [0,1]) assert.ok(run({...item,loadHost:{model:'npm-interface-precreated-load-v1'},results:[{name:'a',status}]}).records.some(row=>row.engine==='npm'&&row.category==='runtime-precreated-load-needs-confirmation'));
});
