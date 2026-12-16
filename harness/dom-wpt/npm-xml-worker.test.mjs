// This captured receipt supplies consumer mocks only, never live proof.
import captured from './fixtures/native-assertion-delivery-canonical.json' with {type:'json'};
import {XML_ASSERTION_SOURCE,XML_ASSERTION_SOURCE_SHA256} from './npm-xml-assertion-guard.mjs';
import { chromeDeliveryFixture } from './test-support/chrome-delivery-fixture.mjs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync,mkdirSync,readFileSync,writeFileSync,rmSync } from 'node:fs';
import { dirname,join } from 'node:path';
import { tmpdir } from 'node:os';
import { parserFiles,parserHashes,validParserHashes,waitCompletion,completionResult,executeXml } from './npm-xml-worker.mjs';
import { NPM_XML_CASES,XML_CONTAINS_SOURCE,XML_PARSER_SHA256,XML_DEPENDENCY_SHA256 } from './cohorts/npm-xml.mjs';
import { expectsWindowHost,validWindowHost } from './cohorts/npm-window-events.mjs';
import { prepareBatteryReport,summarizeBatteryReports } from './battery-run.mjs';
import { plan,provisionalHost } from './battery-plan.mjs';
import { dispatch } from './dispatch.mjs';
import { CASES } from './cohorts/npm-xml.mjs';

test('all XML parser dependency bytes are pinned',()=>{
 const hashes=parserHashes(parserFiles());assert.equal(validParserHashes(hashes),true);
 for(const name of Object.keys(hashes)) assert.equal(validParserHashes({...hashes,[name]:'0'.repeat(64)}),false,name);
});
test('XML host evidence gates and quarantines passes and failures',()=>{
 for(const file of NPM_XML_CASES.filter(file=>file!==XML_CONTAINS_SOURCE)){
  const row={source:file,url:'/'+file,type:'testharness'},results=[{name:'pass',status:0},{name:'fail',status:1}];
  const resources=file===XML_ASSERTION_SOURCE?{[file]:XML_ASSERTION_SOURCE_SHA256,'resources/testharness.js':captured.harnessSha256,'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'}:{};
  const guard=file===XML_ASSERTION_SOURCE?{variant:'/'+file,resources,assertionHost:structuredClone(captured.receipt)}:{};
  const host={model:'split-vm-global-real-window',xmlParser:'saxes-6.0.0-preparsed',namespaceAttributes:'namespace-aware',inputEncoding:'not-modeled',parserSha256:XML_PARSER_SHA256,parserDependencies:{...XML_DEPENDENCY_SHA256},mime:file.endsWith('.xml')?'application/xml':'application/xhtml+xml',...(file===XML_CONTAINS_SOURCE?{contextualFragment:'present'}:{})};
  assert.equal(expectsWindowHost('npm',file),true);assert.equal(validWindowHost('npm',{...guard,file,windowHost:host}),true);
  for(const name of Object.keys(XML_DEPENDENCY_SHA256)) assert.equal(validWindowHost('npm',{...guard,file,windowHost:{...host,parserDependencies:{...host.parserDependencies,[name]:'0'.repeat(64)}}}),false);
  for(const field of ['inputEncoding','mime','namespaceAttributes']) { const missing={...host};delete missing[field];assert.equal(validWindowHost('npm',{...guard,file,windowHost:missing}),false);assert.equal(validWindowHost('npm',{...guard,file,windowHost:{...host,[field]:'wrong'}}),false); }
  const report=prepareBatteryReport({...guard,file,results,complete:{status:0},windowHost:host},'npm',row,resources);
  const totals=summarizeBatteryReports([row],[report],'npm');assert.equal(totals.pass,0);assert.equal(totals.fail,0);assert.equal(totals.windowHostPass,1);assert.equal(totals.windowHostFail,1);
  const missing=prepareBatteryReport({file,results,complete:{status:0},windowHost:{model:host.model}},'npm',row,{});assert.equal(missing.outcome,'harness-error');assert.deepEqual(missing.results,results);
  const prior=prepareBatteryReport({file,results,complete:null,outcome:'harness-error',reason:'original failure'},'npm',row,{});assert.equal(prior.reason,'original failure');assert.deepEqual(prior.results,results);
 }
});
test('XML route is exact and provisional',()=>{
 for(const entry of CASES){const url='/'+entry.path,[row,query]=plan([{path:entry.path,type:'testharness',variants:[{url},{url:url+'?x=1'}]}],[entry]);const route=dispatch(row,'npm',{});assert.equal(route.script,'npm-xml-worker.mjs');assert.equal(provisionalHost('npm',route),'split-window');assert.equal(dispatch(query,'npm',{}),null)}
});
test('pending completion is bounded',async()=>{
 assert.equal(await waitCompletion(Promise.resolve(),50),true);
 assert.equal(await waitCompletion(new Promise(()=>{}),10),false);
 const result=completionResult({file:'x',variant:'/x',resources:{},results:[{name:'observed',status:1}],complete:null,windowHost:{model:'test'}},false);
 assert.equal(result.outcome,'timeout');assert.deepEqual(result.results,[{name:'observed',status:1}]);assert.equal(result.windowHost.model,'test');
});
test('XML worker rejects modified resources even with changed expected hashes', {skip:!process.env.WPT_ROOT},async()=>{
 const file=NPM_XML_CASES[0],root=mkdtempSync(join(tmpdir(),'npm-xml-pin-')),names=[file,'resources/testharness.js','resources/testharnessreport.js'],expected={};
 try{
  for(const name of names){const bytes=readFileSync(join(process.env.WPT_ROOT,name));mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),bytes);expected[name]=createHash('sha256').update(bytes).digest('hex')}
  for(const name of names){const path=join(root,name),original=readFileSync(path),changed=Buffer.concat([original,Buffer.from(' ')]);writeFileSync(path,changed);
   const mismatch=await executeXml({root,file,variant:'/'+file,expected});assert.equal(mismatch.outcome,'harness-error');assert.equal(mismatch.resourceMismatch,true);
   const hashes={...expected,[name]:createHash('sha256').update(changed).digest('hex')};const changedResult=await executeXml({root,file,variant:'/'+file,expected:hashes});assert.equal(changedResult.outcome,'unsupported');assert.deepEqual(changedResult.results,[]);writeFileSync(path,original);
  }
 }finally{rmSync(root,{recursive:true,force:true})}
});

test('XML passes and failures stay provisional in comparisons and uncovered reports',async()=>{
 const {compareBattery}=await import('./battery-compare.mjs');
 const {applyRuntimeReports}=await import('./uncovered-report.mjs');
 const {WPT_REVISION}=await import('./official-manifest.mjs');
 const file=NPM_XML_CASES[0],url='/'+file,resources={[file]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)},host={model:'split-vm-global-real-window',xmlParser:'saxes-6.0.0-preparsed',namespaceAttributes:'namespace-aware',inputEncoding:'not-modeled',parserSha256:XML_PARSER_SHA256,parserDependencies:{...XML_DEPENDENCY_SHA256},mime:file.endsWith('.xml')?'application/xml':'application/xhtml+xml'};
 const base={file,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'case',status:0}]};
 const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
 const chrome=make('chrome',[{...base,browserVersion:'158.0.8127.88'}]), expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${file}\0${url}`,resources]));
 for(const status of [0,1]){
  const item={...base,windowHost:host,results:[{name:'case',status}]},npm=make('npm',[item]);
  assert.equal(compareBattery(npm,chrome).subtests[0].outcome,'window-host-needs-confirmation');
  const report=applyRuntimeReports({records:[]},[{source:file,url,type:'testharness'}],{browserEnv:make('browserEnv',[base]),npm,chrome},expected);
  assert.equal(report.records.find(row=>row.engine==='npm').category,'runtime-window-host-needs-confirmation');
 }
});

test('XML failure oracle requires parser evidence',async()=>{
 const {failureOracle}=await import('./failure-oracle.mjs');const file=NPM_XML_CASES[0],variant='/'+file,resources={[file]:'a'.repeat(64)};
 const host={model:'split-vm-global-real-window',xmlParser:'saxes-6.0.0-preparsed',namespaceAttributes:'namespace-aware',inputEncoding:'not-modeled',parserSha256:XML_PARSER_SHA256,parserDependencies:{...XML_DEPENDENCY_SHA256},mime:file.endsWith('.xml')?'application/xml':'application/xhtml+xml'};
 const item={file,variant,outcome:'complete',complete:{status:0},resources,results:[{name:'case',status:1,message:'failure'}]},control={...item,browserVersion:'158.0.8127.88',results:[{name:'case',status:0}]};
 const npm={engine:'npm',revision:'r',scope:'dom',totals:{fail:0,windowHostFail:1},reports:[item]},chrome={engine:'chrome',revision:'r',scope:'dom',binaryHashes:{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'},reports:[chromeDeliveryFixture(control)]};
 assert.equal(failureOracle(npm,chrome).failures[0].attribution,'window-host-evidence-missing');
 item.windowHost=host;assert.equal(failureOracle(npm,chrome).failures[0].attribution,'window-host-needs-confirmation');
});

test('all XML candidates share reviewed routes and tracked resources', {skip:!process.env.WPT_ROOT},async()=>{
 const {readCohorts}=await import('./battery-plan.mjs');const {loadOfficialManifest}=await import('./official-manifest.mjs');const {preflightResource}=await import('./battery-run.mjs');
 const root=process.env.WPT_ROOT,files=loadOfficialManifest(new URL('./official-dom-manifest.json',import.meta.url).pathname,root),tracked=new Set(files.map(item=>item.path));
 const rows=plan(files,await readCohorts(new URL('./cohorts',import.meta.url).pathname));
 for(const file of NPM_XML_CASES){const row=rows.find(item=>item.source===file&&item.url==='/'+file);assert.ok(row,file);
  for(const engine of ['npm','browserEnv','chrome']){assert.equal(row.support[engine],'reviewed',`${file} ${engine}`);assert.ok(dispatch(row,engine,{chrome:'c',playwright:'p',documentProbe:'d'}),`${file} ${engine} route`);assert.equal(preflightResource(root,row,engine,tracked).status,'ready',`${file} ${engine} preflight`)}
 }
});

test('XML helper bytes remain pinned after snapshot', {skip:!process.env.WPT_ROOT},async()=>{
 const {NPM_XML_HELPERS}=await import('./cohorts/npm-xml.mjs');
 for(const [file,{path:helper}] of Object.entries(NPM_XML_HELPERS)){
  const root=mkdtempSync(join(tmpdir(),'npm-xml-helper-')),names=[file,helper,'resources/testharness.js','resources/testharnessreport.js'],expected={};
  try{
   for(const name of names){const bytes=readFileSync(join(process.env.WPT_ROOT,name));mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),bytes);expected[name]=createHash('sha256').update(bytes).digest('hex')}
   const path=join(root,helper),changed=Buffer.concat([readFileSync(path),Buffer.from(' ')]);writeFileSync(path,changed);
   const result=await executeXml({root,file,variant:'/'+file,expected:{...expected,[helper]:createHash('sha256').update(changed).digest('hex')}});
   assert.equal(result.outcome,'unsupported');assert.deepEqual(result.results,[]);
  }finally{rmSync(root,{recursive:true,force:true})}
 }
});
