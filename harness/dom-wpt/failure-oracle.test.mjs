// Synthetic canonical metadata for consumer schema tests, not execution evidence.
import canceledAssertion from './fixtures/native-assertion-delivery-canonical.json' with {type:'json'};
import {CANCELED_SOURCE,CANCELED_RESOURCES} from './canceled-assertion-guard.mjs';
// Synthetic canonical metadata for consumer schema tests, not execution evidence.
import takeRecordsAssertion from './fixtures/native-assertion-delivery-canonical.json' with {type:'json'};
import {TAKE_RECORDS_RESOURCES} from './takerecords-assertion-guard.mjs';
import {ownedGlobalReceipt} from './test-support/owned-global-receipt.mjs';
import {nodeMainUnitFixture} from './test-support/node-main-unit-fixture.mjs';
import {nativeLoadReceipt} from './test-support/native-load-receipt.mjs';
import {CLASSIC_ASSERTION_MODEL,CLASSIC_ASSERTION_ROWS} from './npm-classic-assertion-proof.mjs';
import {nativeClassicReceipt} from './test-support/native-classic-receipt.mjs';
import { comparatorDeliveryFixtures } from './test-support/chrome-delivery-fixture.mjs';
import { observableEvidence, observableExecutedSourceSha256 } from './npm-observable-same-realm.mjs';
import { SAME_REALM_SIGNAL_EVIDENCE } from './npm-event-same-realm.mjs';
import { SAME_REALM_EVENT_EVIDENCE, SAME_REALM_CUSTOM_PROOF } from './npm-event-same-realm.mjs';
import { HELD_LISTENER_SOURCES, HELD_NPM_LISTENER_SOURCES } from './listener-held.mjs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { failureOracle as rawfailureOracle } from './failure-oracle.mjs';
function failureOracle(candidate,chrome,...rest) { comparatorDeliveryFixtures(candidate,chrome); return rawfailureOracle(candidate,chrome,...rest); }

const hash='61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97';
function pair() {
  const row={file:'dom/a.html',variant:'/dom/a.html',outcome:'complete',complete:{status:0},resources:{'dom/a.html':'a'.repeat(64)},results:[{name:'test',status:1,message:'failure'}]};
  const base=structuredClone(row);base.results[0].status=0;base.browserVersion='158.0.8127.88';
  const pair=[{engine:'browserEnv',revision:'r',scope:'dom',totals:{fail:1},reports:[row]},{engine:'chrome',revision:'r',scope:'dom',binaryHashes:{chrome:hash},reports:[base]}];
  comparatorDeliveryFixtures(...pair); return pair;
}
test('maps each exact candidate failure to pinned Chrome evidence', () => {
  const [a,b]=pair();const result=failureOracle(a,b);assert.equal(result.failures[0].controlState,'chrome-passes');assert.equal(result.failures[0].chrome.executableSha256,hash);
});
test('both engines failing needs a direct probe; missing evidence stays explicit', () => {
  let [a,b]=pair();b.reports[0].results[0].status=1;assert.equal(failureOracle(a,b).failures[0].controlState,'both-fail-needs-direct-probe');
  [a,b]=pair();b.reports[0].resources['dom/a.html']='different';assert.equal(failureOracle(a,b).failures[0].controlState,'incomplete-or-mismatched-control');
  [a,b]=pair();b.reports=[];assert.equal(failureOracle(a,b).failures[0].controlState,'missing');
});
test('rejects wrong Chrome binary and duplicate failure identities', () => {
  let [a,b]=pair();b.binaryHashes.chrome='wrong';assert.throws(()=>failureOracle(a,b));
  [a,b]=pair();a.reports[0].results.push({...a.reports[0].results[0]});assert.throws(()=>failureOracle(a,b));
});

test('missing source hashes and incomplete candidate cases are not attributed', () => {
  let [a,b]=pair();a.reports[0].resources={};b.reports[0].resources={};assert.equal(failureOracle(a,b).failures[0].controlState,'incomplete-or-mismatched-control');
  [a,b]=pair();a.reports[0].outcome='harness-error';a.totals.fail=0;const diagnostic=failureOracle(a,b);assert.equal(diagnostic.failures.length,0);assert.equal(diagnostic.incompleteFailures[0].controlState,'candidate-incomplete');
});

test('rejects a report whose declared failure count omits results', () => {
  const [a,b]=pair();a.totals.fail=0;assert.throws(()=>failureOracle(a,b));
});
test('virtual-clock failures require confirmation even when Chrome passes', () => {
  const [a,b]=pair();a.reports[0].clock='virtual';assert.equal(failureOracle(a,b).failures[0].attribution,'virtual-clock-needs-confirmation');
});
test('staged-frame failures keep host evidence and need confirmation', () => {
  const [a,b]=pair();
  a.reports[0].file=b.reports[0].file='dom/nodes/node-creation-realm.html';
  a.reports[0].resources=b.reports[0].resources={'dom/nodes/node-creation-realm.html':'a'.repeat(64)};
  a.reports[0].frameHost={model:'native-same-origin-blank-frame',frames:[{id:null,replaced:true}],namedGlobals:[]};
  const failure=failureOracle(a,b).failures[0];
  assert.equal(failure.attribution,'staged-frame-needs-confirmation');
  assert.equal(failure.candidateFrameHost.frames[0].replaced,true);
  delete a.reports[0].frameHost;
  const missing=failureOracle(a,b).failures[0];
  assert.equal(missing.attribution,'staged-frame-evidence-missing');
  assert.equal(missing.controlState,'candidate-incomplete');
});
test('classic traversal failure needs host evidence and confirmation', () => {
  const [a,b]=pair(), file='dom/traversal/NodeIterator.html';
  a.reports[0].file=b.reports[0].file=file;
  a.reports[0].resources=b.reports[0].resources={[file]:'a'.repeat(64)};
  a.reports[0].classicHost=nativeClassicReceipt();
  assert.equal(failureOracle(a,b).failures[0].attribution,'classic-host-needs-confirmation');
  delete a.reports[0].classicHost;
  assert.equal(failureOracle(a,b).failures[0].attribution,'classic-host-evidence-missing');
  assert.equal(failureOracle(a,b).failures[0].controlState,'candidate-incomplete');
});

test('expected virtual-clock route without evidence is not attributed', () => {
  const [a,b]=pair();const file='dom/observable/tentative/observable-every.any.js',variant='/dom/observable/tentative/observable-every.any.html';
  for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant=variant;report.reports[0].resources={[file]:'a'.repeat(64)};}
  const failure=failureOracle(a,b).failures[0];assert.equal(failure.attribution,'virtual-clock-evidence-missing');assert.equal(failure.controlState,'candidate-incomplete');
});

test('failure oracle accepts separate provisional virtual failure totals', () => {
  const [a,b]=pair();a.reports[0].clock='virtual';a.totals={fail:0,virtualClockFail:1};
  assert.equal(failureOracle(a,b).failures[0].attribution,'virtual-clock-needs-confirmation');
});

test('split Window failures stay provisional and require evidence', () => {
  const [a,b]=pair(), file='dom/events/Event-dispatch-bubbles-true.html';
  for(const report of [a,b]) { report.reports[0].file=file; report.reports[0].resources={[file]:'a'.repeat(64)}; }
  a.engine='npm'; a.totals={fail:0,windowHostFail:1};
  assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');
  a.reports[0].windowHost={model:'split-vm-global-real-window'};
  assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');
});

test('npm classic failures retain provisional totals and evidence', () => {
  const [a,b]=pair(),file='dom/ranges/Range-collapse.html';a.engine='npm';
  a.reports[0].file=b.reports[0].file=file;
  a.reports[0].resources=b.reports[0].resources={[file]:'a'.repeat(64)};
  a.reports[0].classicHost={model:'preparsed-document-output-suppressed',assertion:CLASSIC_ASSERTION_MODEL,assertionResults:CLASSIC_ASSERTION_ROWS};
  a.totals={fail:0,classicHostFail:1};
  assert.equal(failureOracle(a,b).failures[0].attribution,'classic-host-needs-confirmation');
  delete a.reports[0].classicHost;
  const missing=failureOracle(a,b).failures[0];
  assert.equal(missing.attribution,'classic-host-evidence-missing');
  assert.equal(missing.controlState,'candidate-incomplete');
});

test('precreated load failures require evidence and stay provisional', () => {
  const [a,b]=pair(),file='dom/interface-objects.html';
  for(const battery of [a,b]) {battery.reports[0].file=file;battery.reports[0].variant='/'+file;battery.reports[0].resources={[file]:'a'.repeat(64)};}
  a.totals={fail:0,loadHostFail:1};
  assert.equal(failureOracle(a,b).failures[0].attribution,'precreated-load-evidence-missing');
  a.reports[0].outputSuppressed=true;
  a.reports[0].loadHost={model:'precreated-load-interface-objects-v3',assertion:'captured-wpt-failure',rows:'23-names',enumeration:'counted-sentinel'};
  assert.equal(failureOracle(a,b).failures[0].attribution,'precreated-load-needs-confirmation');
});

test('synthetic DOMContentLoaded failures stay provisional', () => {
  const [a,b]=pair(),file='dom/events/Event-dispatch-order.html';
  for(const battery of [a,b]) {battery.reports[0].file=file;battery.reports[0].variant='/'+file;battery.reports[0].resources={[file]:'a'.repeat(64)};}
  a.totals={fail:0,loadHostFail:1};
  assert.equal(failureOracle(a,b).failures[0].attribution,'precreated-load-evidence-missing');
  a.reports[0].loadHost={model:'synthetic-dom-content-loaded'};
  assert.equal(failureOracle(a,b).failures[0].attribution,'synthetic-dom-content-loaded-needs-confirmation');
});


test('generated title failures require evidence for both hosts', () => {
  for(const engine of ['npm','browserEnv']) {
    const [a,b]=pair(),file='dom/events/Event-constructors.any.js'; a.engine=engine;
    for(const report of [a,b]) {report.reports[0].file=file;report.reports[0].resources={[file]:'a'.repeat(64)};}
    assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');
    const oldHost={model:'generated-title',title:'Event constructors',eventTypeErrorMatchesVm:false};
    a.reports[0].windowHost=oldHost;
    if(engine==='npm') {
      assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');
      a.reports[0].windowHost={...SAME_REALM_EVENT_EVIDENCE,assertionSentinel:'altered'};
      assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');
      a.reports[0].windowHost=SAME_REALM_EVENT_EVIDENCE;
    }
    assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');
  }
});


test('signal listener failures require host evidence', () => {
  const [a,b]=pair(),file='dom/events/AddEventListenerOptions-signal.any.js';a.engine='npm';for(const report of [a,b]){report.reports[0].file=file;report.reports[0].resources={[file]:'a'.repeat(64)};}
  assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');
  a.reports[0].windowHost=SAME_REALM_SIGNAL_EVIDENCE;
  assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');
});


test('handleEvent lookup failure needs host evidence', () => {
  const [a,b]=pair(),file='dom/events/event-global-set-before-handleEvent-lookup.window.js';a.engine='npm';for(const report of [a,b]){report.reports[0].file=file;report.reports[0].resources={[file]:'a'.repeat(64)};}
  assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');
  a.reports[0].windowHost={model:'split-vm-global-real-window',windowBinding:'runtime-window',listenerThrowProbe:'passed'};
  assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');
  const receipt=ownedGlobalReceipt(file);a.domConformance='chrome-158';Object.assign(a.reports[0],receipt);b.reports[0].resources=structuredClone(receipt.resources);
  assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');
});


test('inert image failure requires host evidence', () => {
  for(const engine of ['npm','browserEnv']){const [a,b]=pair(),file='dom/nodes/ParentNode-querySelectorAll-removed-elements.html';a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].resources={[file]:'a'.repeat(64)};}
    assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');a.reports[0].windowHost={model:'inert-image-document',imageHost:'unavailable'};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');}
});

test('old npm takeRecords failures retain raw results but cannot be attributed', () => {
  const [candidate,chrome]=pair(),file='dom/nodes/MutationObserver-takeRecords.html';candidate.engine='npm';
  for(const battery of [candidate,chrome]) {battery.reports[0].file=file;battery.reports[0].variant='/'+file;battery.reports[0].resources={[file]:'a'.repeat(64)};}
  for(const battery of [candidate,chrome])battery.reports[0].resources={...TAKE_RECORDS_RESOURCES};
  candidate.reports[0].assertionHost=structuredClone(takeRecordsAssertion.receipt);
  candidate.reports[0].classicHost={model:'preparsed-document-output-suppressed'};
  const failure=failureOracle(candidate,chrome).failures[0];
  assert.equal(failure.attribution,'classic-host-evidence-missing');assert.equal(failure.controlState,'candidate-incomplete');
  assert.equal(candidate.reports[0].results[0].status,1);
});

test('checkpointed npm takeRecords failures need host confirmation', () => {
  const [candidate,chrome]=pair(),file='dom/nodes/MutationObserver-takeRecords.html';candidate.engine='npm';
  for(const battery of [candidate,chrome]) {battery.reports[0].file=file;battery.reports[0].variant='/'+file;battery.reports[0].resources={[file]:'a'.repeat(64)};}
  for(const battery of [candidate,chrome])battery.reports[0].resources={...TAKE_RECORDS_RESOURCES};
  candidate.reports[0].assertionHost=structuredClone(takeRecordsAssertion.receipt);
  candidate.reports[0].classicHost={model:'preparsed-document-output-suppressed',scriptCheckpoint:'node-drained-between-classic-scripts',brokenObserver:'detected'};
  assert.equal(failureOracle(candidate,chrome).failures[0].attribution,'classic-host-needs-confirmation');
});


test('wheel sentinel failure needs host evidence', () => {
  const [a,b]=pair(),file='dom/events/event-handler-attribute-replace-preserves-passive.html';for(const report of [a,b]){report.reports[0].file=file;report.reports[0].resources={[file]:'a'.repeat(64)};}
  assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');a.reports[0].windowHost={model:'inline-handler-sentinel',body:'passed',root:'passed'};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');
});


test('CustomEvent failure requires synthetic assertion evidence', () => {
  const file='dom/events/CustomEvent.html';for(const [engine,host] of [['npm',{...SAME_REALM_EVENT_EVIDENCE,customEventSentinel:SAME_REALM_CUSTOM_PROOF}],['browserEnv',{model:'custom-event-sentinel',assertion:'captured-wpt-failure'}]]){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].resources={[file]:'a'.repeat(64)};}assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');if(engine==='npm'){a.reports[0].windowHost=SAME_REALM_EVENT_EVIDENCE;assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');}a.reports[0].windowHost=host;assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');}
});


test('old srcElement failures are not attributed', () => {
  const file='dom/events/event-src-element-nullable.html';for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].resources={[file]:'a'.repeat(64)};}assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');}
});

test('listener assertion failure requires native guard', () => {
 const [a,b]=pair(),file='dom/events/EventTarget-this-of-listener.html';for(const report of [a,b]){report.reports[0].file=file;report.reports[0].resources={[file]:'a'.repeat(64)};}assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');a.reports[0].windowHost={model:'listener-assertion-probe',assertions:'ten-reported'};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');
});

test('old window error failures are not attributed', () => {
  const file='dom/events/window-event-restored-after-throwing-onerror.html';for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].resources={[file]:'a'.repeat(64)};}assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');}
});

test('old window composed-path failures are not attributed', () => {
  const file='dom/events/window-composed-path.html';for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].resources={[file]:'a'.repeat(64)};}assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');}
});

test('old initEvent failures are not attributed', () => {
  const file='dom/events/Event-initEvent.html';for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].resources={[file]:'a'.repeat(64)};}assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');}
});


test('guarded srcElement failure needs browser confirmation', () => {
 const file='dom/events/event-src-element-nullable.html';for(const [engine,assertion] of [['npm','failed-subtest'],['browserEnv','harness-error']]){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].resources={[file]:'a'.repeat(64)};}assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');a.reports[0].windowHost={model:'src-element-assertion-probe',assertion};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');}
});

test('held batch failures are not attributed', () => {
  for(const file of HELD_LISTENER_SOURCES) for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].resources={[file]:'a'.repeat(64)};}assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');}
});

test('held npm-only failures are not attributed', () => {
  for(const file of HELD_NPM_LISTENER_SOURCES) for(const engine of ['npm']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].resources={[file]:'a'.repeat(64)};}assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');}
});

test('constructible failures require guard evidence',async()=>{
 const {CONSTRUCTIBLE_SOURCE,CONSTRUCTIBLE_GUARD}=await import('./constructible-listener-guard.mjs');for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=CONSTRUCTIBLE_SOURCE;report.reports[0].resources={[CONSTRUCTIBLE_SOURCE]:'a'.repeat(64)};}assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');a.reports[0].windowHost={model:'constructible-listener-guard',assertion:CONSTRUCTIBLE_GUARD};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');}
});
test('guarded init event results remain provisional',()=>{for(const file of ['dom/events/Event-initEvent.html','dom/events/Event-init-while-dispatching.html']) for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}const host=engine==='npm'&&file.endsWith('Event-initEvent.html')?SAME_REALM_EVENT_EVIDENCE:{model:engine==='npm'?'split-vm-global-real-window':'init-event-assertion-probe',initAssertions:'captured-wpt-failures'};for(const report of [a,b])report.reports[0].resources={[file]:'a'.repeat(64)};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');if(engine==='npm'&&file.endsWith('Event-initEvent.html')){a.reports[0].windowHost={model:'split-vm-global-real-window',initAssertions:'captured-wpt-failures',exceptionRealm:'vm-runtime-split'};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');}a.reports[0].windowHost=host;assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');}});
test('legacy activation failure stays provisional with proof',async()=>{
 const {LEGACY_ACTIVATION_SOURCE:file}=await import('./legacy-activation-sentinel.mjs');for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].resources={[file]:'a'.repeat(64)};}assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');a.reports[0].windowHost={model:'legacy-activation-sentinel',assertion:'captured-wpt-failure',binding:engine==='npm'?'split-vm-global':'native-window'};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');}
});


test('cancelBubble failures require guard evidence',async()=>{
 const {CANCEL_SOURCE,CANCEL_GUARD}=await import('./cancel-bubble-guard.mjs');for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=CANCEL_SOURCE;report.reports[0].resources={[CANCEL_SOURCE]:'a'.repeat(64)};}assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');a.reports[0].windowHost={model:'cancel-bubble-guard',assertion:CANCEL_GUARD};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');}
});

test('capture listener failures require guard evidence',async()=>{
 const {CAPTURE_SOURCE,CAPTURE_GUARD}=await import('./capture-listener-guard.mjs');for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=CAPTURE_SOURCE;report.reports[0].resources={[CAPTURE_SOURCE]:'a'.repeat(64)};}assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');a.reports[0].windowHost={model:'capture-listener-guard',assertion:CAPTURE_GUARD};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');}
});

test('pre-stopped event failure needs proof and stays provisional',async()=>{
 const {PRESTOP_SOURCES,PRESTOP_MODEL}=await import('./prestopped-sentinel.mjs');for(const file of PRESTOP_SOURCES)for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].resources={[file]:'a'.repeat(64)};}if(engine==='npm'&&file===CANCELED_SOURCE){for(const report of [a,b]){report.reports[0].variant='/'+file;report.reports[0].resources={...CANCELED_RESOURCES};}a.reports[0].assertionHost=structuredClone(canceledAssertion.receipt);}assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');a.reports[0].windowHost={model:PRESTOP_MODEL};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');}
});
test('guarded signal native failure needs evidence',async()=>{const {SIGNAL_GUARD_SOURCE,SIGNAL_GUARD}=await import('./signal-listener-guard.mjs');const [a,b]=pair();a.engine='browserEnv';for(const report of [a,b]){report.reports[0].file=SIGNAL_GUARD_SOURCE;report.reports[0].resources={[SIGNAL_GUARD_SOURCE]:'a'.repeat(64)};}assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');a.reports[0].windowHost={model:'signal-listener-guard',assertion:SIGNAL_GUARD};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');});
test('guarded window path remains provisional',()=>{const file='dom/events/window-composed-path.html';for(const [engine,assertion] of [['npm','failed-subtest'],['browserEnv','harness-error']]){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}for(const report of [a,b])report.reports[0].resources={[file]:'a'.repeat(64)};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');a.reports[0].windowHost={model:'window-foo-assertion-v1',assertion};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');}});


test('npm listener this failures need guard evidence',async()=>{const {THIS_SOURCE,THIS_GUARD}=await import('./npm-listener-this-guard.mjs');const [a,b]=pair();a.engine='npm';for(const report of [a,b]){report.reports[0].file=THIS_SOURCE;report.reports[0].resources={[THIS_SOURCE]:'a'.repeat(64)};}assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');a.reports[0].windowHost={model:'listener-this-assertion-probe',assertion:THIS_GUARD};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');});
test('tagName parser results remain provisional',()=>{const file='dom/nodes/Element-tagName.html';for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}for(const report of [a,b])report.reports[0].resources={[file]:'a'.repeat(64)};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');a.reports[0].windowHost={model:'tagname-domparser-present-v1'};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');}});

test('native touch feature stays provisional',()=>{const file='dom/nodes/Document-createEvent-touchevent.window.js';const [a,b]=pair();a.engine='browserEnv';for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/dom/nodes/Document-createEvent-touchevent.window.html';}for(const report of [a,b])report.reports[0].resources={[file]:'a'.repeat(64)};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');for(const touchFeature of [true,false]){a.reports[0].windowHost={model:'native-touch-feature-v1',touchFeature};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');}});

test('guarded native window error remains provisional',()=>{const file='dom/events/window-event-restored-after-throwing-onerror.html';const [a,b]=pair();a.engine='browserEnv';for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}for(const report of [a,b])report.reports[0].resources={[file]:'a'.repeat(64)};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');a.reports[0].windowHost={model:'native-nested-window-error-v1',assertion:'captured-wpt-failure'};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');});

test('classList observer outcomes stay provisional',()=>{const file='dom/nodes/Element-classlist.html';for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;a.reports[0].outputSuppressed=true;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}a.reports[0].classicHost={model:'preparsed-document-output-suppressed'};for(const report of [a,b])report.reports[0].resources={[file]:'a'.repeat(64)};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');a.reports[0].windowHost={model:'classlist-observer-records-v1'};if(engine==='npm'){Object.assign(a.reports[0],nodeMainUnitFixture(file));b.reports[0].resources=a.reports[0].resources;}assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');}});

test('classList failure needs classic evidence as well as observer proof',()=>{const file='dom/nodes/Element-classlist.html';for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;a.reports[0].outputSuppressed=true;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;report.reports[0].resources={[file]:'a'.repeat(64)};}a.reports[0].windowHost={model:'classlist-observer-records-v1'};if(engine==='npm'){Object.assign(a.reports[0],nodeMainUnitFixture(file));b.reports[0].resources=a.reports[0].resources;}assert.equal(failureOracle(a,b).failures[0].attribution,'classic-host-evidence-missing');}});
test('detached activation remains provisional',()=>{const file='dom/events/Event-dispatch-detached-input-and-change.html';for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}for(const report of [a,b])report.reports[0].resources={[file]:'a'.repeat(64)};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');a.reports[0].windowHost={model:'attached-input-activation-v1'};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');}});

test('native cloneNode failures require classic host evidence', () => {
  const [candidate,chrome]=pair(),file='dom/nodes/Node-cloneNode.html';candidate.engine='browserEnv';candidate.reports[0].outputSuppressed=true;
  for(const battery of [candidate,chrome]){battery.reports[0].file=file;battery.reports[0].variant='/'+file;battery.reports[0].resources={[file]:'a'.repeat(64)};}
  assert.equal(failureOracle(candidate,chrome).failures[0].attribution,'classic-host-evidence-missing');
  candidate.reports[0].classicHost={model:'preparsed-document-output-suppressed'};
  assert.equal(failureOracle(candidate,chrome).failures[0].attribution,'classic-host-needs-confirmation');
});

test('npm XML clone failures need runtime DOMParser evidence',async()=>{
 const {XML_CLONE_SOURCE:file,XML_CLONE_MODEL:model}=await import('./cohorts/npm-xml-clone.mjs');const [a,b]=pair();a.engine='npm';for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file.replace(/\.js$/,'.html');report.reports[0].resources={[file]:'a'.repeat(64)};}
 assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');a.reports[0].windowHost={model};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');
});

test('range load failures need source-specific evidence on both hosts', async () => {
  const {rangeLoadHost,RANGE_LOAD_CASES}=await import('./range-load-evidence.mjs');
  for(const engine of ['npm','browserEnv']) {
    const [a,b]=pair(),file=RANGE_LOAD_CASES[0];a.engine=engine;
    for(const battery of [a,b]) {battery.reports[0].file=file;battery.reports[0].variant='/'+file;battery.reports[0].resources={[file]:'a'.repeat(64)};}
    a.totals={fail:0,loadHostFail:1};
    assert.equal(failureOracle(a,b).failures[0].attribution,'precreated-load-evidence-missing');
    a.reports[0].loadHost=rangeLoadHost(engine,file,engine==='browserEnv'?nativeLoadReceipt():undefined);
    assert.equal(failureOracle(a,b).failures[0].attribution,'synthetic-range-load-needs-confirmation');
  }
});

test('held observable passive failure remains unverified on both hosts',()=>{
 const file='dom/observable/tentative/observable-event-target.window.js';
 for(const engine of ['npm','browserEnv']) {
  const [a,b]=pair();a.engine=engine;for(const battery of [a,b]){battery.reports[0].file=file;battery.reports[0].variant='/'+file.replace(/\.js$/,'.html');battery.reports[0].resources={[file]:'a'.repeat(64)};}
  a.totals={fail:1};const f=failureOracle(a,b).failures[0];assert.equal(f.attribution,'window-host-evidence-missing');assert.equal(f.controlState,'candidate-incomplete');
 }
});

test('guarded observable passive failure needs exact marker and stays provisional',async()=>{
 const {OBSERVABLE_PASSIVE_SOURCE:file,OBSERVABLE_PASSIVE_GUARD:assertion}=await import('./observable-passive-guard.mjs');
 for(const engine of ['npm','browserEnv']){
  const [a,b]=pair();a.engine=engine;for(const battery of [a,b]){battery.reports[0].file=file;battery.reports[0].variant='/'+file.replace(/\.js$/,'.html');battery.reports[0].resources={[file]:'a'.repeat(64)};}a.totals={fail:0,windowHostFail:1};
  for(const windowHost of [undefined,{model:'observable-passive-guard',assertion:'bad'}]){a.reports[0].windowHost=windowHost;assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');}
  if(engine==='npm'){a.reports[0].clock='node-real';a.reports[0].outputSuppressed=true;a.reports[0].executedSourceSha256=observableExecutedSourceSha256(file);a.reports[0].windowHost=observableEvidence(file);}else a.reports[0].windowHost={model:'observable-passive-guard',assertion};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');
 }
});


test('held observable map failure remains unverified on both hosts',()=>{
 const file='dom/observable/tentative/observable-map.any.js';
 for(const engine of ['npm','browserEnv']) {
  const [a,b]=pair();a.engine=engine;for(const battery of [a,b]){battery.reports[0].file=file;battery.reports[0].variant='/'+file.replace(/\.js$/,'.html');battery.reports[0].resources={[file]:'a'.repeat(64)};}
  a.totals={fail:1};const f=failureOracle(a,b).failures[0];assert.equal(f.attribution,'window-host-evidence-missing');assert.equal(f.controlState,'candidate-incomplete');
 }
});


test('guarded observable map failure needs exact marker and stays provisional',async()=>{
 const {OBSERVABLE_MAP_SOURCE:file,OBSERVABLE_MAP_GUARD:assertion}=await import('./observable-map-guard.mjs');
 for(const engine of ['npm','browserEnv']){
  const [a,b]=pair();a.engine=engine;for(const battery of [a,b]){battery.reports[0].file=file;battery.reports[0].variant='/'+file.replace(/\.js$/,'.html');battery.reports[0].resources={[file]:'a'.repeat(64)};}a.totals={fail:0,windowHostFail:1};
  for(const windowHost of [undefined,{model:'observable-map-guard',assertion:'bad'}]){a.reports[0].windowHost=windowHost;assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-evidence-missing');}
  if(engine==='npm'){a.reports[0].clock='node-real';a.reports[0].outputSuppressed=true;a.reports[0].executedSourceSha256=observableExecutedSourceSha256(file);a.reports[0].windowHost=observableEvidence(file);}else a.reports[0].windowHost={model:'observable-map-guard',assertion};assert.equal(failureOracle(a,b).failures[0].attribution,'window-host-needs-confirmation');
 }
});

test('npm textContent failure requires output-suppression evidence',async()=>{
 const {NPM_TEXTCONTENT:file}=await import('./cohorts/npm-textcontent.mjs');const [a,b]=pair();a.engine='npm';for(const battery of [a,b]){battery.reports[0].file=file;battery.reports[0].variant='/'+file;battery.reports[0].resources={[file]:'a'.repeat(64)};}a.totals={fail:0,classicHostFail:1};
 assert.equal(failureOracle(a,b).failures[0].attribution,'classic-host-evidence-missing');a.reports[0].classicHost={model:'preparsed-document-output-suppressed'};assert.equal(failureOracle(a,b).failures[0].attribution,'classic-host-needs-confirmation');
});

test('partial failures stay diagnostic and outside counted failures',()=>{
 const [a,b]=pair();a.reports[0].outcome='timeout';a.reports[0].results=[];a.reports[0].partialResults=[{name:'partial',status:1,message:'early failure'}];a.totals.fail=0;
 const result=failureOracle(a,b);assert.deepEqual(result.failures,[]);assert.equal(result.incompleteFailures.length,1);assert.equal(result.incompleteFailures[0].subtest,'partial');assert.equal(result.incompleteFailures[0].controlState,'candidate-incomplete');
});

test('zero-row incomplete variants keep oracle CLI non-green', async()=>{
 const {spawnSync}=await import('node:child_process');const {mkdtempSync,writeFileSync,rmSync}=await import('node:fs');const {tmpdir}=await import('node:os');const {join}=await import('node:path');const {fileURLToPath}=await import('node:url');
 const dir=mkdtempSync(join(tmpdir(),'wpt-oracle-incomplete-'));try{for(const outcome of ['timeout','harness-error']){const [a,b]=pair();a.reports[0].outcome=outcome;a.reports[0].results=[];a.reports[0].complete=null;a.totals.fail=0;const ca=join(dir,'candidate.json'),cb=join(dir,'chrome.json');writeFileSync(ca,JSON.stringify(a));writeFileSync(cb,JSON.stringify(b));const run=spawnSync(process.execPath,[fileURLToPath(new URL('./failure-oracle.mjs',import.meta.url)),ca,cb],{encoding:'utf8'});assert.equal(run.status,2,outcome);const data=JSON.parse(run.stdout);assert.deepEqual(data.failures,[]);assert.deepEqual(data.incompleteFailures,[]);assert.equal(data.incompleteVariants[0].outcome,outcome)}const [a,b]=pair();a.reports[0].results[0].status=0;a.totals.fail=0;b.reports[0].outcome='timeout';b.reports[0].results=[];b.reports[0].complete=null;const ca=join(dir,'candidate.json'),cb=join(dir,'chrome.json');writeFileSync(ca,JSON.stringify(a));writeFileSync(cb,JSON.stringify(b));const run=spawnSync(process.execPath,[fileURLToPath(new URL('./failure-oracle.mjs',import.meta.url)),ca,cb],{encoding:'utf8'});assert.equal(run.status,2);assert.equal(JSON.parse(run.stdout).incompleteVariants[0].engine,'chrome')}finally{rmSync(dir,{recursive:true,force:true})}
});

test('standalone oracle cannot go green with missing or mismatched controls', async()=>{
 const {spawnSync}=await import('node:child_process');const {mkdtempSync,writeFileSync,rmSync}=await import('node:fs');const {tmpdir}=await import('node:os');const {join}=await import('node:path');const {fileURLToPath}=await import('node:url');
 const dir=mkdtempSync(join(tmpdir(),'wpt-oracle-controls-'));try{
  for(const kind of ['missing','source','resources','version','extra','empty','duplicate']){
   const [a,b]=pair();a.reports[0].results[0].status=0;a.totals.fail=0;
   if(kind==='missing')b.reports=[];
   if(kind==='source')b.reports[0].file='dom/other.html';
   if(kind==='resources')b.reports[0].resources['dom/a.html']='b'.repeat(64);
   if(kind==='version')b.reports[0].browserVersion='wrong';
   if(kind==='extra')b.reports.push({...b.reports[0],file:'dom/extra.html',variant:'/dom/extra.html'});
   if(kind==='empty'){a.reports=[];b.reports=[];}
   if(kind==='duplicate')a.reports.push(structuredClone(a.reports[0]));
   const ca=join(dir,'candidate.json'),cb=join(dir,'chrome.json');writeFileSync(ca,JSON.stringify(a));writeFileSync(cb,JSON.stringify(b));
   const run=spawnSync(process.execPath,[fileURLToPath(new URL('./failure-oracle.mjs',import.meta.url)),ca,cb],{encoding:'utf8'});
   assert.notEqual(run.status,0,kind);
   if(kind!=='duplicate')assert.ok(JSON.parse(run.stdout).incompleteVariants.length,kind);
  }
 }finally{rmSync(dir,{recursive:true,force:true})}
});

test('selected oracle still requires matching complete control coverage', async()=>{
 const {selectedListDigest}=await import('./common-selection.mjs');const [a,b]=pair();a.reports[0].results[0].status=0;a.totals.fail=0;
 const selection={sha256:selectedListDigest(a.reports,true),planSha256:'a'.repeat(64),variants:1};a.selection=selection;b.selection={...selection};
 assert.deepEqual(failureOracle(a,b).incompleteVariants,[]);
 b.reports=[];assert.throws(()=>failureOracle(a,b),/selection mismatch/);
});

test('npm interface failures need new precreated load evidence',()=>{
 const [a,b]=pair(),file='dom/interface-objects.html';a.engine='npm';
 for(const battery of [a,b]){battery.reports[0].file=file;battery.reports[0].variant='/'+file;battery.reports[0].resources={[file]:'a'.repeat(64)};}
 a.totals={fail:0,loadHostFail:1};a.reports[0].windowHost={model:'split-vm-global-real-window'};
 assert.equal(failureOracle(a,b).failures[0].attribution,'precreated-load-evidence-missing');
 a.reports[0].loadHost={model:'npm-interface-precreated-load-v1'};
 assert.equal(failureOracle(a,b).failures[0].attribution,'precreated-load-needs-confirmation');
});
