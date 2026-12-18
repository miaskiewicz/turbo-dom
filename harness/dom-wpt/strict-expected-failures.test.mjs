import {test}from'node:test';
import assert from'node:assert/strict';
import {readFileSync,mkdtempSync,mkdirSync,cpSync,writeFileSync,rmSync}from'node:fs';
import {tmpdir}from'node:os';
import {resolve,dirname,join}from'node:path';
import {gunzipSync}from'node:zlib';
import {spawnSync}from'node:child_process';
import {fileURLToPath}from'node:url';
import {loadStrictExpectedFailures,classifyStrictExpectedFailures}from'./strict-expected-failures.mjs';
import {AUTHORED_VM_MODEL} from './npm-authored-host.mjs';
import {ASSERTION_DELIVERY_MODEL,ASSERTION_CAPTURE_SHA256,ASSERTION_FAILURES} from './assertion-delivery-proof.mjs';
import {specBatteryReport as actualSpecBatteryReport} from './battery-spec-report.mjs';
// Add unit-only adapter metadata on a clone; frozen reports stay unchanged.
import {specNativeAssertionFixture as specBatteryReport}from'./test-support/native-assertion-unit-fixture.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'../..');
const frozen=JSON.parse(gunzipSync(readFileSync(new URL('./fixtures/strict-pi-frozen-report-v1.json.gz',import.meta.url))));
const clone=value=>structuredClone(value),manifest=loadStrictExpectedFailures();
// Current consumer mock only. Never upgrade the historical report on disk.
function battery(engine='npm'){
 const data=clone(frozen.reports[engine]);
 if(engine==='npm')for(const row of data.reports){row.authoredHost={...row.authoredHost,model:AUTHORED_VM_MODEL,nodeConstructorBinding:'private-creation-realm-certified-chain',nodeConstructorFamily:'canonical'};row.assertionHost={model:ASSERTION_DELIVERY_MODEL,captureSha256:ASSERTION_CAPTURE_SHA256,engineRoots:true,assertionRoot:true,registrationRoot:true,observations:ASSERTION_FAILURES.map(({name,message})=>({name,message,callable:true,identityMatches:true,threw:true,assertionPrototypeMatches:true}))};}
 return data;
}
for(const engine of ['npm','browserEnv']) {
 test(`exact189 current-standard conflicts stay raw failures in ${engine}`,()=>{
  const data=battery(engine),before=JSON.stringify(data),result=specBatteryReport(data);
  assert.equal(result.counts.fail,189);assert.equal(result.observedCounts.fail,189);
  assert.deepEqual(result.expectations.counts,{rawFail:189,expectedFailures:189,unexpectedFailures:0,unexpectedPasses:0,expectedCases:189,unverifiedCases:0,otherNonPass:0});
  assert.equal(result.expectations.accepted,true);assert.equal(JSON.stringify(data),before);
  assert.equal(result.subtests.filter(row=>row.classification==='EXPECTED FAIL').length,189);
  const counts={};for(const row of result.expectations.cases)counts[row.reason]=(counts[row.reason]??0)+1;
  assert.deepEqual(counts,{'pi-xml-char-proposal':56,'pi-html-quoted-greater-than':1,'pi-xml-name-proposal':132});
 });
 test(`an unexpected pass is XPASS, never an expected failure, in ${engine}`,()=>{
  for(const reason of new Set(manifest.variants[0].entries.map(row=>row.reason))){
   const data=battery(engine),entry=manifest.variants[0].entries.find(row=>row.reason===reason),test=data.reports[0].results.find(row=>row.name===entry.name);test.status=0;test.message=null;
   const result=specBatteryReport(data);assert.equal(result.counts.fail,188);assert.equal(result.expectations.counts.expectedFailures,188);assert.equal(result.expectations.counts.unexpectedPasses,1);assert.equal(result.expectations.counts.unexpectedFailures,0);assert.equal(result.expectations.accepted,false);assert.equal(result.subtests.find(row=>row.name===entry.name).classification,'XPASS');
  }
 });
 test(`other failure messages and nonpass states cannot borrow an expectation in ${engine}`,()=>{
  const data=battery(engine),entry=manifest.variants[0].entries[0],row=data.reports[0].results.find(row=>row.name===entry.name);row.message='unexpected engine error';
  let result=specBatteryReport(data);assert.equal(result.expectations.counts.expectedFailures,188);assert.equal(result.expectations.counts.unexpectedFailures,1);assert.equal(result.subtests.find(row=>row.name===entry.name).classification,'UNEXPECTED FAIL');
  row.status=2;result=specBatteryReport(data);assert.equal(result.expectations.counts.expectedFailures,0);assert.equal(result.expectations.counts.otherNonPass,1);assert.equal(result.expectations.accepted,false);
 });
 test(`Chrome mode is outside the strict allowlist in ${engine}`,()=>{
  const data=battery(engine);data.domConformance='chrome-158';data.reports[0].domConformance='chrome-158';
  const result=classifyStrictExpectedFailures(data,[{variant:data.reports[0].variant,outcome:'complete'}]);assert.equal(result.applicable,false);assert.equal(result.counts.rawFail,189);assert.equal(result.counts.expectedFailures,0);assert.equal(result.counts.unexpectedFailures,189);assert.throws(()=>specBatteryReport(data),/explicit spec/);
 });
}
test('changed revision/resource/name/mode or missing cases fail closed',()=>{
 const mutations=[d=>d.revision='other',d=>d.reports[0].variant+='?other',d=>d.reports[0].file='dom/other.html',d=>d.reports[0].domConformance='chrome-158',d=>d.reports[0].resources['resources/testharness.js']='0'.repeat(64),d=>delete d.reports[0].resources['resources/testharnessreport.js'],d=>d.reports[0].resources.extra='0'.repeat(64),d=>d.reports[0].results.pop(),d=>d.reports[0].results[0].name='new name',d=>d.reports[0].results[0]=clone(d.reports[0].results[1])];
 for(const mutate of mutations){const data=battery();mutate(data);assert.throws(()=>specBatteryReport(data),/stale strict|missing or changed|duplicate spec/);}
});
test('unverified adapters retain every raw failure as unexpected',()=>{
 const data=battery();data.reports[0].execution.trace=[];
 const result=specBatteryReport(data);assert.equal(result.observedCounts.fail,189);assert.equal(result.counts.fail,0);assert.equal(result.expectations.counts.expectedFailures,0);assert.equal(result.expectations.counts.unexpectedFailures,189);assert.equal(result.expectations.counts.unverifiedCases,189);assert.equal(result.expectations.accepted,false);
});
test('missing or stale manifest and standards proof fail closed',()=>{
 const base=mkdtempSync(join(tmpdir(),'strict-wpt-evidence-'));
 try {
  const target=join(base,'harness/dom-wpt/strict-expected-failures.json');mkdirSync(dirname(target),{recursive:true});cpSync(join(root,'harness/dom-wpt/strict-expected-failures.json'),target);
  assert.throws(()=>loadStrictExpectedFailures(base),/ENOENT/);
  for(const path of Object.keys(manifest.evidence)){mkdirSync(dirname(join(base,path)),{recursive:true});cpSync(join(root,path),join(base,path));}
  assert.equal(loadStrictExpectedFailures(base).id,manifest.id);
  const path=Object.keys(manifest.evidence)[0];writeFileSync(join(base,path),'changed');assert.throws(()=>loadStrictExpectedFailures(base),/stale strict/);
  writeFileSync(target,'{}');assert.throws(()=>loadStrictExpectedFailures(base),/manifest hash/);
 } finally {rmSync(base,{recursive:true,force:true});}
});
test('report generation stays readable; --check rejects XPASS and raw unexpected failures',()=>{
 const base=mkdtempSync(join(tmpdir(),'strict-wpt-cli-'));
 try {
  const path=join(base,'report.json'),data=battery();writeFileSync(path,JSON.stringify(data));
  const run=args=>spawnSync(process.execPath,[join(root,'harness/dom-wpt/battery-spec-report.mjs'),path,...args],{encoding:'utf8',maxBuffer:4*1024*1024});
  assert.equal(run(['--check']).status,0);
  writeFileSync(path,JSON.stringify(clone(frozen.reports.npm)));
  const historical=run(['--check']);assert.equal(historical.status,1);
  const unverified=JSON.parse(historical.stdout);assert.equal(unverified.observedCounts.fail,189);assert.equal(unverified.counts.fail,0);assert.equal(unverified.expectations.counts.unverifiedCases,189);
  writeFileSync(path,JSON.stringify(data));
  data.reports[0].results.find(row=>row.status===1).message='unrelated engine failure';writeFileSync(path,JSON.stringify(data));
  assert.equal(run([]).status,0);const checked=run(['--check']);assert.equal(checked.status,1);assert.equal(JSON.parse(checked.stdout).expectations.counts.unexpectedFailures,1);
  data.reports[0].results.find(row=>row.status===1).status=0;writeFileSync(path,JSON.stringify(data));assert.equal(run(['--check']).status,1);
  data.revision='wrong';writeFileSync(path,JSON.stringify(data));assert.notEqual(run([]).status,0);
 } finally {rmSync(base,{recursive:true,force:true});}
});

test('current-type click disputes classify native failures and old npm XPASS honestly',()=>{
 const fixture=JSON.parse(gunzipSync(readFileSync(new URL('./fixtures/strict-click-frozen-report-v1.json.gz',import.meta.url))));
 for(const [engine,rawFail,expected,xpass]of [['npm',0,0,2],['browserEnv',2,2,0]]) {
  const data=clone(fixture.reports[engine]),result=specBatteryReport(data);
  assert.equal(result.counts.fail,rawFail);assert.equal(result.observedCounts.fail,rawFail);
  assert.equal(result.expectations.counts.expectedFailures,expected);assert.equal(result.expectations.counts.unexpectedPasses,xpass);assert.equal(result.expectations.accepted,engine==='browserEnv');
  for(const entry of manifest.variants[1].entries){const row=result.subtests.find(row=>row.name===entry.name);assert.equal(row.classification,engine==='npm'?'XPASS':'EXPECTED FAIL');}
 }
});


test('one exact MathML relList IDL dispute keeps all original rows and fails closed',()=>{
 const fixture=JSON.parse(gunzipSync(readFileSync(new URL('./fixtures/strict-mathml-rel-frozen-report-v1.json.gz',import.meta.url))));
 for(const engine of ['npm','browserEnv']) {
  const data=clone(fixture.reports[engine]),before=JSON.stringify(data),result=specBatteryReport(data);
  assert.equal(result.subtests.length,175);assert.equal(result.observedCounts.fail,1);
  assert.equal(result.expectations.counts.expectedFailures,1);assert.equal(JSON.stringify(data),before);
  const row=data.reports[0].results.find(row=>row.status===1);
  row.message='unrelated engine failure';assert.equal(specBatteryReport(data).expectations.counts.unexpectedFailures,1);
  row.status=0;row.message=null;assert.equal(specBatteryReport(data).expectations.counts.unexpectedPasses,1);
  for(const mutate of [d=>d.reports[0].results.pop(),d=>d.reports[0].resources['resources/testharness.js']='0'.repeat(64),d=>d.reports[0].domConformance='chrome-158']) {
   const stale=clone(fixture.reports[engine]);mutate(stale);assert.throws(()=>specBatteryReport(stale),/stale strict|missing or changed/);
  }
  const unverified=clone(fixture.reports[engine]);unverified.reports[0].execution.trace=[];
  const rejected=specBatteryReport(unverified);assert.equal(rejected.expectations.counts.expectedFailures,0);assert.equal(rejected.expectations.counts.unverifiedCases,1);
 }
});


test('historical npm proof and incomplete current mocks remain unverified',()=>{
 const old=clone(frozen.reports.npm),before=JSON.stringify(old);
 for(const data of [old,...[
  proof=>{proof.model='npm-authored-split-vm-topology-v3';},
  proof=>{delete proof.nodeConstructorBinding;},
  proof=>{proof.nodeConstructorBinding='public-prototype-only';},
  proof=>{delete proof.nodeConstructorFamily;},
  proof=>{proof.nodeConstructorFamily='forged';},
 ].map(mutate=>{const data=battery();mutate(data.reports[0].authoredHost);return data;})]){
  const result=actualSpecBatteryReport(data);
  assert.equal(result.observedCounts.fail,189);assert.equal(result.counts.fail,0);
  assert.equal(result.expectations.counts.expectedFailures,0);assert.equal(result.expectations.counts.unverifiedCases,189);
  assert.equal(result.expectations.counts.unexpectedFailures,189);assert.equal(result.expectations.accepted,false);
 }
 assert.equal(JSON.stringify(old),before);
});

// The current mock needs the new canonical receipt; old reports are never upgraded.
test('missing or forged PI canonical proof keeps189 raw failures unscored',()=>{
 for(const mutate of [r=>delete r.assertionHost,r=>r.assertionHost.captureSha256='stale',r=>r.assertionHost.engineRoots=false,r=>r.assertionHost.registrationRoot=false,r=>r.assertionHost.observations[0].identityMatches=false]){const data=battery();mutate(data.reports[0]);const before=JSON.stringify(data),result=actualSpecBatteryReport(data);assert.equal(result.observedCounts.fail,189);assert.equal(result.counts.fail,0);assert.equal(result.expectations.counts.expectedFailures,0);assert.equal(result.expectations.counts.unverifiedCases,189);assert.equal(result.expectations.accepted,false);assert.equal(JSON.stringify(data),before);}
});
