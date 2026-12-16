import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdtempSync,rmSync} from 'node:fs';
import {join} from 'node:path';
import {tmpdir} from 'node:os';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import captured from './fixtures/native-assertion-delivery-canonical.json' with {type:'json'};
import {ASSERTION_FAILURES} from './assertion-delivery-proof.mjs';
import {nativeAssertionData,validNativeAssertionHost,NATIVE_ASSERTION_CAPTURE_SHA256} from './native-assertion-delivery.mjs';
import {requiresNativeAssertion,validNativeAssertionEvidence,NATIVE_ASSERTION_SOURCES} from './native-assertion-scope.mjs';
import {makeGeneratedProbe} from './browser-env-generated.mjs';
import {makeDocumentProbe} from './nodes-document-worker.mjs';
import {makeAsyncProbe} from './browser-env-async.mjs';
const root=process.env.WPT_TEST_ROOT,probe=process.env.WPT_HOST_PARITY_PROBE,asyncProbe=process.env.WPT_HOST_ASYNC_PROBE;
const fixture=()=>({...structuredClone(captured.receipt),captureSha256:NATIVE_ASSERTION_CAPTURE_SHA256}); // Schema mocks only.
test('native admission preserves original rows and rejects each missing or forged receipt field',()=>{
 const rows=[{name:'original failure',status:1,message:'unchanged WPT failure'}],complete={status:0};
 const good={results:rows,complete,assertionHost:fixture()};assert.equal(nativeAssertionData(good),good);
 for(const mutate of [d=>delete d.assertionHost,d=>d.assertionHost.model='wrong',d=>d.assertionHost.captureSha256='wrong',d=>d.assertionHost.harnessSha256='wrong',d=>d.assertionHost.deliveredHarnessSha256='wrong',d=>d.assertionHost.startupSha256='wrong',d=>d.assertionHost.engineRoots=false,d=>d.assertionHost.assertionRoot=false,d=>d.assertionHost.registrationRoot=false,d=>d.assertionHost.observations.pop(),d=>d.assertionHost.observations.push(d.assertionHost.observations[0]),...['callable','identityMatches','threw','assertionPrototypeMatches'].map(key=>d=>d.assertionHost.observations[0][key]=false),d=>d.assertionHost.observations[0].message='wrong']) {
  const data={results:rows,complete,assertionHost:fixture()};mutate(data);const rejected=nativeAssertionData(data);assert.equal(rejected.outcome,'harness-error');assert.equal(rejected.results,rows);assert.equal(rejected.originalComplete,complete);assert.equal(rejected.complete,null);
 }
 assert.equal(new Set(NATIVE_ASSERTION_SOURCES).size,367);
 assert.equal(requiresNativeAssertion('dom/nodes/Element-childElement-null-xhtml.xhtml'),true);
 assert.equal(validNativeAssertionEvidence('browserEnv',{file:'dom/nodes/Element-childElement-null-xhtml.xhtml',assertionHost:fixture()}),true);
 assert.equal(validNativeAssertionEvidence('browserEnv',{file:'dom/nodes/Element-childElement-null-xhtml.xhtml'}),false);
 assert.equal(validNativeAssertionEvidence('npm',{file:'dom/nodes/Element-childElement-null-xhtml.xhtml'}),true);
});
function harness(){const text=readFileSync(join(root,'resources/testharness.js'),'utf8');assert.equal(createHash('sha256').update(text).digest('hex'),'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa');return text;}
function execute(executable,source,mode){const dir=mkdtempSync(join(tmpdir(),'native-assertion-delivery-'));try{const file=join(dir,'probe.js');writeFileSync(file,source);const run=spawnSync(executable,[file],{encoding:'utf8',timeout:12000,maxBuffer:4_000_000,env:{...process.env,TURBO_DOM_WPT_CONFORMANCE:mode}});assert.equal(run.status,0,run.stderr);assert.match(run.stderr,new RegExp('"mode":"'+mode+'"'));return JSON.parse(run.stdout);}finally{rmSync(dir,{recursive:true,force:true});}}
for(const mode of ['chrome-158','spec'])for(const [name,make,executable]of [['generated',scripts=>makeGeneratedProbe(scripts),probe],['document',scripts=>makeDocumentProbe(scripts,false),probe],['async',scripts=>makeAsyncProbe(scripts),asyncProbe]]) {
 test('real '+name+' '+mode+' keeps single_test and all original named results',{skip:!root||!executable},()=>{
  const data=execute(executable,make([harness(),"setup({single_test:true});assert_true(true);done();"]),mode);assert.equal(data.complete.status,0);assert.equal(data.results.length,1);assert.equal(data.results[0].status,0);assert.equal(validNativeAssertionHost(data.assertionHost),true);
 });
 test('real '+name+' '+mode+' catches every helper neutralization and error forgery',{skip:!root||!executable},()=>{
  const faults=[...ASSERTION_FAILURES.map(({name})=>name+'=()=>{};'),"assert_true=()=>{throw new Error('assert_true: expected true got false')};","assert_true=()=>{throw Object.assign(Object.create(AssertionError.prototype),{message:'assert_true: expected true got false'})};","TypeError=Error;","const stringify=JSON.stringify;assert_true=()=>{};JSON.stringify=data=>stringify({...data,assertionHost:"+JSON.stringify(fixture())+"});"];
  for(const fault of faults){const data=execute(executable,make([harness(),fault+"test(()=>{},'original fixture');"]),mode);assert.equal(data.results.length,1);assert.equal(data.results[0].name,'original fixture');assert.equal(data.results[0].status,0);assert.equal(validNativeAssertionHost(data.assertionHost),false,fault);const rejected=nativeAssertionData(data);assert.equal(rejected.outcome,'harness-error');assert.equal(rejected.results,data.results);}
 });
}

for(const mode of ['chrome-158','spec']) {
 test('real native '+mode+' keeps the exact reviewed is_html prelude',{skip:!root||!probe},()=>{
  const data=execute(probe,makeDocumentProbe(['var is_html = true;',harness(),"test(()=>assert_true(is_html),'healthy is_html prefix');"],false,1),mode);assert.equal(data.complete.status,0);assert.equal(data.results.length,1);assert.equal(data.results[0].status,0);assert.equal(validNativeAssertionHost(data.assertionHost),true);
 });
 test('real native '+mode+' rejects pre-capture getter, data, publisher and intrinsic spoofs',{skip:!root||!probe},()=>{
  const h=harness(),start=h.indexOf('function assert_wrapper(...args) {'),end=h.indexOf('\n        expose(assert_wrapper, name);',start),wrapper=h.slice(start,end).trim();assert.ok(start>0&&end>start);
  const fake="function(value){if(value===false)throw new AssertionError('assert_true: expected true got false')}",cloned="(()=>{const f="+fake+",Test={statuses:{TIMEOUT:2,PASS:0,FAIL:1}},settings={debug:false,output:false},tests={};return "+wrapper+"})()";
  const prefixes=["globalThis.__fakeAssertTrue="+fake+";Object.defineProperty(globalThis,'assert_true',{configurable:true,get(){return __fakeAssertTrue},set(){}});","Object.defineProperty(globalThis,'assert_true',{value:"+fake+",writable:false,configurable:true});","Object.defineProperty(globalThis,'assert_true',{value:"+cloned+",writable:false,configurable:true});","self={};","Object.getPrototypeOf=()=>null;","Reflect.apply=()=>undefined;"];
  for(const prefix of prefixes){const data=execute(probe,makeDocumentProbe([prefix,h,"test(()=>assert_true(0),'must be a real failure');"],false,1),mode);assert.equal(nativeAssertionData(data).outcome,'harness-error',prefix);assert.equal(validNativeAssertionHost(data.assertionHost),false,prefix);}
 });
 test('real native '+mode+' rejects changed helper bytes and late apply poisoning',{skip:!root||!probe},()=>{
  const changed=execute(probe,makeGeneratedProbe([harness()+'\n// unreviewed helper bytes',"test(()=>{},'original fixture');"]),mode);assert.equal(changed.results[0].status,0);assert.equal(validNativeAssertionHost(changed.assertionHost),false);assert.equal(nativeAssertionData(changed).outcome,'harness-error');
  const poisoned=execute(probe,makeGeneratedProbe([harness(),"Function.prototype.apply=()=>undefined;test(()=>assert_true(0),'must fail or reject');"]),mode);assert.equal(validNativeAssertionHost(poisoned.assertionHost),false);assert.equal(nativeAssertionData(poisoned).outcome,'harness-error');
 });
}

for(const mode of ['chrome-158','spec'])test('real native '+mode+' rejects changed registration helpers after original rows',{skip:!root||!probe},()=>{
 for(const name of ['test','async_test','promise_test']){
  const data=execute(probe,makeGeneratedProbe([harness(),"test(()=>assert_true(true),'original fixture');"+name+"=()=>{};"]),mode);
  assert.equal(data.results.length,1);assert.equal(data.results[0].status,0);assert.equal(data.assertionHost.registrationRoot,false);assert.equal(validNativeAssertionHost(data.assertionHost),false);assert.equal(nativeAssertionData(data).outcome,'harness-error');
 }
});
