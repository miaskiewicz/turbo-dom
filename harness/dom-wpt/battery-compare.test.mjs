// Synthetic canonical metadata for consumer schema tests, not execution evidence.
import canceledAssertion from './fixtures/native-assertion-delivery-canonical.json' with {type:'json'};
import {CANCELED_SOURCE,CANCELED_RESOURCES} from './canceled-assertion-guard.mjs';
// Synthetic canonical metadata for consumer schema tests, not execution evidence.
import takeRecordsAssertion from './fixtures/native-assertion-delivery-canonical.json' with {type:'json'};
import {TAKE_RECORDS_RESOURCES} from './takerecords-assertion-guard.mjs';
import {ownedGlobalReceipt} from './test-support/owned-global-receipt.mjs';
import {nodeMainUnitFixture} from './test-support/node-main-unit-fixture.mjs';
import {nativeAssertionUnitBattery} from './test-support/native-assertion-unit-fixture.mjs';
import {nativeLoadReceipt} from './test-support/native-load-receipt.mjs';
import {CLASSIC_ASSERTION_MODEL,CLASSIC_ASSERTION_ROWS} from './npm-classic-assertion-proof.mjs';
import { comparatorDeliveryFixtures,removedImageResources } from './test-support/chrome-delivery-fixture.mjs';
import {nativeClassicReceipt} from './test-support/native-classic-receipt.mjs';
import { observableEvidence, observableExecutedSourceSha256 } from './npm-observable-same-realm.mjs';
import { SAME_REALM_SIGNAL_EVIDENCE } from './npm-event-same-realm.mjs';
import { SAME_REALM_EVENT_EVIDENCE, SAME_REALM_CUSTOM_PROOF } from './npm-event-same-realm.mjs';
import { HELD_LISTENER_SOURCES, HELD_NPM_LISTENER_SOURCES } from './listener-held.mjs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { compareBattery as rawcompareBattery } from './battery-compare.mjs';
import { collectDeviationEvidence, pinnedHistoricalSourceMatches } from './deviation-evidence.mjs';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
function compareBattery(candidate,chrome,...rest) { nativeAssertionUnitBattery(candidate); comparatorDeliveryFixtures(candidate,chrome); return rawcompareBattery(candidate,chrome,...rest); }

function pair() {
  const row = {file:'dom/a.html',variant:'/dom/a.html',outcome:'complete',complete:{status:0},resources:{'dom/a.html':'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)},results:[{name:'a',status:0}]};
  const control=structuredClone(row); control.browserVersion='158.0.8127.88';
  return [{revision:'x',scope:'dom',engine:'npm',reports:[structuredClone(row)]},{revision:'x',scope:'dom',engine:'chrome',binaryHashes:{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'},reports:[control]}];
}

function deviationPair(probe) {
  const registry=JSON.parse(readFileSync('harness/dom-wpt/deviations.json','utf8'));
  const entry=registry.records.find(row=>row.id==='pi-replacement-character');
  const signature=JSON.parse(readFileSync(entry.candidateProbe.wptEvidence,'utf8')).controls.find(row=>row.id===entry.id);
  const file=entry.test.source, variant=entry.test.variant;
  const row={file,variant,outcome:'complete',complete:{status:0},resources:structuredClone(signature.resources),results:[{name:entry.test.subtest,status:1,message:signature.candidateMessage},{name:'other failure',status:1,message:'unrelated'}]};
  const control=structuredClone(row);control.browserVersion='158.0.8127.88';
  control.results[0].message=signature.chromeMessage;
  const implementation=execFileSync('git',['rev-parse','HEAD'],{encoding:'utf8'}).trim();
  const empty='e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855';
  const candidate={revision:entry.test.revision,scope:'dom',engine:'browserEnv',implementation,sourceState:{dirty:false,trackedDiffSha256:empty},buildClaim:{sourceCommit:implementation,trackedDiffSha256:empty},binaryHashes:{documentProbe:createHash('sha256').update(readFileSync(probe)).digest('hex')},reports:[row]};
  const chrome={revision:entry.test.revision,scope:'dom',engine:'chrome',binaryHashes:{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'},reports:[control]};
  return {candidate:nativeAssertionUnitBattery(candidate),chrome,registry,entry};
}

test('only direct matched evidence classifies the exact registered deviation', () => {
  const dir=mkdtempSync(join(tmpdir(),'candidate-deviation-'));
  try {
    const probe=join(dir,'probe');
    writeFileSync(probe,'#!/usr/bin/env node\nconsole.log(JSON.stringify({result:"exception",name:"InvalidCharacterError"}))\n');chmodSync(probe,0o755);
    const {candidate,chrome,registry,entry}=deviationPair(probe);
    assert.equal(compareBattery(candidate,chrome).variants[0].outcome,'uncomparable');
    const evidence=collectDeviationEvidence(process.cwd(),registry,candidate,probe);
    const result=compareBattery(candidate,chrome,evidence);
    assert.equal(result.variants[0].outcome,'partially-compared');
    assert.equal(result.subtests[0].outcome,'chrome-match-spec-deviation-source-claim-unverified');
    assert.equal(result.subtests[0].deviation.id,entry.id);
    assert.equal(result.subtests[0].deviation.oracleSha256,entry.oracle.sha256);
    assert.deepEqual(result.subtests[0].deviation.candidateObserved,{result:'exception',name:'InvalidCharacterError'});
    assert.equal(result.subtests[1].outcome,'chrome-failure-unclassified');
    const message=chrome.reports[0].results[0].message;
    chrome.reports[0].results[0].message='different assertion failed';
    assert.equal(compareBattery(candidate,chrome,evidence).variants[0].outcome,'uncomparable');
    chrome.reports[0].results[0].message=message;
    chrome.reports[0].results[0].status=0;
    assert.equal(compareBattery(candidate,chrome,evidence).variants[0].outcome,'uncomparable');
    chrome.reports[0].results[0].status=1;
    candidate.reports[0].results[0].status=0;
    assert.equal(compareBattery(candidate,chrome,evidence).variants[0].outcome,'uncomparable');
  } finally { rmSync(dir,{recursive:true,force:true}); }
});

test('current PI signature rejects the old error text and unrelated failures', () => {
  const dir=mkdtempSync(join(tmpdir(),'candidate-deviation-'));
  try {
    const probe=join(dir,'probe');
    writeFileSync(probe,'#!/usr/bin/env node\nconsole.log(JSON.stringify({result:"exception",name:"InvalidCharacterError"}))\n');chmodSync(probe,0o755);
    const {candidate,chrome,registry,entry}=deviationPair(probe);
    assert.match(entry.candidateProbe.wptEvidence,/deviation-wpt-signatures-6a146a0049\.json$/);
    assert.equal(candidate.reports[0].results[0].message,chrome.reports[0].results[0].message);
    assert.match(candidate.reports[0].results[0].message,/Failed to execute 'createProcessingInstruction'/);
    let evidence=collectDeviationEvidence(process.cwd(),registry,candidate,probe);
    assert.equal(compareBattery(candidate,chrome,evidence).subtests[0].outcome,'chrome-match-spec-deviation-source-claim-unverified');
    for (const message of ['Invalid processing instruction','unrelated failure']) {
      candidate.reports[0].results[0].message=message;
      evidence=collectDeviationEvidence(process.cwd(),registry,candidate,probe);
      assert.equal(compareBattery(candidate,chrome,evidence).variants[0].outcome,'uncomparable');
    }
  } finally { rmSync(dir,{recursive:true,force:true}); }
});

test('provisional host and source drift do not become confirmed deviations', () => {
  const dir=mkdtempSync(join(tmpdir(),'candidate-deviation-'));
  try {
    const probe=join(dir,'probe');
    writeFileSync(probe,'#!/usr/bin/env node\nconsole.log(JSON.stringify({result:"exception",name:"InvalidCharacterError"}))\n');chmodSync(probe,0o755);
    const {candidate,chrome,registry,entry}=deviationPair(probe);
    candidate.reports[0].clock='virtual';
    let evidence=collectDeviationEvidence(process.cwd(),registry,candidate,probe);
    assert.equal(compareBattery(candidate,chrome,evidence).variants[0].outcome,'uncomparable');
    delete candidate.reports[0].clock;
    candidate.reports[0].resources[entry.test.source]='0'.repeat(64);
    chrome.reports[0].resources[entry.test.source]='0'.repeat(64);
    evidence=collectDeviationEvidence(process.cwd(),registry,candidate,probe);
    assert.equal(compareBattery(candidate,chrome,evidence).variants[0].outcome,'uncomparable');
    candidate.reports[0].resources[entry.test.source]=entry.test.sourceSha256;
    chrome.reports[0].resources[entry.test.source]=entry.test.sourceSha256;
    candidate.reports[0].resources['dom/nodes/Document-createProcessingInstruction.js']='0'.repeat(64);
    chrome.reports[0].resources['dom/nodes/Document-createProcessingInstruction.js']='0'.repeat(64);
    evidence=collectDeviationEvidence(process.cwd(),registry,candidate,probe);
    assert.equal(compareBattery(candidate,chrome,evidence).variants[0].outcome,'uncomparable');
    const signature=JSON.parse(readFileSync(entry.candidateProbe.wptEvidence,'utf8')).controls.find(row=>row.id===entry.id);
    candidate.reports[0].resources=structuredClone(signature.resources);
    chrome.reports[0].resources=structuredClone(signature.resources);
    candidate.reports[0].results[0].message='another failure';
    evidence=collectDeviationEvidence(process.cwd(),registry,candidate,probe);
    assert.equal(compareBattery(candidate,chrome,evidence).variants[0].outcome,'uncomparable');
    candidate.buildClaim.sourceCommit='0'.repeat(40);
    assert.throws(()=>collectDeviationEvidence(process.cwd(),registry,candidate,probe),/source claim/);
  } finally { rmSync(dir,{recursive:true,force:true}); }
});

test('direct observation cannot cover a different marked source revision', () => {
  const dir=mkdtempSync(join(tmpdir(),'candidate-deviation-'));
  try {
    const probe=join(dir,'probe');
    writeFileSync(probe,'#!/usr/bin/env node\nconsole.log(JSON.stringify({result:"exception",name:"InvalidCharacterError"}))\n');chmodSync(probe,0o755);
    const {candidate,chrome,registry,entry}=deviationPair(probe);
    const current=readFileSync(entry.code.path);
    const commits=execFileSync('git',['log','--format=%H','--',entry.code.path],{encoding:'utf8'}).trim().split('\n');
    const previous=commits.find(commit=>{
      try { return !execFileSync('git',['show',`${commit}:${entry.code.path}`]).equals(current); } catch { return false; }
    });
    assert.ok(previous,'history must contain a different source revision');
    candidate.implementation=previous;
    candidate.buildClaim.sourceCommit=previous;
    const evidence=collectDeviationEvidence(process.cwd(),registry,candidate,probe);
    assert.equal(compareBattery(candidate,chrome,evidence).variants[0].outcome,'uncomparable');
  } finally { rmSync(dir,{recursive:true,force:true}); }
});

test('historical exception requires exact report bytes, commit, probe and old marker', () => {
  const candidate={implementation:'1'.repeat(40),value:7};
  const bytes=Buffer.from(JSON.stringify(candidate));
  const signature={candidateImplementation:candidate.implementation,candidateDocumentProbeSha256:'2'.repeat(64),candidateReportSha256:createHash('sha256').update(bytes).digest('hex')};
  const location={line:2}, source='first\n// DOM-DEVIATION:sample-case\n';
  const check=(data=bytes,report=candidate,hash=signature.candidateDocumentProbeSha256,text=source)=>pinnedHistoricalSourceMatches(data,signature,report,hash,location,'sample-case',text);
  assert.equal(check(),true);
  assert.equal(check(Buffer.from(JSON.stringify(candidate)+' ')),false);
  assert.equal(check(bytes,{...candidate,value:8}),false);
  assert.equal(check(bytes,{...candidate,implementation:'3'.repeat(40)}),false);
  assert.equal(check(bytes,candidate,'4'.repeat(64)),false);
  assert.equal(check(bytes,candidate,signature.candidateDocumentProbeSha256,'no marker'),false);
});

test('CLI reports partial variant and source-claim-limited deviation separately', () => {
  const dir=mkdtempSync(join(tmpdir(),'candidate-deviation-'));
  try {
    const probe=join(dir,'probe');
    writeFileSync(probe,'#!/usr/bin/env node\nconsole.log(JSON.stringify({result:"exception",name:"InvalidCharacterError"}))\n');chmodSync(probe,0o755);
    const {candidate,chrome}=deviationPair(probe);
    comparatorDeliveryFixtures(candidate,chrome);
    const candidatePath=join(dir,'candidate.json'),chromePath=join(dir,'chrome.json');
    writeFileSync(candidatePath,JSON.stringify(candidate));writeFileSync(chromePath,JSON.stringify(chrome));
    const report=JSON.parse(execFileSync(process.execPath,['harness/dom-wpt/battery-compare.mjs',candidatePath,chromePath,'--candidate-probe',probe],{encoding:'utf8'}));
    assert.equal(report.counts.compared,0);
    assert.equal(report.counts.partiallyCompared,1);
    assert.equal(report.counts.chromeMatchSpecDeviationSourceClaimUnverified,1);
    assert.equal(report.counts.chromeFailureUnclassified,1);
    assert.match(report.deviationEvidence.note,/caller-supplied/);
  } finally { rmSync(dir,{recursive:true,force:true}); }
});

test('direct evidence fails closed on drift, forged tickets and wrong behavior', () => {
  const dir=mkdtempSync(join(tmpdir(),'candidate-deviation-'));
  try {
    const probe=join(dir,'probe');
    writeFileSync(probe,'#!/usr/bin/env node\nconsole.log(JSON.stringify({result:"accepted",nodeName:"x"}))\n');chmodSync(probe,0o755);
    const {candidate,chrome,registry}=deviationPair(probe);
    const evidence=collectDeviationEvidence(process.cwd(),registry,candidate,probe);
    assert.equal(compareBattery(candidate,chrome,evidence).variants[0].outcome,'uncomparable');
    assert.equal(compareBattery(candidate,chrome,{controls:1}).variants[0].outcome,'uncomparable');
    candidate.binaryHashes.documentProbe='0'.repeat(64);
    assert.throws(()=>collectDeviationEvidence(process.cwd(),registry,candidate,probe),/probe hash mismatch/);
    candidate.sourceState.dirty=true;
    assert.throws(()=>collectDeviationEvidence(process.cwd(),registry,candidate,probe),/source claim/);
    const broken=structuredClone(registry);broken.records[0].candidateProbe.sha256='0'.repeat(64);
    assert.throws(()=>collectDeviationEvidence(process.cwd(),broken,candidate,probe),/candidate behavior probe/);
  } finally { rmSync(dir,{recursive:true,force:true}); }
});
test('compares matching cases and excludes unsupported rows', () => {
  const [a,b]=pair(); assert.equal(compareBattery(a,b).subtests[0].outcome,'pass');
  a.reports[0].outcome='unsupported'; const result=compareBattery(a,b);
  assert.equal(result.variants[0].outcome,'excluded'); assert.equal(result.subtests.length,0);
});
test('refuses nonpassing Chrome and different resources', () => {
  let [a,b]=pair(); b.reports[0].results[0].status=1; assert.equal(compareBattery(a,b).variants[0].outcome,'uncomparable');
  [a,b]=pair(); a.reports[0].resources.a='y'; assert.equal(compareBattery(a,b).variants[0].outcome,'uncomparable');
});

test('empty or incomplete completed reports never compare', () => {
  let [a,b]=pair(); a.reports[0].results=[]; b.reports[0].results=[]; assert.equal(compareBattery(a,b).variants[0].outcome,'excluded');
  [a,b]=pair(); a.reports[0].complete.status=1; assert.equal(compareBattery(a,b).variants[0].outcome,'excluded');
});
test('virtual-clock passes and failures remain separately attributed', () => {
  const [a,b]=pair();a.reports[0].clock='virtual';
  assert.equal(compareBattery(a,b).subtests[0].outcome,'virtual-clock-needs-confirmation');
  a.reports[0].results[0].status=1;
  assert.equal(compareBattery(a,b).subtests[0].outcome,'virtual-clock-needs-confirmation');
});

test('staged-frame failures need separate confirmation', () => {
  const row = {file:'dom/nodes/node-creation-realm.html',variant:'/dom/nodes/node-creation-realm.html',outcome:'complete',resources:{'dom/nodes/node-creation-realm.html':'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)},complete:{status:0},results:[{name:'case',status:1}],frameHost:{model:'native-same-origin-blank-frame',frames:[{id:null,replaced:true}],namedGlobals:[]}};
  const control = {...row, frameHost:undefined, browserVersion:'158.0.8127.88', results:[{name:'case',status:0}]};
  const candidate = {revision:'r',scope:'dom',engine:'browserEnv',reports:[row]};
  const chrome = {revision:'r',scope:'dom',engine:'chrome',binaryHashes:{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'},reports:[control]};
  assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'staged-frame-needs-confirmation');
  candidate.reports[0].results[0].status = 0;
  const stagedPass = compareBattery(candidate,chrome).subtests[0];
  assert.equal(stagedPass.outcome,'staged-frame-needs-confirmation');
  assert.equal(stagedPass.status,0);
  delete candidate.reports[0].frameHost;
  assert.equal(compareBattery(candidate,chrome).variants[0].outcome,'uncomparable');
  chrome.binaryHashes.chrome='wrong';
  assert.throws(() => compareBattery(candidate,chrome), /identity mismatch/);
});

test('classic traversal outcomes stay provisional with required host evidence', () => {
  const [candidate,chrome]=pair();candidate.engine='browserEnv';
  const file='dom/traversal/NodeIterator.html',variant='/'+file;
  candidate.reports[0].file=chrome.reports[0].file=file;
  candidate.reports[0].variant=chrome.reports[0].variant=variant;
  candidate.reports[0].classicHost=nativeClassicReceipt();
  assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'classic-host-needs-confirmation');
  candidate.reports[0].results[0].status=1;
  assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'classic-host-needs-confirmation');
  delete candidate.reports[0].classicHost;
  assert.equal(compareBattery(candidate,chrome).variants[0].outcome,'uncomparable');
});

test('all classic common.js native outcomes are provisional', async () => {
  const { CLASSIC_ADAPTED_CASES, RANGE_CLASSIC_CASES, NATIVE_DEFERRED_TAIL_CASES, NATIVE_DEFERRED_TAIL_MODEL } = await import('./cohorts/range-classic.mjs');
  assert.deepEqual(CLASSIC_ADAPTED_CASES, RANGE_CLASSIC_CASES);
  for (const file of CLASSIC_ADAPTED_CASES) {
    const [candidate,chrome]=pair();candidate.engine='browserEnv';
    candidate.reports[0].file=chrome.reports[0].file=file;
    candidate.reports[0].variant=chrome.reports[0].variant='/'+file;
    candidate.reports[0].classicHost=nativeClassicReceipt(NATIVE_DEFERRED_TAIL_CASES.includes(file)?{parserTail:NATIVE_DEFERRED_TAIL_MODEL,origin:'http://wpt.test/'+file}:{});
    assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'classic-host-needs-confirmation',file);
  }
});

test('expected virtual-clock routes reject missing evidence', () => {
  const [a,b]=pair();const file='dom/observable/tentative/observable-every.any.js';
  a.engine='browserEnv';for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/dom/observable/tentative/observable-every.any.html';}
  assert.equal(compareBattery(a,b).variants[0].reason,'missing virtual clock evidence');
  a.reports[0].clock='virtual';assert.equal(compareBattery(a,b).subtests[0].outcome,'virtual-clock-needs-confirmation');
});

test('split Window host needs evidence and keeps all outcomes provisional', () => {
  const [candidate,chrome]=pair(), file='dom/events/Event-dispatch-bubbles-true.html';
  for(const battery of [candidate,chrome]) { battery.reports[0].file=file; battery.reports[0].variant='/'+file; }
  assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing split-Window host evidence');
  candidate.reports[0].windowHost={model:'split-vm-global-real-window'};
  assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'window-host-needs-confirmation');
  candidate.reports[0].results[0].status=1;
  assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'window-host-needs-confirmation');
});

test('npm classic passes and failures need host evidence', () => {
  const [a,b]=pair();const file='dom/ranges/Range-collapse.html';a.engine='npm';
  for(const report of [a,b]) { report.reports[0].file=file;report.reports[0].variant='/'+file; }
  assert.equal(compareBattery(a,b).variants[0].reason,'missing classic host evidence');
  a.reports[0].classicHost={model:'preparsed-document-output-suppressed',assertion:CLASSIC_ASSERTION_MODEL,assertionResults:CLASSIC_ASSERTION_ROWS};
  assert.equal(compareBattery(a,b).subtests[0].outcome,'classic-host-needs-confirmation');
  a.reports[0].results[0].status=1;
  assert.equal(compareBattery(a,b).subtests[0].outcome,'classic-host-needs-confirmation');
});

test('precreated load event requires evidence and stays provisional', () => {
  const [candidate,chrome]=pair(),file='dom/interface-objects.html'; candidate.engine='browserEnv';
  for(const battery of [candidate,chrome]) {battery.reports[0].file=file;battery.reports[0].variant='/'+file;}
  assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing precreated load-event evidence');
  candidate.reports[0].outputSuppressed=true;
  candidate.reports[0].loadHost={model:'precreated-load-interface-objects-v3',assertion:'captured-wpt-failure',rows:'23-names',enumeration:'counted-sentinel'};
  for(const status of [0,1]) {candidate.reports[0].results[0].status=status;assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'precreated-load-needs-confirmation');}
});

test('Node host AbortSignal results require provider evidence and stay provisional', () => {
  const [candidate,chrome]=pair(),file='dom/abort/timeout.any.js';
  for(const battery of [candidate,chrome]) {battery.reports[0].file=file;battery.reports[0].variant='/dom/abort/timeout.any.html';}
  candidate.reports[0].windowHost={model:'split-vm-global-real-window'};
  assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing split-Window host evidence');
  candidate.reports[0].windowHost.abortProvider='runtime-abort-algorithms-v1';
  assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'window-host-needs-confirmation');
  candidate.reports[0].results[0].status=1;
  assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'window-host-needs-confirmation');
});

test('synthetic DOMContentLoaded outcomes need exact evidence and remain provisional', () => {
  const [candidate,chrome]=pair(),file='dom/events/Event-dispatch-order.html'; candidate.engine='browserEnv';
  for(const battery of [candidate,chrome]) {battery.reports[0].file=file;battery.reports[0].variant='/'+file;}
  candidate.reports[0].loadHost={model:'precreated-synthetic-load-event'};
  assert.equal(compareBattery(candidate,chrome).variants[0].outcome,'uncomparable');
  candidate.reports[0].loadHost={model:'synthetic-dom-content-loaded'};
  for(const status of [0,1]) {candidate.reports[0].results[0].status=status;assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'synthetic-dom-content-loaded-needs-confirmation');}
});

test('createDocument host evidence gates both engines and outcomes', () => {
  for (const engine of ['npm', 'browserEnv']) {
    const [candidate, chrome] = pair(), file = 'dom/nodes/DOMImplementation-createDocument.html';
    candidate.engine = engine;
    for (const report of [candidate, chrome]) { report.reports[0].file = file; report.reports[0].variant = '/' + file; }
    assert.equal(compareBattery(candidate, chrome).variants[0].reason, 'missing split-Window host evidence');
    candidate.reports[0].windowHost = {model:'guarded-createdocument-generation-and-captured-assertion-v1',source:'exact-transformed',guard:'generation-count',assertion:'captured-wpt-failure',output:'suppressed'};
    candidate.reports[0].outputSuppressed = true;
    assert.equal(compareBattery(candidate, chrome).variants[0].reason, 'missing classic host evidence');
    candidate.reports[0].classicHost = {model:'preparsed-document-output-suppressed'};
    for (const status of [0, 1]) { candidate.reports[0].results[0].status = status; assert.equal(compareBattery(candidate, chrome).subtests[0].outcome, 'window-host-needs-confirmation'); }
  }
});

test('createHTMLDocument host evidence gates both engines and outcomes', () => {
  for (const engine of ['npm', 'browserEnv']) {
    const [candidate, chrome] = pair(), file = 'dom/nodes/DOMImplementation-createHTMLDocument.html';
    candidate.engine = engine; candidate.reports[0].outputSuppressed=true;
    for (const report of [candidate, chrome]) { report.reports[0].file = file; report.reports[0].variant = '/' + file; }
    assert.equal(compareBattery(candidate, chrome).variants[0].reason, 'missing classic host evidence');
    candidate.reports[0].classicHost = {model:'preparsed-document-output-suppressed'};
    for (const status of [0, 1]) { candidate.reports[0].results[0].status = status; assert.equal(compareBattery(candidate, chrome).subtests[0].outcome, 'classic-host-needs-confirmation'); }
  }
});


test('native event subclass host requires evidence and is provisional', () => {
  const [candidate,chrome]=pair(), file='dom/events/Event-subclasses-constructors.html'; candidate.engine='browserEnv';
  for(const battery of [candidate,chrome]) { battery.reports[0].file=file; battery.reports[0].variant='/'+file; }
  assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing classic host evidence');
  candidate.reports[0].classicHost={model:'preparsed-document-output-suppressed'};
  for(const status of [0,1]) { candidate.reports[0].results[0].status=status; assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'classic-host-needs-confirmation'); }
});

test('runtime MessageChannel needs provider evidence and stays provisional', () => {
  const [candidate,chrome]=pair(),file='dom/events/Event-dispatch-order-at-target.html';
  for(const battery of [candidate,chrome]) {battery.reports[0].file=file;battery.reports[0].variant='/'+file;}
  candidate.reports[0].windowHost={model:'split-vm-global-real-window'};
  assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing split-Window host evidence');
  candidate.reports[0].windowHost.messageChannelProvider='npm-runtime-message-channel';
  assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing split-Window host evidence');
  candidate.reports[0].windowHost.messageChannelProvider='npm-runtime-message-channel-bindings-v2';
  for(const status of [0,1]) {candidate.reports[0].results[0].status=status;assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'window-host-needs-confirmation');}
  chrome.reports[0].results[0].status=1;
  assert.equal(compareBattery(candidate,chrome).variants[0].outcome,'uncomparable');
});

test('single-test error forwarding needs evidence and remains provisional', () => {
  const [candidate,chrome]=pair(),file='dom/events/Event-stopImmediatePropagation.html';
  for(const battery of [candidate,chrome]) {battery.reports[0].file=file;battery.reports[0].variant='/'+file;}
  candidate.reports[0].windowHost={model:'split-vm-global-real-window'};
  assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing split-Window host evidence');
  candidate.reports[0].windowHost.errorForwarding='synthetic-error-event';
  candidate.reports[0].windowHost.listenerThrowProbe='passed';
  for(const status of [0,1]) {candidate.reports[0].results[0].status=status;assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'window-host-needs-confirmation');}
});


test('touch feature branch needs evidence and remains provisional', () => {
  const [candidate,chrome]=pair(),file='dom/nodes/Document-createEvent-touchevent.window.js';
  for(const battery of [candidate,chrome]) {battery.reports[0].file=file;battery.reports[0].variant='/dom/nodes/Document-createEvent-touchevent.window.html';}
  candidate.reports[0].windowHost={model:'split-vm-global-real-window'};
  assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing split-Window host evidence');
  for(const feature of [true,false]) for(const status of [0,1]) {candidate.reports[0].windowHost.touchFeature=feature;candidate.reports[0].results[0].status=status;assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'window-host-needs-confirmation');}
});

test('selected batteries must share the same plan hash', () => {
  const [candidate, chrome] = pair();
  candidate.selection = {sha256:'a'.repeat(64),planSha256:'c'.repeat(64),variants:1};
  assert.throws(() => compareBattery(candidate, chrome), /selection mismatch/);
  chrome.selection = {...candidate.selection};
  assert.throws(() => compareBattery(candidate, chrome), /selection mismatch/);
});


test('generated title and realm evidence gate both engines', () => {
  for(const engine of ['npm','browserEnv']) {
    const [candidate,chrome]=pair(),file='dom/events/Event-constructors.any.js';
    candidate.engine=engine;
    for(const battery of [candidate,chrome]) {battery.reports[0].file=file;battery.reports[0].variant='/dom/events/Event-constructors.any.html';}
    assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing split-Window host evidence');
    candidate.reports[0].windowHost=engine==='npm' ? SAME_REALM_EVENT_EVIDENCE : {model:'generated-title',title:'Event constructors',eventTypeErrorMatchesVm:true};
    for(const status of [0,1]) {candidate.reports[0].results[0].status=status;assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'window-host-needs-confirmation');}
  }
});


test('signal listener evidence gates provisional npm results', () => {
  const [candidate,chrome]=pair(),file='dom/events/AddEventListenerOptions-signal.any.js';candidate.engine='npm';
  for(const battery of [candidate,chrome]) {battery.reports[0].file=file;battery.reports[0].variant='/dom/events/AddEventListenerOptions-signal.any.html';}
  assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing split-Window host evidence');
  candidate.reports[0].windowHost=SAME_REALM_SIGNAL_EVIDENCE;
  for(const status of [0,1]){candidate.reports[0].results[0].status=status;assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'window-host-needs-confirmation');}
});


test('handleEvent lookup results need host evidence', () => {
  const [candidate,chrome]=pair(),file='dom/events/event-global-set-before-handleEvent-lookup.window.js';candidate.engine='npm';
  for(const battery of [candidate,chrome]){battery.reports[0].file=file;battery.reports[0].variant='/dom/events/event-global-set-before-handleEvent-lookup.window.html';}
  assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing split-Window host evidence');
  candidate.reports[0].windowHost={model:'split-vm-global-real-window',windowBinding:'runtime-window',listenerThrowProbe:'passed'};
  assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing split-Window host evidence');
  const receipt=ownedGlobalReceipt(file);candidate.domConformance='chrome-158';Object.assign(candidate.reports[0],receipt);chrome.reports[0].resources=structuredClone(receipt.resources);
  for(const status of [0,1]){candidate.reports[0].results[0].status=status;assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'window-host-needs-confirmation');}
});


test('inert image host is provisional in both engines', () => {
  for(const engine of ['npm','browserEnv']){const [candidate,chrome]=pair(),file='dom/nodes/ParentNode-querySelectorAll-removed-elements.html';candidate.engine=engine;for(const battery of [candidate,chrome]){battery.reports[0].file=file;battery.reports[0].variant='/'+file;battery.reports[0].resources=removedImageResources();}
    assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing split-Window host evidence');candidate.reports[0].windowHost={model:'inert-image-document',imageHost:'unavailable'};for(const status of [0,1]){candidate.reports[0].results[0].status=status;assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'window-host-needs-confirmation');}}
});

test('native MessageChannel requires provider limits and remains provisional', () => {
  const [candidate,chrome]=pair(),file='dom/events/Event-dispatch-order-at-target.html'; candidate.engine='browserEnv';
  for(const battery of [candidate,chrome]) {battery.reports[0].file=file;battery.reports[0].variant='/'+file;}
  candidate.reports[0].classicHost={model:'preparsed-document-output-suppressed'};
  assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing classic host evidence');
  Object.assign(candidate.reports[0].classicHost,{messageChannelProvider:'native-paired-ports',transfer:'arraybuffer-and-guarded-ports',queuedCrossRealm:'not-probed',queueBudget:'post-serialization'});
  assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing classic host evidence');
  candidate.reports[0].classicHost.queuedTransferredPorts='not-probed';
  for(const status of [0,1]) {candidate.reports[0].results[0].status=status;assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'classic-host-needs-confirmation');}
  chrome.reports[0].results[0].status=1;
  assert.equal(compareBattery(candidate,chrome).variants[0].outcome,'uncomparable');
});

test('old npm takeRecords reports cannot be compared', () => {
  const [candidate,chrome]=pair(),file='dom/nodes/MutationObserver-takeRecords.html';
  for(const battery of [candidate,chrome]) {battery.reports[0].file=file;battery.reports[0].variant='/'+file;}
  for(const battery of [candidate,chrome])battery.reports[0].resources={...TAKE_RECORDS_RESOURCES};
  candidate.reports[0].assertionHost=structuredClone(takeRecordsAssertion.receipt);
  candidate.reports[0].classicHost={model:'preparsed-document-output-suppressed'};
  const result=compareBattery(candidate,chrome);
  assert.equal(result.variants[0].outcome,'uncomparable');assert.equal(result.subtests.length,0);
  assert.equal(candidate.reports[0].results[0].status,0);
});

test('checkpointed npm takeRecords outcomes stay provisional', () => {
  const [candidate,chrome]=pair(),file='dom/nodes/MutationObserver-takeRecords.html';
  for(const battery of [candidate,chrome]) {battery.reports[0].file=file;battery.reports[0].variant='/'+file;}
  for(const battery of [candidate,chrome])battery.reports[0].resources={...TAKE_RECORDS_RESOURCES};
  candidate.reports[0].assertionHost=structuredClone(takeRecordsAssertion.receipt);
  candidate.reports[0].classicHost={model:'preparsed-document-output-suppressed',scriptCheckpoint:'node-drained-between-classic-scripts',brokenObserver:'detected'};
  for(const status of [0,1]) {candidate.reports[0].results[0].status=status;assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'classic-host-needs-confirmation');}
});


test('wheel sentinel outcomes are provisional', () => {
  const [candidate,chrome]=pair(),file='dom/events/event-handler-attribute-replace-preserves-passive.html';candidate.engine='browserEnv';for(const battery of [candidate,chrome]){battery.reports[0].file=file;battery.reports[0].variant='/'+file;}
  assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing split-Window host evidence');candidate.reports[0].windowHost={model:'inline-handler-sentinel',body:'passed',root:'passed'};for(const status of [0,1]){candidate.reports[0].results[0].status=status;assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'window-host-needs-confirmation');}
});


test('CustomEvent synthetic assertion evidence gates provisional outcomes', () => {
  const file='dom/events/CustomEvent.html';for(const [engine,host] of [['npm',{...SAME_REALM_EVENT_EVIDENCE,customEventSentinel:SAME_REALM_CUSTOM_PROOF}],['browserEnv',{model:'custom-event-sentinel',assertion:'captured-wpt-failure'}]]){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');a.reports[0].windowHost=host;for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}}
});


test('old srcElement listener reports are uncomparable for both local engines', () => {
  const file='dom/events/event-src-element-nullable.html';for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');}
});

test('listener assertion guard keeps native results provisional', () => {
 const [a,b]=pair(),file='dom/events/EventTarget-this-of-listener.html';a.engine='browserEnv';for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');a.reports[0].windowHost={model:'listener-assertion-probe',assertions:'ten-reported'};for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}
});

test('old window error listener reports are uncomparable for both local engines', () => {
  const file='dom/events/window-event-restored-after-throwing-onerror.html';for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');}
});

test('old window composed-path listener reports are uncomparable for both local engines', () => {
  const file='dom/events/window-composed-path.html';for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');}
});

test('old initEvent listener reports are uncomparable for both local engines', () => {
  const file='dom/events/Event-initEvent.html';for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');}
});


test('guarded srcElement outcomes stay provisional', () => {
 const file='dom/events/event-src-element-nullable.html';for(const [engine,assertion] of [['npm','failed-subtest'],['browserEnv','harness-error']]){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');a.reports[0].windowHost={model:'src-element-assertion-probe',assertion};for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}}
});

test('held batch listener reports are uncomparable for both local engines', () => {
  for(const file of HELD_LISTENER_SOURCES) for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');}
});

test('held npm-only listener reports are uncomparable for both local engines', () => {
  for(const file of HELD_NPM_LISTENER_SOURCES) for(const engine of ['npm']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');}
});

test('constructible guard evidence is required and results stay provisional',async()=>{
 const {CONSTRUCTIBLE_SOURCE,CONSTRUCTIBLE_GUARD}=await import('./constructible-listener-guard.mjs');
 for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=CONSTRUCTIBLE_SOURCE;report.reports[0].variant='/dom/events/EventTarget-constructible.any.html';}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');a.reports[0].windowHost={model:'constructible-listener-guard',assertion:CONSTRUCTIBLE_GUARD};for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}}
});
test('guarded init event results remain provisional',()=>{for(const file of ['dom/events/Event-initEvent.html','dom/events/Event-init-while-dispatching.html']) for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}const host=engine==='npm'&&file.endsWith('Event-initEvent.html')?SAME_REALM_EVENT_EVIDENCE:{model:engine==='npm'?'split-vm-global-real-window':'init-event-assertion-probe',initAssertions:'captured-wpt-failures'};assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');a.reports[0].windowHost=host;for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}}});
test('legacy activation evidence gates both local reports', async () => {
 const {LEGACY_ACTIVATION_SOURCE:file}=await import('./legacy-activation-sentinel.mjs');
 for(const engine of ['npm','browserEnv']) {const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/dom/events/legacy-pre-activation-behavior.window.html';}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');a.reports[0].windowHost={model:'legacy-activation-sentinel',assertion:'captured-wpt-failure',binding:engine==='npm'?'split-vm-global':'native-window'};for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}}
});


test('cancelBubble guard evidence is required and results stay provisional',async()=>{
 const {CANCEL_SOURCE,CANCEL_GUARD}=await import('./cancel-bubble-guard.mjs');for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=CANCEL_SOURCE;report.reports[0].variant='/'+CANCEL_SOURCE;}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');a.reports[0].windowHost={model:'cancel-bubble-guard',assertion:CANCEL_GUARD};for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}}
});

test('capture listener guard evidence is required and results stay provisional',async()=>{
 const {CAPTURE_SOURCE,CAPTURE_GUARD}=await import('./capture-listener-guard.mjs');for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=CAPTURE_SOURCE;report.reports[0].variant='/'+CAPTURE_SOURCE;}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');a.reports[0].windowHost={model:'capture-listener-guard',assertion:CAPTURE_GUARD};for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}}
});

test('pre-stopped event proof gates both local reports',async()=>{
 const {PRESTOP_SOURCES,PRESTOP_MODEL}=await import('./prestopped-sentinel.mjs');for(const file of PRESTOP_SOURCES)for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}if(engine==='npm'&&file===CANCELED_SOURCE){for(const report of [a,b])report.reports[0].resources={...CANCELED_RESOURCES};a.reports[0].assertionHost=structuredClone(canceledAssertion.receipt);}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');a.reports[0].windowHost={model:PRESTOP_MODEL};for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}}
});
test('guarded signal native results remain provisional',async()=>{const {SIGNAL_GUARD_SOURCE,SIGNAL_GUARD}=await import('./signal-listener-guard.mjs');const [a,b]=pair();a.engine='browserEnv';for(const report of [a,b]){report.reports[0].file=SIGNAL_GUARD_SOURCE;report.reports[0].variant='/dom/events/AddEventListenerOptions-signal.any.html';}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');a.reports[0].windowHost={model:'signal-listener-guard',assertion:SIGNAL_GUARD};for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}});
test('guarded window path remains provisional',()=>{const file='dom/events/window-composed-path.html';for(const [engine,assertion] of [['npm','failed-subtest'],['browserEnv','harness-error']]){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');a.reports[0].windowHost={model:'window-foo-assertion-v1',assertion};for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}}});


test('npm listener this guard evidence is required and results stay provisional',async()=>{const {THIS_SOURCE,THIS_GUARD}=await import('./npm-listener-this-guard.mjs');const [a,b]=pair();a.engine='npm';for(const report of [a,b]){report.reports[0].file=THIS_SOURCE;report.reports[0].variant='/'+THIS_SOURCE;}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');a.reports[0].windowHost={model:'listener-this-assertion-probe',assertion:THIS_GUARD};for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}});
test('tagName parser results remain provisional',()=>{const file='dom/nodes/Element-tagName.html';for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');a.reports[0].windowHost={model:'tagname-domparser-present-v1'};for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}}});

test('native touch feature stays provisional',()=>{const file='dom/nodes/Document-createEvent-touchevent.window.js';const [a,b]=pair();a.engine='browserEnv';for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/dom/nodes/Document-createEvent-touchevent.window.html';}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');for(const touchFeature of [true,false]){a.reports[0].windowHost={model:'native-touch-feature-v1',touchFeature};for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}}});

test('guarded native window error remains provisional',()=>{const file='dom/events/window-event-restored-after-throwing-onerror.html';const [a,b]=pair();a.engine='browserEnv';for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');a.reports[0].windowHost={model:'native-nested-window-error-v1',assertion:'captured-wpt-failure'};for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}});

test('classList observer outcomes stay provisional',()=>{const file='dom/nodes/Element-classlist.html';for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;a.reports[0].outputSuppressed=true;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}a.reports[0].classicHost={model:'preparsed-document-output-suppressed'};assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');a.reports[0].windowHost={model:'classlist-observer-records-v1'};if(engine==='npm'){Object.assign(a.reports[0],nodeMainUnitFixture(file));b.reports[0].resources=a.reports[0].resources;}for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}}});
test('detached activation remains provisional',()=>{const file='dom/events/Event-dispatch-detached-input-and-change.html';for(const engine of ['npm','browserEnv']){const [a,b]=pair();a.engine=engine;for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file;}assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');a.reports[0].windowHost={model:'attached-input-activation-v1'};for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}}});

test('native cloneNode outcomes require classic host evidence', () => {
  const [candidate,chrome]=pair(),file='dom/nodes/Node-cloneNode.html';candidate.engine='browserEnv';candidate.reports[0].outputSuppressed=true;
  for(const battery of [candidate,chrome]){battery.reports[0].file=file;battery.reports[0].variant='/'+file;}
  assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing classic host evidence');
  candidate.reports[0].classicHost={model:'preparsed-document-output-suppressed'};
  for(const status of [0,1]){candidate.reports[0].results[0].status=status;assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'classic-host-needs-confirmation');}
});

test('npm XML clone outcomes require runtime DOMParser evidence',async()=>{
 const {XML_CLONE_SOURCE:file,XML_CLONE_MODEL:model}=await import('./cohorts/npm-xml-clone.mjs');const [a,b]=pair();a.engine='npm';for(const report of [a,b]){report.reports[0].file=file;report.reports[0].variant='/'+file.replace(/\.js$/,'.html');}
 assert.equal(compareBattery(a,b).variants[0].reason,'missing split-Window host evidence');a.reports[0].windowHost={model};for(const status of [0,1]){a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');}
});

test('range synthetic load requires source-specific evidence for both hosts', async () => {
  const {rangeLoadHost,RANGE_LOAD_CASES}=await import('./range-load-evidence.mjs');
  for(const engine of ['npm','browserEnv']) for(const file of RANGE_LOAD_CASES) {
    const [candidate,chrome]=pair();candidate.engine=engine;
    for(const battery of [candidate,chrome]) {battery.reports[0].file=file;battery.reports[0].variant='/'+file;}
    assert.equal(compareBattery(candidate,chrome).variants[0].outcome,'uncomparable');
    candidate.reports[0].loadHost=rangeLoadHost(engine,file,engine==='browserEnv'?nativeLoadReceipt():undefined);
    for(const status of [0,1]) {candidate.reports[0].results[0].status=status;assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'synthetic-range-load-needs-confirmation');}
    candidate.reports[0].loadHost.source=RANGE_LOAD_CASES.find(x=>x!==file);
    assert.equal(compareBattery(candidate,chrome).variants[0].outcome,'uncomparable');
  }
});

test('held observable passive old results cannot be compared', () => {
  const file='dom/observable/tentative/observable-event-target.window.js';
  for(const engine of ['npm','browserEnv']) for(const status of [0,1]) {
    const [a,b]=pair();a.engine=engine;for(const battery of [a,b]) {battery.reports[0].file=file;battery.reports[0].variant='/'+file.replace(/\.js$/,'.html');}
    a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).variants[0].outcome,'uncomparable');
  }
});

test('guarded observable passive comparison needs exact marker and remains provisional',async()=>{
 const {OBSERVABLE_PASSIVE_SOURCE:file,OBSERVABLE_PASSIVE_GUARD:assertion}=await import('./observable-passive-guard.mjs');
 for(const engine of ['npm','browserEnv'])for(const status of [0,1]){
  const [a,b]=pair();a.engine=engine;for(const battery of [a,b]){battery.reports[0].file=file;battery.reports[0].variant='/'+file.replace(/\.js$/,'.html');}a.reports[0].results[0].status=status;
  for(const windowHost of [undefined,{model:'observable-passive-guard',assertion:'bad'}]){a.reports[0].windowHost=windowHost;assert.equal(compareBattery(a,b).variants[0].outcome,'uncomparable');}
  if(engine==='npm'){a.reports[0].clock='node-real';a.reports[0].outputSuppressed=true;a.reports[0].executedSourceSha256=observableExecutedSourceSha256(file);a.reports[0].windowHost=observableEvidence(file);}else a.reports[0].windowHost={model:'observable-passive-guard',assertion};assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');
 }
});


test('held observable map old results cannot be compared', () => {
  const file='dom/observable/tentative/observable-map.any.js';
  for(const engine of ['npm','browserEnv']) for(const status of [0,1]) {
    const [a,b]=pair();a.engine=engine;for(const battery of [a,b]) {battery.reports[0].file=file;battery.reports[0].variant='/'+file.replace(/\.js$/,'.html');}
    a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).variants[0].outcome,'uncomparable');
  }
});


test('guarded observable map comparison needs exact marker and remains provisional',async()=>{
 const {OBSERVABLE_MAP_SOURCE:file,OBSERVABLE_MAP_GUARD:assertion}=await import('./observable-map-guard.mjs');
 for(const engine of ['npm','browserEnv'])for(const status of [0,1]){
  const [a,b]=pair();a.engine=engine;for(const battery of [a,b]){battery.reports[0].file=file;battery.reports[0].variant='/'+file.replace(/\.js$/,'.html');}a.reports[0].results[0].status=status;
  for(const windowHost of [undefined,{model:'observable-map-guard',assertion:'bad'}]){a.reports[0].windowHost=windowHost;assert.equal(compareBattery(a,b).variants[0].outcome,'uncomparable');}
  if(engine==='npm'){a.reports[0].clock='node-real';a.reports[0].outputSuppressed=true;a.reports[0].executedSourceSha256=observableExecutedSourceSha256(file);a.reports[0].windowHost=observableEvidence(file);}else a.reports[0].windowHost={model:'observable-map-guard',assertion};assert.equal(compareBattery(a,b).subtests[0].outcome,'window-host-needs-confirmation');
 }
});

test('npm textContent pass and fail remain provisional',async()=>{
 const {NPM_TEXTCONTENT:file}=await import('./cohorts/npm-textcontent.mjs');
 for(const status of [0,1]){const [a,b]=pair();a.engine='npm';for(const battery of [a,b]){battery.reports[0].file=file;battery.reports[0].variant='/'+file;}a.reports[0].results[0].status=status;assert.equal(compareBattery(a,b).variants[0].outcome,'uncomparable');a.reports[0].classicHost={model:'preparsed-document-output-suppressed'};assert.equal(compareBattery(a,b).subtests[0].outcome,'classic-host-needs-confirmation');}
});

test('npm interface old load reports are unverified and new outcomes stay provisional',()=>{
 const [candidate,chrome]=pair(),file='dom/interface-objects.html';candidate.engine='npm';
 for(const battery of [candidate,chrome]) {battery.reports[0].file=file;battery.reports[0].variant='/'+file;}
 candidate.reports[0].windowHost={model:'split-vm-global-real-window'};
 assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing precreated load-event evidence');
 candidate.reports[0].loadHost={model:'npm-interface-precreated-load-v1'};
 for(const status of [0,1]){candidate.reports[0].results[0].status=status;assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'precreated-load-needs-confirmation');}
});
