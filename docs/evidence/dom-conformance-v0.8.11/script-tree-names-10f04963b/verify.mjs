import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {execFileSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
const read=name=>readFileSync(new URL(name,import.meta.url));
const json=name=>JSON.parse(read(name));
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const manifest=json('manifest.json'),capture=json('raw/manifest.json');
for(const [path,hash] of Object.entries({...manifest.rawFiles,...manifest.supportFiles}))assert.equal(sha(read(path)),hash,path);
assert.equal(manifest.testedCommit,capture.commit);
assert.equal(manifest.wptRevision,capture.wptRevision);
assert.equal(capture.failed,false);
assert.equal(manifest.nativeRuntimeBuildCommit,'02b4cee6be72733ee91cfaa4b91f42475ae43fba');
const root=fileURLToPath(new URL('../../../../',import.meta.url));
for(const [path,hash] of Object.entries(manifest.sourceFiles)){
 const source=execFileSync('git',['show',manifest.testedCommit+':'+path],{cwd:root});
 assert.equal(sha(source),hash,path);
 if(path in capture.sourceFiles)assert.equal(hash,capture.sourceFiles[path],path);
}
assert.equal(manifest.artifacts.nativeProbe.sha256,capture.nativeProbe.sha256);
assert.equal(manifest.artifacts.parser.sha256,capture.parserSha256);
const files=['dom/nodes/remove-next-sibling-during-replace-with.html','dom/nodes/remove-unscopable.html'];
const cases=[];
for(const file of files){
 const stem=file.split('/').at(-1);
 const chrome=json(`raw/${stem}.chrome.chrome-158.json`);
 assert.equal(chrome.browserVersion,manifest.chromeVersion);
 assert.equal(chrome.chromeDelivery.transport.rewrites,false);
 const inventory=chrome.results.map(({name,status})=>({name,status}));
 assert.equal(inventory.length,file===files[0]?1:6);
 for(const lane of manifest.hostProfileLanes){
  const [engine,mode]=lane.split('/');
  const report=json(`raw/${stem}.${engine}.${mode}.json`);
  assert.equal(report.file,file);
  assert.equal(report.complete.status,0);
  assert.deepEqual(report.resources,chrome.resources);
  assert.deepEqual(report.results.map(({name,status})=>({name,status})),inventory);
  assert.ok(report.results.every(row=>row.status===0));
  if(engine!=='chrome'){
   const receipt=report.assertionHost;
   assert.equal(receipt.model,'measured-canonical-assertion-throws-v3');
   for(const key of ['engineRoots','assertionRoot','registrationRoot'])assert.equal(receipt[key],true);
   assert.deepEqual(receipt.observations.map(row=>row.name),['assert_equals','assert_false','assert_in_array','assert_not_equals','assert_readonly','assert_throws_dom','assert_throws_exactly','assert_true','assert_unreached','assert_array_equals','assert_throws_js','assert_implements','assert_class_string']);
   for(const row of receipt.observations)for(const key of ['callable','identityMatches','threw','assertionPrototypeMatches'])assert.equal(row[key],true);
   assert.equal(report.scriptHost.namedProvider,file!==files[0]?null:engine==='npm'?'runtime-window-live-delegates-v1':'native-window-named-access-v1');
   for(const key of ['once','parserFragmentInert'])assert.equal(report.scriptHost[key],true);
   assert.equal(report.scriptHost.templateScriptInitiallyInert,file===files[0]?true:null);
  }
  cases.push(report);
 }
}
assert.equal(cases.length,10);
assert.equal(cases.length,manifest.caseReports);
assert.equal(cases.length,capture.cells);
assert.equal(cases.reduce((count,row)=>count+row.results.length,0),35);
assert.equal(manifest.originalAssertions,35);
assert.equal(capture.assertions,35);
const command=json('negative-controls-command.json');
assert.equal(command.exitCode,0);
assert.equal(command.pass,10);
assert.equal(command.fail,0);
assert.equal(command.skip,0);
const log=read('raw/negative-controls.log').toString();
for(const line of ['ℹ tests 10','ℹ pass 10','ℹ fail 0','ℹ skipped 0'])assert.ok(log.includes(line),line);
console.log('Verified 10 raw cases, 35 original passes, 10 focused tests, source and file hashes.');
