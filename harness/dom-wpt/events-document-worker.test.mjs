import { test } from 'node:test';
import { createHash } from 'node:crypto';
import assert from 'node:assert/strict';
import { chmodSync, mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import {validNativeAssertionHost} from './native-assertion-delivery.mjs';
import { EVENT_DOCUMENT_CASES } from './events-document-worker.mjs';

const worker = fileURLToPath(new URL('./events-document-worker.mjs', import.meta.url));
const file = 'dom/events/Event-dispatch-target-moved.html';
function expected(root) { return JSON.stringify(Object.fromEntries([file,'resources/testharness.js'].map(name => [name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]))); }
function fixture(html, fn) {
  const root = mkdtempSync(join(tmpdir(), 'wpt-event-document-'));
  try {
    mkdirSync(join(root, 'resources'));
    mkdirSync(join(root, 'dom/events'), { recursive: true });
    writeFileSync(join(root, 'resources/testharness.js'), 'function harnessMarker() {}');
    writeFileSync(join(root, file), html);
    const probe = join(root, 'probe');
    writeFileSync(probe, `#!/usr/bin/env node
const fs=require('node:fs');
if (!fs.readFileSync(process.argv[3],'utf8').includes('id="target"'))process.exit(3);
if (!fs.readFileSync(process.argv[2],'utf8').includes('eventFixture'))process.exit(4);
process.stdout.write(JSON.stringify({results:[{name:'fixture',status:0}],complete:{status:0}}));`);
    chmodSync(probe, 0o755);
    return fn(root, probe);
  } finally { rmSync(root, { recursive: true, force: true }); }
}

test('event document adapter supplies authored tree and scripts', () => {
  fixture('<script src="/resources/testharness.js"></script><div id="target"></div><script>function eventFixture() {}</script>', (root, probe) => {
    const run = spawnSync(process.execPath, [worker, root, file, probe, expected(root)], { encoding: 'utf8' });
    assert.equal(run.status, 0, run.stderr);
    assert.equal(JSON.parse(run.stdout).results[0].name, 'fixture');
  });
});

test('event adapter rejects unreviewed and asynchronous fixtures', () => {
  fixture('<script src="/resources/testharness.js"></script><script>promise_test(async () => {});</script>', (root, probe) => {
    const asyncRun = spawnSync(process.execPath, [worker, root, file, probe, expected(root)], { encoding: 'utf8' });
    assert.equal(asyncRun.status, 0);
    assert.equal(JSON.parse(asyncRun.stdout).outcome, 'unsupported');
    const unreviewed = spawnSync(process.execPath, [worker, root, 'dom/events/Event-dispatch-redispatch.html', probe], { encoding: 'utf8' });
    assert.equal(unreviewed.status, 0);
    assert.equal(JSON.parse(unreviewed.stdout).outcome, 'unsupported');
  });
});

test('event fixture list keeps host-dependent cases excluded', () => {
  assert.ok(EVENT_DOCUMENT_CASES.includes('dom/events/Event-type.html'));
  assert.ok(EVENT_DOCUMENT_CASES.includes(file));
  assert.ok(EVENT_DOCUMENT_CASES.includes('dom/events/Event-dispatch-order-at-target.html'));
  assert.ok(!EVENT_DOCUMENT_CASES.includes('dom/events/Event-stopImmediatePropagation.html'));
});

test('synthetic event dispatch runs in native authored document', { skip: !process.env.WPT_DOCUMENT_PROBE || !(process.env.WPT_CHECKOUT || process.env.WPT_ROOT) }, () => {
  const root = mkdtempSync(join(tmpdir(), 'wpt-event-native-'));
  try {
    mkdirSync(join(root, 'resources'));
    mkdirSync(join(root, 'dom/events'), { recursive: true });
    const harness=readFileSync(join(process.env.WPT_CHECKOUT || process.env.WPT_ROOT,'resources/testharness.js'),'utf8');
    assert.equal(createHash('sha256').update(harness).digest('hex'),'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa');
    writeFileSync(join(root,'resources/testharness.js'),harness);
    writeFileSync(join(root, file), `<script src="/resources/testharness.js"></script>
      <div id="parent"><button id="target"></button></div><script>
      test(() => { const parent=document.getElementById('parent'), target=document.getElementById('target');
        let count=0; parent.addEventListener('custom', () => count++);
        target.dispatchEvent(new Event('custom', {bubbles:true}));
        if(count!==1)throw Error('missing event'); }, 'event dispatch');</script>`);
    const run = spawnSync(process.execPath, [worker, root, file, process.env.WPT_DOCUMENT_PROBE, expected(root)], { encoding:'utf8', timeout:15000 });
    assert.equal(run.status, 0, run.stderr);
    const output = JSON.parse(run.stdout);
    assert.deepEqual(output.results.map(({name, status}) => [name, status]), [['event dispatch', 0]]);
    assert.equal(output.complete.status, 0);
    assert.equal(validNativeAssertionHost(output.assertionHost),true);
    writeFileSync(join(root, 'resources/testharness.js'), `
      let onResult, onComplete;
      function setup() {}
      function add_result_callback(fn) { onResult = fn; }
      function add_completion_callback(fn) { onComplete = fn; }
      function test(fn, name) { try { fn(); onResult({name,status:0}); }
        catch(e) { onResult({name,status:1,message:String(e)}); } }
      function done() { onComplete([], {status:0}); }
    `);
    const unpinned=spawnSync(process.execPath,[worker,root,file,process.env.WPT_DOCUMENT_PROBE,expected(root)],{encoding:'utf8',timeout:15000});
    assert.equal(unpinned.status,0,unpinned.stderr);const rejected=JSON.parse(unpinned.stdout);
    assert.equal(rejected.outcome,'harness-error');assert.equal(rejected.complete,null);
    assert.equal(validNativeAssertionHost(rejected.assertionHost),false);
  } finally { rmSync(root, { recursive:true, force:true }); }
});

test('interface fixture retains its native load event after Event is deleted', {skip:!process.env.WPT_ROOT || !process.env.WPT_DOCUMENT_PROBE}, async () => {
  const {createHash}=await import('node:crypto');
  const {readFileSync}=await import('node:fs');
  const root=process.env.WPT_ROOT,file='dom/interface-objects.html';
  const resources=Object.fromEntries([file,'resources/testharness.js','resources/testharnessreport.js'].map(path=>[path,createHash('sha256').update(readFileSync(`${root}/${path}`)).digest('hex')]));
  const run=spawnSync(process.execPath,[worker,root,file,process.env.WPT_DOCUMENT_PROBE,JSON.stringify(resources)],{encoding:'utf8',timeout:15000});
  assert.equal(run.status,0,run.stderr);
  const result=JSON.parse(run.stdout);
  assert.equal(result.complete.status,0);
  assert.equal(result.results.length,23);
  assert.deepEqual(result.loadHost,{model:'precreated-load-interface-objects-v3',assertion:'captured-wpt-failure',rows:'23-names',enumeration:'counted-sentinel'});
  assert.equal(result.outputSuppressed,true);
  assert.deepEqual(result.resources,resources);
});


test('throwing listener fixture requires exact reviewed bytes', async () => {
  const { validReviewedEvent } = await import('./events-document-worker.mjs');
  const file='dom/events/Event-dispatch-throwing.html';
  assert.ok(EVENT_DOCUMENT_CASES.includes(file));
  assert.equal(validReviewedEvent(file, {[file]:'3dfd628b864a8d187819b8e3bb62a5c65d6d617af7478eecd449b64034a4eb7f'}), true);
  assert.equal(validReviewedEvent(file, {[file]:'wrong'}), false);
});


test('non-callable listener fixture requires exact reviewed bytes', async () => {
  const { validReviewedEvent } = await import('./events-document-worker.mjs');
  const file='dom/events/EventListener-handleEvent-not-callable-after-caught-exception.html';
  assert.ok(EVENT_DOCUMENT_CASES.includes(file));
  assert.equal(validReviewedEvent(file, {[file]:'3a6a644cff8bc37f6d7d7cb4d5eaaa96775707dbd0f46533010727904139528d'}), true);
  assert.equal(validReviewedEvent(file, {[file]:'wrong'}), false);
});


test('error restoration fixture requires exact reviewed bytes', async () => {
  const { validReviewedEvent } = await import('./events-document-worker.mjs');
  const file='dom/events/window-event-restored-after-throwing-onerror.html';
  assert.ok(EVENT_DOCUMENT_CASES.includes(file));
  assert.equal(validReviewedEvent(file, {[file]:'30bf27ef66f64e8a518abb41e192a60ea83e3b2f05cb7674e625b3254a8859eb'}), true);
  assert.equal(validReviewedEvent(file, {[file]:'wrong'}), false);
});


test('platform listener fixture requires exact reviewed bytes', async () => {
  const { validReviewedEvent } = await import('./events-document-worker.mjs');
  const file='dom/events/EventTarget-add-listener-platform-object.html';
  assert.ok(EVENT_DOCUMENT_CASES.includes(file));
  assert.equal(validReviewedEvent(file, {[file]:'154c5d4765e20ed038833b12a3edacecfbd118343d1f6f2d5f7b3daa7a2b6efe'}), true);
  assert.equal(validReviewedEvent(file, {[file]:'wrong'}), false);
});


test('native event subclass host requires reviewed bytes', async () => {
  const { validReviewedEvent } = await import('./events-document-worker.mjs');
  const file='dom/events/Event-subclasses-constructors.html';
  assert.equal(validReviewedEvent(file, {[file]:'a8f6483d991ba5e6cefef9e7a3e599d04c4855a8ba93633992e83c4ac2ae7e98'}), true);
  assert.equal(validReviewedEvent(file, {[file]:'wrong'}), false);
});


test('wheel fixture source must match the reviewed bytes', async () => {
  const {validReviewedEvent}=await import('./events-document-worker.mjs');const {WHEEL_HANDLER_SOURCE:file,WHEEL_HANDLER_SHA:hash}=await import('./cohorts/npm-window-events.mjs');
  assert.equal(validReviewedEvent(file,{[file]:hash}),true);assert.equal(validReviewedEvent(file,{[file]:'changed'}),false);
});

test('wheel sentinel fails closed if either inline handler is inert', async () => {
  const vm=await import('node:vm');const {makeGeneratedProbe}=await import('./browser-env-generated.mjs');
  const sandbox={};sandbox.window=sandbox;sandbox.Event=class{};
  const element=failAt=>{let dispatches=0;return {hasAttribute:()=>false,setAttribute(){},removeAttribute(){},dispatchEvent(){if(++dispatches!==failAt)sandbox.__wptInlineWheelSentinel=false;}}};
  for(const [bodyFail,rootFail] of [[1,0],[2,0],[0,1],[0,2]]){sandbox.document={body:element(bodyFail),documentElement:element(rootFail)};await assert.rejects(vm.runInNewContext(makeGeneratedProbe([],{wheelSentinel:true}),sandbox),/inline wheel handler did not run/);}
});


test('native CustomEvent sentinel fails when listener or assertion is swallowed', {skip:!process.env.WPT_ROOT || !process.env.WPT_PARITY_PROBE}, async () => {
  const {makeGeneratedProbe}=await import('./browser-env-generated.mjs');const harness=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8');const dir=mkdtempSync(join(tmpdir(),'wpt-custom-native-'));
  try {for(const [mode,inject,success] of [['normal','',true],['no-dispatch','Element.prototype.dispatchEvent=function(){return true}',false],['swallowed','globalThis.assert_unreached=()=>{}',false],['setup-throws','document.createEvent=()=>{throw Error("setup failed")}',false]]){const path=join(dir,mode+'.js');let source=makeGeneratedProbe([harness,`test(()=>{},"fixture");`],{customEventSentinel:true});const boundary='      if(i===0){';assert.equal(source.split(boundary).length,2);source=source.replace(boundary,'if(i===0){'+inject+'}\n'+boundary);writeFileSync(path,source);const run=spawnSync(process.env.WPT_PARITY_PROBE,[path],{encoding:'utf8',timeout:12000});if(success){assert.equal(run.status,0,run.stderr);const data=JSON.parse(run.stdout);assert.deepEqual(data.results.map(x=>x.name),['fixture']);assert.equal(data.windowHost.assertion,'captured-wpt-failure');assert.equal(validNativeAssertionHost(data.assertionHost),true);}else assert.notEqual(run.status,0,mode);}} finally {rmSync(dir,{recursive:true,force:true});}
});


test('listener assertion guard rejects missing or altered event errors', {skip:!process.env.WPT_ROOT || !process.env.WPT_PARITY_PROBE}, async () => {
  const {makeGeneratedProbe}=await import('./browser-env-generated.mjs');const {LISTENER_ASSERTION_GUARD,validListenerAssertionEvidence}=await import('./events-document-worker.mjs');const harness=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8'),dir=mkdtempSync(join(tmpdir(),'wpt-listener-guard-'));
  try {for(const [mode,inject,valid] of [['normal','',true],['no-element-dispatch','Element.prototype.dispatchEvent=function(){return true}',false],['swallowed','globalThis.assert_unreached=()=>{}',false]]){const path=join(dir,mode+'.js');writeFileSync(path,makeGeneratedProbe([harness,inject,LISTENER_ASSERTION_GUARD],{listenerErrorProbe:true}));const run=spawnSync(process.env.WPT_PARITY_PROBE,[path],{encoding:'utf8',timeout:12000});assert.equal(run.status,0,run.stderr);const data=JSON.parse(run.stdout);assert.equal(validListenerAssertionEvidence(data),valid,mode);if(mode==='normal')assert.equal(validNativeAssertionHost(data.assertionHost),true);}}finally{rmSync(dir,{recursive:true,force:true});}
});

test('listener assertion source and evidence are exact', async () => {
  const {validReviewedEvent,validListenerAssertionEvidence}=await import('./events-document-worker.mjs');const {LISTENER_THIS_SOURCE:file,LISTENER_THIS_SHA:hash}=await import('./cohorts/npm-window-events.mjs');
  assert.equal(validReviewedEvent(file,{[file]:hash}),true);assert.equal(validReviewedEvent(file,{[file]:'changed'}),false);assert.equal(validListenerAssertionEvidence({complete:{status:1,message:'wrong'},listenerErrors:[]}),false);
});


test('either listener probe timeout is reported as timeout with resource evidence', async () => {
  const {probeTimeoutResult}=await import('./probe-timeout.mjs');const resources={'dom/events/EventTarget-this-of-listener.html':'hash'};
  for(const phase of ['guard','fixture']){const result=probeTimeoutResult({error:{code:'ETIMEDOUT'}},'dom/events/EventTarget-this-of-listener.html',resources);assert.equal(result.outcome,'timeout',phase);assert.deepEqual(result.resources,resources);assert.deepEqual(result.results,[]);}
});
