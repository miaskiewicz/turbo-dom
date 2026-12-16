import {ownedGlobalReceipt} from './test-support/owned-global-receipt.mjs';
import {nodeMainUnitFixture} from './test-support/node-main-unit-fixture.mjs';
import {nativeLoadReceipt} from './test-support/native-load-receipt.mjs';
import { chromeDeliveryFixture } from './test-support/chrome-delivery-fixture.mjs';
import { SAME_REALM_SIGNAL_EVIDENCE } from './npm-event-same-realm.mjs';
import { SAME_REALM_EVENT_EVIDENCE } from './npm-event-same-realm.mjs';
import { HELD_LISTENER_SOURCES, HELD_NPM_LISTENER_SOURCES } from './listener-held.mjs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { batteryOutcome, dispatch, hasTrackedServerHeaders, isReviewedAsync, unsupportedCapability, unsupportedServerFeatures } from './test-support/native-assertion-unit-adapters.mjs';
const support = { npm:'reviewed', chrome:'reviewed', browserEnv:'reviewed' };
const tools = { chrome:'/chrome',playwright:'/pw',probe:'/probe',documentProbe:'/document',asyncProbe:'/async' };
test('dispatch keeps engines, formats and unsupported rows separate', () => {
  const html = { source:'dom/example.html',url:'/dom/example.html',support };
  assert.equal(dispatch(html,'npm',tools).script, 'worker.mjs');
  assert.equal(dispatch(html,'chrome',tools).script, 'chrome-worker.mjs');
  assert.equal(dispatch(html,'browserEnv',tools), null);
  const blank = { source:'dom/events/CustomEvent.html',url:'/dom/events/CustomEvent.html',support };
  assert.equal(dispatch(blank,'browserEnv',tools).script, 'events-document-worker.mjs');
  assert.equal(dispatch(blank,'browserEnv',{probe:'/probe'}).script, 'browser-env-worker.mjs');
  assert.equal(dispatch(html,'browserEnv',tools,['dom/example.html']).script, 'nodes-document-worker.mjs');
  const js = { source:'dom/example.window.js',url:'/dom/example.window.html',support };
  assert.equal(dispatch(js,'npm',tools).script, 'nodes-generated-worker.mjs');
  assert.equal(dispatch(js,'chrome',tools).script, 'generated-chrome-worker.mjs');
  assert.equal(dispatch(js,'browserEnv',tools).script, 'browser-env-generated.mjs');
  assert.equal(dispatch({...html,support:{...support,npm:'unsupported'}},'npm',tools), null);
  assert.equal(dispatch({...html,url:'/dom/example.html?q=1'},'npm',tools), null);
  assert.equal(dispatch(html,'chrome',{}), null);
  const xml = { source:'dom/example.xhtml',url:'/dom/example.xhtml',support };
  assert.equal(dispatch(xml,'chrome',tools).script, 'xml-chrome-worker.mjs');
  assert.equal(dispatch(xml,'npm',tools), null);
});

test('preflight rejects dynamic and async resource dependencies', () => {
  for (const source of ["<iframe src='x'>", "fetch('/x')", "promise_test(()=>{})", "document.write('x')", "document.createElement('script')", "<link rel=stylesheet href=x>", "<?xml-stylesheet href='x'?>", "<base href='/x/'>", "background:url(x.png)"]) assert.ok(unsupportedCapability(source), source);
  assert.equal(unsupportedCapability('<script>test(()=>{}, \"ordinary\")</script>'), null);
});

test('timeouts, not-run tests and failed preconditions remain incomplete', () => {
  for (const status of [2,3,4]) assert.equal(batteryOutcome({complete:{status:0},results:[{status}]}),'incomplete');
  assert.equal(batteryOutcome({complete:{status:0},results:[{status:0}]}),'complete');
  assert.equal(batteryOutcome({outcome:'unsupported',results:[]}),'unsupported');
});

test('async exception is limited to the exact reviewed Chrome blob and URL', () => {
  const row={source:'dom/abort/timeout.any.js',url:'/dom/abort/timeout.any.html'};
  assert.equal(isReviewedAsync(row,'chrome',Buffer.from('different source')),false);
  assert.equal(isReviewedAsync(row,'npm',Buffer.from('different source')),false);
  assert.equal(unsupportedCapability('promise_test(()=>{})',{allowAsync:true}),null);
  assert.ok(unsupportedCapability('fetch(\"x\")',{allowAsync:true}));
});

test('server-dependent fixtures stay unsupported', () => {
  assert.equal(unsupportedServerFeatures('dom/a.https.html',false),true);
  assert.equal(unsupportedServerFeatures('dom/a.sub.html',false),true);
  assert.equal(unsupportedServerFeatures('dom/a.html',true),true);
  assert.equal(unsupportedServerFeatures('dom/a.html',false),false);
});

test('tracked source, variant and inherited response headers are detected', () => {
  const row={source:'dom/x/test.any.js',url:'/dom/x/test.any.html'};
  for(const name of ['dom/x/test.any.js.headers','dom/x/test.any.html.headers','dom/__dir__.headers','__dir__.headers']) assert.equal(hasTrackedServerHeaders(row,new Set([name])),true);
  assert.equal(hasTrackedServerHeaders(row,new Set()),false);
});

test('reviewed XPath uses authored document probe', () => {
  const row={source:'domxpath/fn-id.html',url:'/domxpath/fn-id.html',support:{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'}};
  assert.equal(dispatch(row,'browserEnv',{probe:'/probe',documentProbe:'/doc'}).script,'browser-env-document.mjs');
  assert.equal(dispatch(row,'browserEnv',{probe:'/probe'}),null);
});

test('expanded XPath authored fixtures select the document worker', () => {
  const row={source:'domxpath/booleans.html',url:'/domxpath/booleans.html',support:{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'}};
  assert.equal(dispatch(row,'browserEnv',{probe:'/probe',documentProbe:'/doc'}).script,'browser-env-document.mjs');
});

test('reviewed authored event fixtures select the event document worker', () => {
  const row={source:'dom/events/Event-type.html',url:'/dom/events/Event-type.html',support:{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'}};
  assert.equal(dispatch(row,'browserEnv',{probe:'/probe',documentProbe:'/doc'}).script,'events-document-worker.mjs');
  assert.equal(dispatch(row,'browserEnv',{probe:'/probe'}),null);
});

test('load-driven Range cases select load-aware worker', () => {
  const row={source:'dom/ranges/Range-intersectsNode-2.html',url:'/dom/ranges/Range-intersectsNode-2.html',support:{npm:'unreviewed',browserEnv:'reviewed',chrome:'reviewed'}};
  assert.equal(dispatch(row,'browserEnv',{probe:'/probe',documentProbe:'/doc'}).script,'ranges-load-worker.mjs');
  assert.equal(dispatch(row,'browserEnv',{probe:'/probe'}),null);
});

test('reviewed native async fixtures require their separate task probe', () => {
  const row={source:'dom/abort/timeout.any.js',url:'/dom/abort/timeout.any.html',support:{npm:'unsupported',browserEnv:'reviewed',chrome:'reviewed'}};
  assert.equal(dispatch(row,'browserEnv',{probe:'/sync',asyncProbe:'/async'}).script,'browser-env-async.mjs');
  assert.equal(dispatch(row,'browserEnv',{probe:'/sync'}),null);
});

test('adapter timeout is retained as a timeout', () => {
  assert.equal(batteryOutcome({ outcome: 'timeout', results: [] }), 'timeout');
});

test('reviewed dedicated worker routes only to Chrome', () => {
  const row = { source:'dom/events/Event-constructors.any.js', url:'/dom/events/Event-constructors.any.worker.html', support:{ npm:'unsupported', browserEnv:'unsupported', chrome:'reviewed' } };
  const tools = { chrome:'/chrome', playwright:'/playwright', probe:'/probe' };
  assert.equal(dispatch(row, 'chrome', tools).script, 'dedicated-worker.mjs');
  assert.equal(dispatch(row, 'browserEnv', tools), null);
  assert.equal(dispatch(row, 'npm', tools), null);
  assert.equal(dispatch({ ...row, url: row.url + '?x=1' }, 'chrome', tools), null);
});

test('only exact reviewed synchronous event sources permit async_test', async () => {
  const { isReviewedSynchronousEvent } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const { readFileSync } = await import('node:fs');
  const file = 'dom/events/Event-init-while-dispatching.html';
  const row = { source:file, url:'/' + file, support:{npm:'reviewed', browserEnv:'reviewed', chrome:'reviewed'} };
  assert.equal(dispatch(row, 'browserEnv', {documentProbe:'/probe'}).script, 'events-synchronous-async-worker.mjs');
  assert.equal(isReviewedSynchronousEvent(row, Buffer.from('async_test()')), false);
  if (process.env.WPT_ROOT) {
    const source = readFileSync(`${process.env.WPT_ROOT}/${file}`);
    assert.equal(isReviewedSynchronousEvent(row, source), true);
    assert.equal(isReviewedSynchronousEvent({ ...row, url:row.url + '?x' }, source), false);
    assert.equal(isReviewedSynchronousEvent(row, Buffer.concat([source, Buffer.from(' ')])), false);
  }
});

test('preflight reports missing tracked sources without executing a fixture', async () => {
  const { preflightResource } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const row = { source:'dom/nonexistent.html', url:'/dom/nonexistent.html' };
  const result = preflightResource('/nonexistent', row, 'chrome', new Set());
  assert.equal(result.status, 'error');
  assert.ok(result.reason);
});

test('special async routes remain exact and engine scoped', async () => {
  const { readFileSync } = await import('node:fs');
  const { SOURCE: passive } = await import('./events-passive-npm.mjs');
  const { SOURCE: abort } = await import('./abort-any-window.mjs');
  const tools = { chrome:'/chrome', playwright:'/playwright', asyncProbe:'/async' };
  const row = source => ({ source, url:`/${source.replace(/\.js$/, '.html')}`, support:{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'} });
  assert.equal(dispatch(row(passive), 'npm', tools).script, 'events-passive-npm.mjs');
  assert.equal(dispatch(row(abort), 'chrome', tools).script, 'abort-any-window.mjs');
  assert.equal(dispatch(row(abort), 'browserEnv', tools).script, 'abort-any-window.mjs');
  if (process.env.WPT_ROOT) {
    const bytes = readFileSync(`${process.env.WPT_ROOT}/${passive}`);
    assert.equal(isReviewedAsync(row(passive), 'npm', bytes), true);
    assert.equal(isReviewedAsync(row(passive), 'npm', Buffer.concat([bytes, Buffer.from(' ')])), false);
    const { preflightResource } = await import('./test-support/native-assertion-unit-adapters.mjs');
    const result = preflightResource(process.env.WPT_ROOT, row(abort), 'chrome', new Set());
    assert.equal(result.status, 'ready', result.reason);
    assert.ok(result.resources['dom/abort/resources/abort-signal-any-tests.js']);
  }
});

test('staged frame evidence must match the reviewed fixture', async () => {
  const { validFrameEvidence } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const plan = { ids:[null,'a'], named:['a'] };
  const host = { model:'native-same-origin-blank-frame', frames:[{id:null,replaced:true},{id:'a',replaced:false}], namedGlobals:['a'] };
  assert.equal(validFrameEvidence(host, plan), true);
  assert.equal(validFrameEvidence(undefined, plan), false);
  assert.equal(validFrameEvidence({...host, namedGlobals:[]}, plan), false);
  assert.equal(validFrameEvidence({...host, frames:[{id:null,replaced:'yes'}]}, plan), false);
});

test('only exact reviewed inert frames pass frame preflight', {skip:!process.env.WPT_ROOT}, async () => {
  const { preflightResource } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const { BLOBS } = await import('./frame-realm-document.mjs');
  const tools = {documentProbe:'/probe'};
  for (const source of Object.keys(BLOBS)) {
    const row = {source, url:'/'+source, support:{npm:'unsupported',browserEnv:'reviewed',chrome:'reviewed'}};
    assert.equal(dispatch(row,'browserEnv',tools).script,'frame-realm-document.mjs');
    assert.equal(preflightResource(process.env.WPT_ROOT,row,'browserEnv',new Set()).status,'ready');
    assert.notEqual(preflightResource(process.env.WPT_ROOT,{...row,url:row.url+'?x'},'browserEnv',new Set()).status,'ready');
  }
  assert.equal(unsupportedCapability('<iframe src="https://example.test"></iframe>'), 'external, base or nested browsing resource');
});

test('only exact reviewed src-less image fixture passes preflight', {skip:!process.env.WPT_ROOT}, async () => {
  const { preflightResource } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const source='dom/nodes/ParentNode-querySelector-attribute-change.html';
  const row={source,url:'/'+source};
  for (const engine of ['npm','browserEnv','chrome']) assert.equal(preflightResource(process.env.WPT_ROOT,row,engine,new Set()).status,'ready');
  assert.notEqual(preflightResource(process.env.WPT_ROOT,{...row,url:row.url+'?x'},'chrome',new Set()).status,'ready');
  assert.equal(unsupportedCapability('<img src="https://example.test/a">'),'external, base or nested browsing resource');
});

test('preflight rejects modified tracked fixture or helper bytes', async () => {
  const { preflightResource } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const { mkdtempSync, mkdirSync, writeFileSync, rmSync, realpathSync } = await import('node:fs');
  const { tmpdir } = await import('node:os');
  const { join } = await import('node:path');
  const { execFileSync } = await import('node:child_process');
  const root=mkdtempSync(join(tmpdir(),'wpt-pinned-resource-'));
  const git=(...args)=>execFileSync('git',['-C',root,...args],{stdio:'ignore'});
  try {
    mkdirSync(join(root,'dom'),{recursive:true});mkdirSync(join(root,'resources'),{recursive:true});
    const fixture=join(root,'dom/a.html'),helper=join(root,'dom/helper.js');
    const html='<script src="/resources/testharness.js"></script><script src="helper.js"></script>';
    writeFileSync(fixture,html);writeFileSync(helper,'var helper=1;');writeFileSync(join(root,'resources/testharness.js'),'harness');
    git('init','-q');git('add','.');git('-c','user.name=Test','-c','user.email=test@example.test','commit','-qm','fixture');
    const row={source:'dom/a.html',url:'/dom/a.html'}, realRoot=realpathSync(root);
    const initial=preflightResource(realRoot,row,'chrome',new Set(),'HEAD');assert.equal(initial.status,'ready',initial.reason);
    writeFileSync(helper,'var helper=2;');
    assert.match(preflightResource(realRoot,row,'chrome',new Set(),'HEAD').reason,/differs from pinned revision/);
    writeFileSync(helper,'var helper=1;');writeFileSync(fixture,html+' ');
    assert.match(preflightResource(realRoot,row,'chrome',new Set(),'HEAD').reason,/differs from pinned revision/);
  } finally { rmSync(root,{recursive:true,force:true}); }
});

test('virtual result ingestion requires clock evidence', async () => {
  const { checkedBatteryOutcome, prepareBatteryReport } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const source='dom/observable/tentative/observable-every.any.js';
  const result={complete:{status:0},results:[{name:'a',status:0}]};
  assert.equal(checkedBatteryOutcome(result,'browserEnv',source),'harness-error');
  const failed={complete:{status:0},results:[{name:'failure',status:1}]};
  assert.equal(checkedBatteryOutcome(failed,'browserEnv',source),'harness-error');
  const row={source,url:'/dom/observable/tentative/observable-every.any.html',type:'testharness'};
  const report=prepareBatteryReport(failed,'browserEnv',row,{});
  assert.equal(report.outcome,'harness-error');assert.equal(report.reason,'missing virtual clock evidence');
  assert.deepEqual(report.results,[{name:'failure',status:1}]);
  assert.equal(checkedBatteryOutcome({...result,clock:'virtual'},'browserEnv',source),'complete');
  assert.equal(checkedBatteryOutcome(result,'chrome',source),'harness-error');
  const chrome=chromeDeliveryFixture({...result,file:source,variant:'/'+source.replace(/\.js$/,'.html'),resources:{[source]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)}});
  assert.equal(checkedBatteryOutcome(chrome,'chrome',source),'complete');
  assert.equal(checkedBatteryOutcome({outcome:'unsupported',results:[]},'browserEnv',source),'unsupported');
});

test('virtual and missing-clock results do not inflate ordinary totals', async () => {
  const { summarizeBatteryReports } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const source='dom/observable/tentative/observable-every.any.js';
  const totals=summarizeBatteryReports([{type:'testharness'}],[
    {file:source,outcome:'complete',complete:{status:0},clock:'virtual',results:[{status:0},{status:1}]},
    {file:source,outcome:'harness-error',results:[{status:1}]},
  ],'browserEnv');
  assert.equal(totals.pass,0);assert.equal(totals.fail,0);
  assert.equal(totals.virtualClockPass,1);assert.equal(totals.virtualClockFail,1);
});

test('virtual worker resource mismatch preserves observed failures', async () => {
  const { prepareBatteryReport } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const source='dom/observable/tentative/observable-every.any.js',row={source,url:'/dom/observable/tentative/observable-every.any.html',type:'testharness'};
  const result={clock:'virtual',complete:{status:0},resources:{[source]:'wrong'},results:[{name:'failure',status:1}]};
  const report=prepareBatteryReport(result,'browserEnv',row,{[source]:'expected'});
  assert.equal(report.outcome,'harness-error');assert.equal(report.reason,'virtual worker resource mismatch');
  assert.deepEqual(report.observedResources,{[source]:'wrong'});assert.deepEqual(report.results,result.results);
});

test('split Window results are kept out of ordinary totals', async () => {
  const { summarizeBatteryReports, checkedBatteryOutcome }=await import('./test-support/native-assertion-unit-adapters.mjs');
  const file='dom/events/Event-dispatch-bubbles-true.html';
  const report={file,outcome:'complete',complete:{status:0},results:[{name:'pass',status:0},{name:'fail',status:1}],windowHost:{model:'split-vm-global-real-window'}};
  const totals=summarizeBatteryReports([], [report], 'npm');
  assert.equal(totals.pass,0); assert.equal(totals.fail,0);
  assert.equal(totals.windowHostPass,1); assert.equal(totals.windowHostFail,1);
  delete report.windowHost;
  assert.equal(checkedBatteryOutcome(report,'npm',file),'harness-error');
});

test('npm classic evidence and resource mismatches retain failed subtests', async () => {
  const { prepareBatteryReport, summarizeBatteryReports } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const source='dom/ranges/Range-collapse.html', row={source,url:'/'+source,type:'testharness'};
  const result={complete:{status:0},results:[{name:'failure',status:1}],resources:{[source]:'wrong'},classicHost:{model:'preparsed-document-output-suppressed'}};
  const report=prepareBatteryReport(result,'npm',row,{[source]:'expected'});
  assert.equal(report.outcome,'harness-error');
  assert.equal(report.reason,'classic worker resource mismatch');
  assert.equal(report.results[0].name,'failure');
  const missing=prepareBatteryReport({...result,resources:{[source]:'expected'},classicHost:null},'npm',row,{[source]:'expected'});
  assert.equal(missing.outcome,'harness-error');
  assert.equal(missing.reason,'missing classic host evidence');
  const totals=summarizeBatteryReports([row],[missing],'npm');
  assert.equal(totals.fail,0);
  assert.equal(totals.classicHostFail,0);
});

test('frame worker resource mismatch preserves results', async () => {
  const { prepareBatteryReport } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const source='dom/nodes/moveBefore/moveBefore-dir.html',row={source,url:'/'+source,type:'testharness'};
  const result={complete:{status:0},resources:{[source]:'wrong'},results:[{name:'failure',status:1}]};
  const report=prepareBatteryReport(result,'browserEnv',row,{[source]:'expected'});
  assert.equal(report.outcome,'harness-error');assert.equal(report.reason,'frame worker resource mismatch');
  assert.deepEqual(report.observedResources,result.resources);assert.deepEqual(report.results,result.results);
});

test('named document host outcomes require matching evidence', async () => {
  const { batteryOutcome, prepareBatteryReport } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const source='dom/nodes/moveBefore/moveBefore-dir.html',row={source,url:'/'+source,type:'testharness'};
  const result={file:source,complete:{status:0},resources:{[source]:'same'},results:[{name:'pass',status:0}],frameHost:{model:'native-document-named-globals',frames:[],namedGlobals:['target','inner','dest']}};
  assert.equal(batteryOutcome(result),'complete');
  assert.equal(prepareBatteryReport(result,'browserEnv',row,result.resources).outcome,'complete');
  assert.equal(batteryOutcome({...result,frameHost:{...result.frameHost,namedGlobals:[]}}),'harness-error');
});

test('native classic resource mismatch retains failed subtests', async () => {
  const { prepareBatteryReport } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const source='dom/ranges/Range-collapse.html',row={source,url:'/'+source,type:'testharness'};
  const result={complete:{status:0},results:[{name:'failure',status:1}],resources:{[source]:'wrong'},classicHost:{model:'preparsed-document-output-suppressed'}};
  const report=prepareBatteryReport(result,'browserEnv',row,{[source]:'expected'});
  assert.equal(report.outcome,'harness-error');assert.equal(report.reason,'classic worker resource mismatch');
  assert.deepEqual(report.results,[{name:'failure',status:1}]);
});

test('generic worker resource mismatch keeps observed evidence', async () => {
  const { prepareBatteryReport } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const source='dom/example.html', row={source,url:'/'+source,type:'testharness'};
  const result={complete:{status:0},results:[{name:'pass',status:0}],resources:{[source]:'wrong'}};
  const report=prepareBatteryReport(result,'npm',row,{[source]:'expected'},true);
  assert.equal(report.outcome,'harness-error');
  assert.equal(report.reason,'worker resource mismatch');
  assert.deepEqual(report.observedResources,result.resources);
  assert.deepEqual(report.results,result.results);
});

test('npm authored wrapper requires expected resources', async () => {
  const { workerRequiresResources } = await import('./test-support/native-assertion-unit-adapters.mjs');
  for (const script of ['npm-event-same-realm-worker.mjs','worker.mjs','nodes-npm-authored-worker.mjs','chrome-worker.mjs','nodes-document-worker.mjs','events-document-worker.mjs','browser-env-document.mjs','browser-env-generated.mjs','browser-env-worker.mjs','nodes-generated-worker.mjs','ranges-load-worker.mjs','range-shadow-native-worker.mjs','xml-browser-env-worker.mjs','xml-chrome-worker.mjs','generated-chrome-worker.mjs','events-synchronous-async-worker.mjs','browser-env-async.mjs']) assert.equal(workerRequiresResources(script),true);
  assert.equal(workerRequiresResources('npm-classic-worker.mjs'),false);
});

test('OpaqueRange offset preflight exception is exact and scan-only', async () => {
  const { preflightOpaqueOffset, unsupportedCapability } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const row={source:'dom/ranges/tentative/OpaqueRange-offset.html',url:'/dom/ranges/tentative/OpaqueRange-offset.html'};
  const sample='document.createElement("iframe")';
  assert.equal(unsupportedCapability(sample),'dynamic resource element');
  assert.equal(preflightOpaqueOffset(row,sample,sample),sample);
  assert.equal(preflightOpaqueOffset({...row,url:row.url+'?x=1'},sample,sample),sample);
});

test('pinned OpaqueRange offset source alone passes its preflight exception', async t => {
  const root=process.env.WPT_TEST_ROOT;
  if (!root) return t.skip('set WPT_TEST_ROOT to the pinned checkout');
  const { readFileSync }=await import('node:fs');
  const { join }=await import('node:path');
  const { preflightOpaqueOffset, unsupportedCapability }=await import('./test-support/native-assertion-unit-adapters.mjs');
  const source='dom/ranges/tentative/OpaqueRange-offset.html',row={source,url:'/'+source};
  const authored=readFileSync(join(root,source),'utf8');
  assert.equal(unsupportedCapability(authored),'dynamic resource element');
  assert.equal(unsupportedCapability(preflightOpaqueOffset(row,authored,authored)),null);
  assert.equal(preflightOpaqueOffset(row,authored+' ',authored),authored);
  assert.equal(preflightOpaqueOffset({...row,url:row.url+'?x=1'},authored,authored),authored);
});

test('precreated load totals stay provisional even without evidence', async () => {
  const { prepareBatteryReport, summarizeBatteryReports }=await import('./test-support/native-assertion-unit-adapters.mjs');
  const source='dom/interface-objects.html',row={source,url:'/'+source,type:'testharness'};
  const result={file:source,complete:{status:0},results:[{name:'pass',status:0},{name:'fail',status:1}],resources:{[source]:'same'}};
  const missing=prepareBatteryReport(result,'browserEnv',row,result.resources);
  assert.equal(missing.outcome,'harness-error');assert.equal(missing.reason,'missing precreated load-event evidence');
  assert.deepEqual(missing.results,result.results);
  const totals=summarizeBatteryReports([row],[missing],'browserEnv');
  assert.equal(totals.pass,0);assert.equal(totals.fail,0);assert.equal(totals.loadHostPass,0);assert.equal(totals.loadHostFail,0);
});


test('inert XML base scanner exception is exact and engine scoped', {skip:!process.env.WPT_TEST_ROOT}, async () => {
  const {readFileSync}=await import('node:fs');
  const {preflightInertXmlBase,unsupportedCapability}=await import('./test-support/native-assertion-unit-adapters.mjs');
  const file='dom/nodes/Document-cloneNode-base-url-xml.window.js', row={source:file,url:'/'+file.replace(/\.js$/,'.html')};
  const source=readFileSync(`${process.env.WPT_TEST_ROOT}/${file}`,'utf8');
  assert.ok(unsupportedCapability(source));
  for(const engine of ['npm','browserEnv','chrome']) assert.equal(unsupportedCapability(preflightInertXmlBase(row,engine,source,source)),null);
  assert.equal(preflightInertXmlBase(row,'other',source,source),source);
  for(const engine of ['npm','chrome']) assert.equal(preflightInertXmlBase({...row,url:row.url+'?x'},engine,source,source),source);
  for(const engine of ['npm','chrome']) assert.equal(preflightInertXmlBase(row,engine,source+' ',source),source);
});

test('pinned XML base fixture preflights only for reviewed engines', {skip:!process.env.WPT_TEST_ROOT}, async () => {
  const {loadOfficialManifest}=await import('./official-manifest.mjs');
  const {preflightResource}=await import('./test-support/native-assertion-unit-adapters.mjs');
  const file='dom/nodes/Document-cloneNode-base-url-xml.window.js';
  const row={source:file,url:'/'+file.replace(/\.js$/,'.html'),type:'testharness'};
  const files=loadOfficialManifest(new URL('./official-dom-manifest.json',import.meta.url).pathname,process.env.WPT_TEST_ROOT);
  const tracked=new Set(files.map(item=>item.path));
  for(const engine of ['npm','browserEnv','chrome']) assert.equal(preflightResource(process.env.WPT_TEST_ROOT,row,engine,tracked).status,'ready');
});


test('generated title requires host evidence on both engines', async () => {
  const {checkedBatteryOutcome}=await import('./test-support/native-assertion-unit-adapters.mjs');
  const {SAME_REALM_EVENT_EVIDENCE}=await import('./npm-event-same-realm.mjs');
  const source='dom/events/Event-constructors.any.js',result={file:source,complete:{status:0},results:[{name:'x',status:0}]};
  for(const engine of ['npm','browserEnv']) {
    assert.equal(checkedBatteryOutcome(result,engine,source),'harness-error');
    assert.equal(checkedBatteryOutcome({...result,windowHost:engine==='npm'?SAME_REALM_EVENT_EVIDENCE:{model:'generated-title',title:'Event constructors',eventTypeErrorMatchesVm:false}},engine,source),'complete');
  }
});


test('signal listener results require host evidence', async () => {
  const {checkedBatteryOutcome}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/events/AddEventListenerOptions-signal.any.js',result={file,complete:{status:0},results:[{name:'x',status:0}]};
  assert.equal(checkedBatteryOutcome(result,'npm',file),'harness-error');
  assert.equal(checkedBatteryOutcome({...result,windowHost:SAME_REALM_SIGNAL_EVIDENCE},'npm',file),'complete');
});


test('handleEvent lookup results need host evidence', async () => {
  const {checkedBatteryOutcome}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/events/event-global-set-before-handleEvent-lookup.window.js',result={file,complete:{status:0},results:[{name:'x',status:0}]};
  assert.equal(checkedBatteryOutcome(result,'npm',file),'harness-error');
  assert.equal(checkedBatteryOutcome({...result,windowHost:{model:'split-vm-global-real-window',windowBinding:'runtime-window',listenerThrowProbe:'passed'}},'npm',file),'harness-error');
  assert.equal(checkedBatteryOutcome({...result,...ownedGlobalReceipt(file)},'npm',file),'complete');
});


test('inert image host evidence is required', async () => {
  const {checkedBatteryOutcome}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/nodes/ParentNode-querySelectorAll-removed-elements.html',result={file,complete:{status:0},results:[{name:'x',status:0}]};
  for(const engine of ['npm','browserEnv']) {assert.equal(checkedBatteryOutcome(result,engine,file),'harness-error');assert.equal(checkedBatteryOutcome({...result,windowHost:{model:'inert-image-document',imageHost:'unavailable'}},engine,file),'complete');}
});


test('only the exact removed-elements image fixture gets a preflight exception', {skip:!process.env.WPT_ROOT}, async () => {
  const {preflightResource}=await import('./test-support/native-assertion-unit-adapters.mjs');const {readFileSync}=await import('node:fs');const {removedImageSource,REMOVED_IMAGE_SOURCE}=await import('./cohorts/inert-image-node.mjs');
  const bytes=readFileSync(`${process.env.WPT_ROOT}/${REMOVED_IMAGE_SOURCE}`),row={source:REMOVED_IMAGE_SOURCE,url:'/'+REMOVED_IMAGE_SOURCE};
  assert.equal(removedImageSource(REMOVED_IMAGE_SOURCE,bytes),true);assert.equal(removedImageSource(REMOVED_IMAGE_SOURCE,Buffer.concat([bytes,Buffer.from(' ')])),false);
  for(const engine of ['npm','browserEnv','chrome']){assert.equal(preflightResource(process.env.WPT_ROOT,row,engine,new Set()).status,'ready');assert.notEqual(preflightResource(process.env.WPT_ROOT,{...row,url:row.url+'?x'},engine,new Set()).status,'ready');}
});


test('wheel handler fixture requires sentinel evidence', async () => {
  const {checkedBatteryOutcome}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/events/event-handler-attribute-replace-preserves-passive.html',row={file,complete:{status:0},results:[{name:'a',status:0}]};
  assert.equal(checkedBatteryOutcome(row,'browserEnv',file),'harness-error');
  for(const host of [{model:'inline-handler-sentinel',body:'passed'},{model:'inline-handler-sentinel',body:'passed',root:'wrong'}])assert.equal(checkedBatteryOutcome({...row,windowHost:host},'browserEnv',file),'harness-error');
  assert.equal(checkedBatteryOutcome({...row,windowHost:{model:'inline-handler-sentinel',body:'passed',root:'passed'}},'browserEnv',file),'complete');
});


test('CustomEvent fixture requires synthetic assertion evidence on both hosts', async () => {
  const {SAME_REALM_EVENT_EVIDENCE,SAME_REALM_CUSTOM_PROOF}=await import('./npm-event-same-realm.mjs');
  const {checkedBatteryOutcome}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/events/CustomEvent.html',row={file,complete:{status:0},results:[{name:'a',status:0}]};
  for(const [engine,host] of [['npm',{...SAME_REALM_EVENT_EVIDENCE,customEventSentinel:SAME_REALM_CUSTOM_PROOF}],['browserEnv',{model:'custom-event-sentinel',assertion:'captured-wpt-failure'}]]){assert.equal(checkedBatteryOutcome(row,engine,file),'harness-error');assert.equal(checkedBatteryOutcome({...row,windowHost:host},engine,file),'complete');}
});


test('old srcElement listener results are rejected on both local engines', async () => {
  const {checkedBatteryOutcome}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/events/event-src-element-nullable.html',row={file,complete:{status:0},results:[{name:'a',status:0}]};
  for(const engine of ['npm','browserEnv']){assert.equal(checkedBatteryOutcome(row,engine,file),'harness-error');assert.equal(checkedBatteryOutcome({...row,windowHost:{model:'anything'}},engine,file),'harness-error');}
});

test('listener assertion fixture needs native guard evidence', async () => {
 const {checkedBatteryOutcome}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/events/EventTarget-this-of-listener.html',row={file,complete:{status:0},results:[{name:'a',status:0}]};assert.equal(checkedBatteryOutcome(row,'browserEnv',file),'harness-error');assert.equal(checkedBatteryOutcome({...row,windowHost:{model:'listener-assertion-probe',assertions:'ten-reported'}},'browserEnv',file),'complete');
});


test('listener assertion guard gets bounded headroom for two probes', async () => {
  const {workerBudget}=await import('./test-support/native-assertion-unit-adapters.mjs');const row={source:'dom/events/EventTarget-this-of-listener.html'};
  assert.equal(workerBudget({script:'events-document-worker.mjs'},row),30000);
  assert.equal(workerBudget({script:'other.mjs'},row),15000);
  assert.equal(workerBudget({script:'events-document-worker.mjs'},{source:'dom/other.html'}),15000);
});

test('old window error listener results are rejected on both local engines', async () => {
  const {checkedBatteryOutcome}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/events/window-event-restored-after-throwing-onerror.html',row={file,complete:{status:0},results:[{name:'a',status:0}]};
  for(const engine of ['npm','browserEnv']){assert.equal(checkedBatteryOutcome(row,engine,file),'harness-error');assert.equal(checkedBatteryOutcome({...row,windowHost:{model:'anything'}},engine,file),'harness-error');}
});

test('old window composed-path listener results are rejected on both local engines', async () => {
  const {checkedBatteryOutcome}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/events/window-composed-path.html',row={file,complete:{status:0},results:[{name:'a',status:0}]};
  for(const engine of ['npm','browserEnv']){assert.equal(checkedBatteryOutcome(row,engine,file),'harness-error');assert.equal(checkedBatteryOutcome({...row,windowHost:{model:'anything'}},engine,file),'harness-error');}
});

test('old initEvent listener results are rejected on both local engines', async () => {
  const {checkedBatteryOutcome}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/events/Event-initEvent.html',row={file,complete:{status:0},results:[{name:'a',status:0}]};
  for(const engine of ['npm','browserEnv']){assert.equal(checkedBatteryOutcome(row,engine,file),'harness-error');assert.equal(checkedBatteryOutcome({...row,windowHost:{model:'anything'}},engine,file),'harness-error');}
});


test('srcElement probe evidence is engine-specific and required', async () => {
 const {checkedBatteryOutcome,workerBudget}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/events/event-src-element-nullable.html',row={file,complete:{status:0},results:[{name:'a',status:0}]};
 for(const [engine,assertion] of [['npm','failed-subtest'],['browserEnv','harness-error']]){assert.equal(checkedBatteryOutcome(row,engine,file),'harness-error');assert.equal(checkedBatteryOutcome({...row,windowHost:{model:'src-element-assertion-probe',assertion}},engine,file),'complete');assert.equal(checkedBatteryOutcome({...row,windowHost:{model:'src-element-assertion-probe',assertion:'wrong'}},engine,file),'harness-error');}
 assert.equal(workerBudget({script:'events-document-worker.mjs'},{source:file}),30000);
});

test('held listener results are rejected', async () => {
  const {checkedBatteryOutcome}=await import('./test-support/native-assertion-unit-adapters.mjs');
  for(const [files,engines] of [[HELD_LISTENER_SOURCES,['npm','browserEnv']],[HELD_NPM_LISTENER_SOURCES,['npm']]]) for(const file of files) for(const engine of engines) {
    const row={file,complete:{status:0},results:[{name:'a',status:0}]};
    assert.equal(checkedBatteryOutcome(row,engine,file),'harness-error');
    assert.equal(checkedBatteryOutcome({...row,windowHost:{model:'anything'}},engine,file),'harness-error');
  }
});


test('init event results require assertion evidence on both hosts', async () => {
 const {checkedBatteryOutcome,workerBudget}=await import('./test-support/native-assertion-unit-adapters.mjs');
 const {INIT_GUARD_SOURCES}=await import('./cohorts/init-event-sentinel.mjs');
 for (const file of INIT_GUARD_SOURCES) for(const engine of ['npm','browserEnv']) for(const status of [0,1]) {
  const row={file,complete:{status:0},results:[{name:'a',status}]};
  const model=engine==='npm'?'split-vm-global-real-window':'init-event-assertion-probe';
  const same=engine==='npm'&&file.endsWith('Event-initEvent.html');
  const host=same?SAME_REALM_EVENT_EVIDENCE:{model,initAssertions:'captured-wpt-failures'};
  assert.equal(checkedBatteryOutcome(row,engine,file),'harness-error');
  assert.equal(checkedBatteryOutcome({...row,windowHost:{...host,...(same?{listenerSentinel:'wrong'}:{initAssertions:'wrong'})}},engine,file),'harness-error');
  assert.equal(checkedBatteryOutcome({...row,windowHost:host},engine,file),'complete');
  assert.equal(workerBudget({script:'events-synchronous-async-worker.mjs'},{source:file}),30000);
 }
});

test('phase sentinel cases get bounded two-probe budgets',async()=>{
 const {workerBudget}=await import('./test-support/native-assertion-unit-adapters.mjs');
 for(const source of ['dom/events/Event-cancelBubble.html','dom/events/EventListenerOptions-capture.html']){assert.equal(workerBudget({script:'events-document-worker.mjs'},{source}),30000);assert.equal(workerBudget({script:'worker.mjs'},{source}),15000);}
 assert.equal(workerBudget({script:'events-document-worker.mjs'},{source:'dom/other.html'}),15000);
});

test('window path proof is required and has probe headroom',async()=>{const {checkedBatteryOutcome,workerBudget}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/events/window-composed-path.html';for(const [engine,assertion] of [['npm','failed-subtest'],['browserEnv','harness-error']])for(const status of [0,1]){const row={file,complete:{status:0},results:[{name:'a',status}]};assert.equal(checkedBatteryOutcome(row,engine,file),'harness-error');assert.equal(checkedBatteryOutcome({...row,windowHost:{model:'window-foo-assertion-v1',assertion}},engine,file),'complete');}assert.equal(workerBudget({script:'events-document-worker.mjs'},{source:file}),30000);});

test('tagName parser proof is required for either host',async()=>{const {checkedBatteryOutcome}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/nodes/Element-tagName.html';for(const engine of ['npm','browserEnv'])for(const status of [0,1]){const row={file,complete:{status:0},results:[{name:'a',status}]};assert.equal(checkedBatteryOutcome(row,engine,file),'harness-error');assert.equal(checkedBatteryOutcome({...row,windowHost:{model:'tagname-domparser-present-v1'}},engine,file),'complete');}});

test('native touch branch proof required',async()=>{const {checkedBatteryOutcome}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/nodes/Document-createEvent-touchevent.window.js';for(const status of [0,1]){const row={file,complete:{status:0},results:[{name:'a',status}]};assert.equal(checkedBatteryOutcome(row,'browserEnv',file),'harness-error');for(const touchFeature of [true,false])assert.equal(checkedBatteryOutcome({...row,windowHost:{model:'native-touch-feature-v1',touchFeature}},'browserEnv',file),'complete');}});

test('native window error proof required with probe headroom',async()=>{const {checkedBatteryOutcome,workerBudget}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/events/window-event-restored-after-throwing-onerror.html';for(const status of [0,1]){const row={file,complete:{status:0},results:[{name:'a',status}]};assert.equal(checkedBatteryOutcome(row,'browserEnv',file),'harness-error');assert.equal(checkedBatteryOutcome({...row,windowHost:{model:'native-nested-window-error-v1',assertion:'captured-wpt-failure'}},'browserEnv',file),'complete');assert.equal(checkedBatteryOutcome({...row,windowHost:{model:'native-nested-window-error-v1',assertion:'captured-wpt-failure'}},'npm',file),'harness-error');}assert.equal(workerBudget({script:'events-document-worker.mjs'},{source:file}),30000);});

test('classList observer proof is required for either host',async()=>{const {checkedBatteryOutcome}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/nodes/Element-classlist.html';for(const engine of ['npm','browserEnv'])for(const status of [0,1]){const row={file,outputSuppressed:true,complete:{status:0},results:[{name:'a',status}]};assert.equal(checkedBatteryOutcome(row,engine,file),'harness-error');assert.equal(checkedBatteryOutcome({...row,...(engine==='npm'?nodeMainUnitFixture(file):{windowHost:{model:'classlist-observer-records-v1'}})},engine,file),'complete');}});
test('detached activation host proof is required',async()=>{const {checkedBatteryOutcome,workerBudget}=await import('./test-support/native-assertion-unit-adapters.mjs');const {DETACHED_SOURCE:file,DETACHED_MODEL:model}=await import('./detached-activation-guard.mjs');for(const engine of ['npm','browserEnv'])for(const status of [0,1]){const row={file,complete:{status:0},results:[{name:'a',status}]};assert.equal(checkedBatteryOutcome(row,engine,file),'harness-error');assert.equal(checkedBatteryOutcome({...row,windowHost:{model}},engine,file),'complete');}assert.equal(workerBudget({script:'events-document-worker.mjs'},{source:file}),30000);});

test('native cloneNode requires classic evidence before counting results',async()=>{
  const {prepareBatteryReport}=await import('./test-support/native-assertion-unit-adapters.mjs');const source='dom/nodes/Node-cloneNode.html',row={source,url:'/'+source,type:'testharness'},resources={[source]:'a'};
  for(const status of [0,1]){const result={file:source,outputSuppressed:true,resources,complete:{status:0},results:[{name:'a',status}]};assert.equal(prepareBatteryReport(result,'browserEnv',row,resources).outcome,'harness-error');assert.equal(prepareBatteryReport({...result,classicHost:{model:'preparsed-document-output-suppressed'}},'browserEnv',row,resources).outcome,'complete');}
});

test('range synthetic load totals remain provisional and reject old evidence', async () => {
  const {prepareBatteryReport,summarizeBatteryReports}=await import('./test-support/native-assertion-unit-adapters.mjs');
  const {rangeLoadHost,RANGE_LOAD_CASES}=await import('./range-load-evidence.mjs');
  for(const engine of ['npm','browserEnv']) for(const source of RANGE_LOAD_CASES) {
    const row={source,url:'/'+source,type:'testharness'},result={file:source,complete:{status:0},results:[{name:'pass',status:0},{name:'fail',status:1}],resources:{[source]:'same'}};
    const missing=prepareBatteryReport(result,engine,row,result.resources);
    assert.equal(missing.outcome,'harness-error');assert.deepEqual(missing.results,result.results);
    const totals=summarizeBatteryReports([row],[missing],engine);
    assert.equal(totals.pass,0);assert.equal(totals.fail,0);assert.equal(totals.loadHostPass,0);assert.equal(totals.loadHostFail,0);
    assert.equal(prepareBatteryReport({...result,loadHost:rangeLoadHost(engine,source,engine==='browserEnv'?nativeLoadReceipt():undefined)},engine,row,result.resources).outcome,'complete');
  }
});

test('range load timeouts and errors retain any reported subtests', async () => {
  const {prepareBatteryReport}=await import('./test-support/native-assertion-unit-adapters.mjs');
  const {RANGE_LOAD_CASES,rangeLoadHost}=await import('./range-load-evidence.mjs');
  const source=RANGE_LOAD_CASES[0], row={source,url:'/'+source,type:'testharness'};
  for(const engine of ['npm','browserEnv']) for(const outcome of ['timeout','harness-error']) {
    const result={file:source,outcome,reason:'bounded worker stopped',complete:null,results:[{name:'prior',status:1}],resources:{[source]:'same'},loadHost:rangeLoadHost(engine,source,engine==='browserEnv'?nativeLoadReceipt():undefined)};
    const report=prepareBatteryReport(result,engine,row,result.resources);
    assert.equal(report.outcome,outcome);assert.equal(report.reason,result.reason);assert.deepEqual(report.results,result.results);
  }
});

test('held observable passive old results cannot be accepted', async()=>{
 const {checkedBatteryOutcome}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/observable/tentative/observable-event-target.window.js';
 for(const engine of ['npm','browserEnv']) for(const status of [0,1]) assert.equal(checkedBatteryOutcome({file,complete:{status:0},results:[{name:'passive',status}]},engine,file),'harness-error');
});

test('guarded observable passive totals remain provisional', async()=>{
 const {prepareBatteryReport,summarizeBatteryReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {OBSERVABLE_PASSIVE_SOURCE:source,OBSERVABLE_PASSIVE_GUARD:assertion}=await import('./observable-passive-guard.mjs');
 const row={source,url:'/'+source.replace(/\.js$/,'.html'),type:'testharness'},result={file:source,clock:'virtual',complete:{status:0},results:[{name:'pass',status:0},{name:'fail',status:1}],resources:{[source]:'same'}};
 for(const engine of ['npm','browserEnv']){
  assert.equal(prepareBatteryReport(result,engine,row,result.resources).outcome,'harness-error');
  assert.equal(prepareBatteryReport({...result,windowHost:{model:'observable-passive-guard',assertion:'bad'}},engine,row,result.resources).outcome,'harness-error');
  const valid=prepareBatteryReport({...result,windowHost:{model:'observable-passive-guard',assertion}},engine,row,result.resources);if(engine==='npm'){assert.equal(valid.outcome,'harness-error');continue;}assert.equal(valid.outcome,'complete');const totals=summarizeBatteryReports([row],[valid],engine);assert.equal(totals.pass,0);assert.equal(totals.fail,0);assert.equal(totals.windowHostPass,1);assert.equal(totals.windowHostFail,1);
 }
});


test('held observable map old results cannot be accepted', async()=>{
 const {checkedBatteryOutcome}=await import('./test-support/native-assertion-unit-adapters.mjs');const file='dom/observable/tentative/observable-map.any.js';
 for(const engine of ['npm','browserEnv']) for(const status of [0,1]) assert.equal(checkedBatteryOutcome({file,complete:{status:0},results:[{name:'passive',status}]},engine,file),'harness-error');
});


test('guarded observable map totals remain provisional', async()=>{
 const {prepareBatteryReport,summarizeBatteryReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {OBSERVABLE_MAP_SOURCE:source,OBSERVABLE_MAP_GUARD:assertion}=await import('./observable-map-guard.mjs');
 const row={source,url:'/'+source.replace(/\.js$/,'.html'),type:'testharness'},result={file:source,clock:'virtual',complete:{status:0},results:[{name:'pass',status:0},{name:'fail',status:1}],resources:{[source]:'same'}};
 for(const engine of ['npm','browserEnv']){
  assert.equal(prepareBatteryReport(result,engine,row,result.resources).outcome,'harness-error');
  assert.equal(prepareBatteryReport({...result,windowHost:{model:'observable-map-guard',assertion:'bad'}},engine,row,result.resources).outcome,'harness-error');
  const valid=prepareBatteryReport({...result,windowHost:{model:'observable-map-guard',assertion}},engine,row,result.resources);if(engine==='npm'){assert.equal(valid.outcome,'harness-error');continue;}assert.equal(valid.outcome,'complete');const totals=summarizeBatteryReports([row],[valid],engine);assert.equal(totals.pass,0);assert.equal(totals.fail,0);assert.equal(totals.windowHostPass,1);assert.equal(totals.windowHostFail,1);
 }
});

test('npm textContent suppression requires host evidence and provisional totals', async()=>{
 const {prepareBatteryReport,summarizeBatteryReports}=await import('./test-support/native-assertion-unit-adapters.mjs');const {NPM_TEXTCONTENT:source}=await import('./cohorts/npm-textcontent.mjs');
 const row={source,url:'/'+source,type:'testharness'},result={file:source,complete:{status:0},results:[{name:'pass',status:0},{name:'fail',status:1}],resources:{[source]:'same'}};
 assert.equal(prepareBatteryReport(result,'npm',row,result.resources).outcome,'harness-error');
 const good=prepareBatteryReport({...result,classicHost:{model:'preparsed-document-output-suppressed'}},'npm',row,result.resources);assert.equal(good.outcome,'complete');const totals=summarizeBatteryReports([row],[good],'npm');assert.equal(totals.pass,0);assert.equal(totals.fail,0);assert.equal(totals.classicHostPass,1);assert.equal(totals.classicHostFail,1);
});

test('non-complete reports keep rows without counting pass or fail', async () => {
  const { summarizeBatteryReports } = await import('./test-support/native-assertion-unit-adapters.mjs');
  const row={file:'dom/a.html',complete:{status:0},results:[{name:'pass',status:0},{name:'fail',status:1}]};
  for(const outcome of ['harness-error','timeout','unsupported','incomplete']) {
    const report={...row,outcome,partialResults:[{name:'extra',status:1}]};
    const totals=summarizeBatteryReports([{type:'testharness'}],[report],'browserEnv');
    assert.equal(totals.pass,0,outcome);assert.equal(totals.fail,0,outcome);
    assert.equal(report.results.length,2,outcome);assert.equal(report.partialResults.length,1,outcome);
  }
  const broken={...row,outcome:'complete',results:[...row.results,{name:'unrun',status:3}]};
  const totals=summarizeBatteryReports([{type:'testharness'}],[broken],'browserEnv');
  assert.equal(totals.complete,0);assert.equal(totals.harnessError,1);assert.equal(totals.pass,0);assert.equal(totals.fail,0);assert.equal(totals.notRunSubtests,1);
});

test('npm interface load evidence is mandatory and provisional', async()=>{
 const {prepareBatteryReport,summarizeBatteryReports}=await import('./test-support/native-assertion-unit-adapters.mjs');
 const source='dom/interface-objects.html',row={source,url:'/'+source,type:'testharness'};
 const result={file:source,complete:{status:0},results:[{name:'pass',status:0},{name:'fail',status:1}],resources:{[source]:'same'},windowHost:{model:'split-vm-global-real-window'}};
 const missing=prepareBatteryReport(result,'npm',row,result.resources);assert.equal(missing.outcome,'harness-error');assert.deepEqual(missing.results,result.results);
 assert.equal(prepareBatteryReport({...result,loadHost:{model:'old'}},'npm',row,result.resources).outcome,'harness-error');
 const valid=prepareBatteryReport({...result,loadHost:{model:'npm-interface-precreated-load-v1'}},'npm',row,result.resources);assert.equal(valid.outcome,'complete');
 const totals=summarizeBatteryReports([row],[valid],'npm');assert.equal(totals.pass,0);assert.equal(totals.fail,0);assert.equal(totals.loadHostPass,1);assert.equal(totals.loadHostFail,1);
});
