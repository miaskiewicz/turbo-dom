import { chromeDeliveryFixture } from './test-support/chrome-delivery-fixture.mjs';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {FORM_DATA_HOST_SOURCE, FORM_DATA_HOST_MODEL, FORM_DATA_HOST_RESOURCES, FORM_DATA_HOST_PROOF, validFormDataHostResources} from './form-data-host-proof.mjs';
import {expectsWindowHost, validWindowHost} from './cohorts/npm-window-events.mjs';
import {provisionalHost} from './battery-plan.mjs';
import {makeDocumentProbe} from './nodes-document-worker.mjs';

test('native File host route requires pinned source and provisional evidence',()=>{
  assert.equal(validFormDataHostResources(FORM_DATA_HOST_SOURCE,FORM_DATA_HOST_RESOURCES),true);
  for(const key of Object.keys(FORM_DATA_HOST_RESOURCES)) assert.equal(validFormDataHostResources(FORM_DATA_HOST_SOURCE,{...FORM_DATA_HOST_RESOURCES,[key]:'bad'}),false);
  assert.equal(expectsWindowHost('browserEnv',FORM_DATA_HOST_SOURCE),true);
  assert.equal(validWindowHost('browserEnv',{file:FORM_DATA_HOST_SOURCE}),false);
  const row={file:FORM_DATA_HOST_SOURCE,fileHostProof:true,windowHost:{model:FORM_DATA_HOST_MODEL,proof:'brand-bytes-form-event',scope:'provisional'}};
  assert.equal(validWindowHost('browserEnv',row),true);
  for(const fileHostProof of [undefined,false,null,'true']) assert.equal(validWindowHost('browserEnv',{...row,fileHostProof}),false);
  for (const version of ['v1','v2']) assert.equal(validWindowHost('browserEnv',{...row,windowHost:{...row.windowHost,model:'experimental-byte-file-formdata-'+version}}),false);
  assert.equal(validFormDataHostResources(FORM_DATA_HOST_SOURCE,{...FORM_DATA_HOST_RESOURCES,'extra.js':'bad'}),false);
  assert.equal(validWindowHost('browserEnv',{...row,windowHost:{...row.windowHost,scope:'certified'}}),false);
  assert.equal(provisionalHost('browserEnv',{args:[FORM_DATA_HOST_SOURCE]}),'experimental-file-formdata-host');
  assert.equal(expectsWindowHost('npm',FORM_DATA_HOST_SOURCE),true);
  assert.equal(validWindowHost('npm',{file:FORM_DATA_HOST_SOURCE}),false);
});

test('File host proof rejects absent and fake providers before fixture runs',async()=>{
  assert.equal(await vm.runInNewContext(FORM_DATA_HOST_PROOF,{}),false);
  const fake={Uint8Array,Blob:class Blob {},File:class File {},FormData:class FormData {},TypeError};
  assert.equal(await vm.runInNewContext(FORM_DATA_HOST_PROOF,fake),false);
  const script=makeDocumentProbe(['throw Error("should not run")'],false,0,false,false,false,false,false,false,false,false,false,false,false,false,true);
  const result=JSON.parse(await vm.runInNewContext(script,{}));
  assert.equal(result.outcome,'unsupported');
  assert.deepEqual(result.results,[]);
});

test('native File host guard catches omitted tests and swallowed assertions', {skip:!process.env.WPT_ROOT || !process.env.WPT_DOCUMENT_PROBE}, async()=>{
  const {mkdtempSync,readFileSync,rmSync,writeFileSync}=await import('node:fs');
  const {join}=await import('node:path');
  const {tmpdir}=await import('node:os');
  const {spawnSync}=await import('node:child_process');
  const {FORM_DATA_HOST_NAMES}=await import('./form-data-host-proof.mjs');
  const dir=mkdtempSync(join(tmpdir(),'wpt-file-host-'));
  try {
    const harness=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8');
    const html=join(dir,'fixture.html'),probe=join(dir,'probe.js');
    writeFileSync(html,'<!doctype html><body></body>');
    const execute=(count,swallow,fail)=>{
      const tests=FORM_DATA_HOST_NAMES.slice(0,count).map((name,index)=>`test(()=>assert_true(${fail&&index===0?'false':'true'}),${JSON.stringify(name)});`).join('')+(swallow===true?'globalThis.assert_true=()=>{};':swallow==='throw'?'globalThis.assert_true=()=>{throw new TypeError("broken")};':'');
      writeFileSync(probe,makeDocumentProbe([harness,tests],false,0,...Array(12).fill(false),true));
      const run=spawnSync(process.env.WPT_DOCUMENT_PROBE,[probe,html,'--experimental-file-host'],{encoding:'utf8',timeout:12000});
      assert.equal(run.status,0,run.stderr);return JSON.parse(run.stdout);
    };
    assert.equal(execute(3,false,false).reason,'File host WPT subtest count mismatch');
    assert.equal(execute(4,true,false).reason,'File host assertion sentinel failed');
    assert.equal(execute(4,'throw',false).reason,'File host assertion sentinel failed');
    const actual=execute(4,false,true);
    assert.equal(actual.results.length,4);
    assert.equal(actual.results[0].status,1);
    assert.equal(actual.complete.status,0);
    assert.equal(actual.fileHostProof,true);
  } finally {rmSync(dir,{recursive:true,force:true});}
});

test('native File host passes and failures stay provisional',async()=>{
  const {compareBattery}=await import('./test-support/native-assertion-unit-adapters.mjs');
  const base={file:FORM_DATA_HOST_SOURCE,variant:'/'+FORM_DATA_HOST_SOURCE,outcome:'complete',complete:{status:0},resources:FORM_DATA_HOST_RESOURCES,results:[{name:'case',status:0}]};
  const native={revision:'x',scope:'dom',engine:'browserEnv',reports:[structuredClone(base)]};
  const control=structuredClone(base); control.browserVersion='158.0.8127.88';
  const chrome={revision:'x',scope:'dom',engine:'chrome',binaryHashes:{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'},reports:[chromeDeliveryFixture(control)]};
  assert.equal(compareBattery(native,chrome).variants[0].outcome,'uncomparable');
  native.reports[0].fileHostProof=true;
  native.reports[0].windowHost={model:FORM_DATA_HOST_MODEL,proof:'brand-bytes-form-event',scope:'provisional'};
  for(const status of [0,1]) {
    native.reports[0].results[0].status=status;
    assert.equal(compareBattery(native,chrome).subtests[0].outcome,'window-host-needs-confirmation');
  }
});
