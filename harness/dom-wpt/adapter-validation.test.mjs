import {auditNativeAssertionFixture as rawAuditPair} from './test-support/native-assertion-unit-fixture.mjs';
import {nativeClassicReceipt} from './test-support/native-classic-receipt.mjs';
import { comparatorDeliveryFixtures } from './test-support/chrome-delivery-fixture.mjs';
import test from 'node:test';
import assert from 'node:assert/strict';

import { provisionalHost } from './battery-plan.mjs';
import { ABORT_PROOF_SOURCES } from './abort-listener-proof.mjs';
import { validClassicEvidence, NATIVE_DEFERRED_TAIL_CASES, NATIVE_DEFERRED_TAIL_MODEL } from './cohorts/range-classic.mjs';

function auditPair(candidate,chrome,plan) { comparatorDeliveryFixtures(candidate,chrome); return rawAuditPair(candidate,chrome,plan); }
function fixture() {
  const row = {file:'dom/unknown.html', variant:'/dom/unknown.html', type:'testharness',
    outcome:'complete', complete:{status:0}, resources:{'dom/unknown.html':'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)},results:[{name:'a',status:0}]};
  const candidate={engine:'npm',revision:'x',scope:'dom',reports:[row]};
  const chrome={engine:'chrome',revision:'x',scope:'dom',binaryHashes:{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'},
    reports:[{...structuredClone(row),browserVersion:'158.0.8127.88'}]};
  const plan={commonVariants:[{source:row.file,url:row.variant,provisional:{npm:null}}]};
  return {candidate,chrome,plan};
}

test('real comparator rejects independent integrity mutations',()=>{
  const {candidate,chrome,plan}=fixture();
  const audit=auditPair(candidate,chrome,plan);
  assert.equal(audit.summary.integrityEscapes,0);
  assert.equal(audit.summary.integrityControls,3);
  assert.deepEqual(audit.rows[0].integrity.map(row=>row.result),['uncomparable','uncomparable','excluded']);
});

test('audit exposes lost generic frame evidence without certifying host',()=>{
  const {candidate,chrome,plan}=fixture();
  candidate.reports[0].frameHost={frames:[{replaced:true}],namedGlobals:[]};
  const audit=auditPair(candidate,chrome,plan);
  assert.deepEqual(audit.rows[0].baseline.outcomes,['staged-frame-needs-confirmation']);
  const removed=audit.rows[0].mutations.find(row=>row.mode==='remove');
  assert.equal(removed.changed,true);
  assert.equal(removed.result,'compared');
  assert.deepEqual(removed.outcomes,['pass']);
  assert.equal(removed.lostProvisional,true);
  assert.equal(audit.summary.lostProvisionalMutations,2);
});

test('unused claimed host evidence stays visible as unguarded',()=>{
  const {candidate,chrome,plan}=fixture();
  candidate.reports[0].windowHost={model:'invented'};
  const audit=auditPair(candidate,chrome,plan);
  assert.equal(audit.summary.unchangedEvidenceMutations,2);
  assert.equal(audit.rows[0].plannedProvisional,null);
});

test('Chrome failures cannot count as independently assessed controls',()=>{
  const {candidate,chrome,plan}=fixture();
  chrome.reports[0].results[0].status=1;
  const audit=auditPair(candidate,chrome,plan);
  assert.equal(audit.summary.independentlyAssessedVariants,0);
  assert.ok(audit.rows[0].integrity.every(row=>!row.independentlyAssessed));
});

test('full report selection guard runs before local mutation',()=>{
  const {candidate,chrome,plan}=fixture();
  candidate.selection={sha256:'a'.repeat(64),planSha256:'b'.repeat(64),variants:1};
  assert.throws(()=>auditPair(candidate,chrome,plan),/selection mismatch/);
});

test('all native abort assertion hosts have a planner boundary',()=>{
  for(const file of ABORT_PROOF_SOURCES)
    assert.equal(provisionalHost('browserEnv',{script:'browser-env-generated.mjs',args:[file]}),'abort-listener-assertion-proof');
  assert.equal(provisionalHost('chrome',{args:[ABORT_PROOF_SOURCES[0]]}),null);
  assert.equal(provisionalHost('browserEnv',{script:'browser-env-async.mjs',args:[ABORT_PROOF_SOURCES[1]]}),'virtual-clock');
});

test('Range origin and tail aliases have guarded canonical copies',()=>{
  for(const file of NATIVE_DEFERRED_TAIL_CASES) {
    const host=nativeClassicReceipt({origin:'http://wpt.test/'+file,parserTail:NATIVE_DEFERRED_TAIL_MODEL});
    assert.equal(validClassicEvidence(host,file,'browserEnv'),true);
    for(const field of ['origin','parserTail']) {
      const missing={...host};delete missing[field];
      assert.equal(validClassicEvidence(missing,file,'browserEnv'),false);
      assert.equal(validClassicEvidence({...host,[field]:'fake'},file,'browserEnv'),false);
    }
  }
});

test('XML contextual fragment alias has a guarded canonical copy',()=>{
  const file='dom/nodes/Node-contains-xml.xml';
  const host={model:'preparsed-document-output-suppressed',contextualFragment:'present'};
  assert.equal(validClassicEvidence(host,file,'browserEnv'),true);
  assert.equal(validClassicEvidence({...host,contextualFragment:undefined},file,'browserEnv'),false);
  assert.equal(validClassicEvidence({...host,contextualFragment:'fake'},file,'browserEnv'),false);
});

test('suppressed name-validation output remains provisional for real pass and fail',()=>{
  for(const engine of ['npm','browserEnv']) {
    const {candidate,chrome,plan}=fixture();candidate.engine=engine;
    const file='dom/nodes/name-validation.html',variant='/'+file;
    Object.assign(candidate.reports[0],{file,variant,outputSuppressed:true});
    Object.assign(chrome.reports[0],{file,variant});
    candidate.reports[0].resources[file]=chrome.reports[0].resources[file]='a'.repeat(64);
    plan.commonVariants=[{source:file,url:variant,provisional:{[engine]:null}}];
    assert.equal(provisionalHost(engine,{args:[file]}),'suppressed-harness-output');
    for(const status of [0,1]) {
      candidate.reports[0].results[0].status=status;
      const audit=auditPair(candidate,chrome,plan);
      assert.deepEqual(audit.rows[0].baseline.outcomes,['window-host-needs-confirmation']);
      assert.ok(audit.rows[0].mutations.every(row=>row.result==='uncomparable'));
    }
  }
});

test('native classic suppression markers reject missing and false claims',async()=>{
  const {validWindowHost}=await import('./cohorts/npm-window-events.mjs');
  for(const file of ['dom/nodes/DOMImplementation-createHTMLDocument.html','dom/nodes/Element-classlist.html','dom/nodes/Element-matches-active-pseudo-class.html','dom/nodes/Node-cloneNode.html'])
    for(const outputSuppressed of [undefined,false,null,'true'])
      assert.equal(validWindowHost('browserEnv',{file,outputSuppressed}),false);
});

test('native output suppression changes rendered report while preserving real results',
  {skip:!process.env.WPT_ROOT || !process.env.WPT_DOCUMENT_PROBE},async()=>{
  const {makeDocumentProbe}=await import('./nodes-document-worker.mjs');
  const {readFileSync,writeFileSync,mkdtempSync,rmSync}=await import('node:fs');
  const {join}=await import('node:path');const {tmpdir}=await import('node:os');
  const {spawnSync}=await import('node:child_process');
  const dir=mkdtempSync(join(tmpdir(),'output-suppression-control-'));
  try {
    const fixture=join(dir,'fixture.html'),probe=join(dir,'probe.js');
    writeFileSync(fixture,'<!doctype html><body></body>');
    const harness=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8');
    const original=makeDocumentProbe([harness,"test(()=>assert_true(true),'pass');test(()=>assert_true(false),'real fail');"],false);
    const changed=original.replace('explicit_done:true, output:false','explicit_done:true, output:true');
    assert.notEqual(changed,original);
    for(const [code,expectedLog] of [[original,false],[changed,true]]) {
      writeFileSync(probe,`(async()=>{const r=JSON.parse(await ${code});r.logPresent=!!document.getElementById('log');return JSON.stringify(r)})()`);
      const run=spawnSync(process.env.WPT_DOCUMENT_PROBE,[probe,fixture],{encoding:'utf8',timeout:12000});
      assert.equal(run.status,0,run.stderr);
      const result=JSON.parse(run.stdout);
      assert.equal(result.complete.status,0);
      assert.deepEqual(result.results.map(row=>[row.name,row.status]),[['pass',0],['real fail',1]]);
      assert.equal(result.logPresent,expectedLog);
    }
  } finally {rmSync(dir,{recursive:true,force:true})}
});
