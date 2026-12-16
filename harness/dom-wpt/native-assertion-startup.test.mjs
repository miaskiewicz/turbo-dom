import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdtempSync,rmSync,chmodSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {tmpdir} from 'node:os';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {createHash} from 'node:crypto';
import {makeDocumentProbe} from './nodes-document-worker.mjs';
import {makeVerifiedRangeProbe} from './ranges-load-worker.mjs';
import {documentScripts} from './browser-env-document.mjs';
import {nativeAssertionData,validNativeAssertionHost,NATIVE_SETUP_SOURCE,NATIVE_SETUP_RESOURCE_SHA256} from './native-assertion-delivery.mjs';
import {validNativeAssertionEvidence} from './native-assertion-scope.mjs';
import {nativeLoadData} from './native-load-proof.mjs';
import {prepareBatteryReport} from './battery-run.mjs';
const root=process.env.WPT_TEST_ROOT??process.env.WPT_ROOT,probe=process.env.WPT_DOCUMENT_PROBE;
const cases=[
  {
    "file": "dom/collections/HTMLCollection-empty-name.html",
    "variant": "/dom/collections/HTMLCollection-empty-name.html",
    "worker": "browser-env-document.mjs",
    "resources": {
      "dom/collections/HTMLCollection-empty-name.html": "9837e0235b129c58fb0bb0332245d5f881fafa771c7052a564c5d9870e967ecc",
      "resources/testharness.js": "7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
      "resources/testharnessreport.js": "3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae"
    },
    "count": 7
  },
  {
    "file": "dom/nodes/Attr-prefix-xhtml.xhtml",
    "variant": "/dom/nodes/Attr-prefix-xhtml.xhtml",
    "worker": "xml-browser-env-worker.mjs",
    "resources": {
      "dom/nodes/Attr-prefix-xhtml.xhtml": "de1fc398908403fee26343b30577a7d5ae996f982a0f469860ba505aa9ca17f0",
      "resources/testharness.js": "7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
      "resources/testharnessreport.js": "3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae",
      "dom/nodes/attributes.js": "9a84bd003ff5e9ef28fc8df7183a4e59cc4227ff1281f90f3d8b7222e314bfdf"
    },
    "count": 2
  },
  {
    "file": "dom/nodes/Attr-prefix.html",
    "variant": "/dom/nodes/Attr-prefix.html",
    "worker": "nodes-document-worker.mjs",
    "resources": {
      "dom/nodes/Attr-prefix.html": "57e69d9b5bf883beadaac2d8d98e655af86ec505f288b7a18fe65203c1c5be9c",
      "resources/testharness.js": "7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
      "resources/testharnessreport.js": "3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae",
      "dom/nodes/attributes.js": "9a84bd003ff5e9ef28fc8df7183a4e59cc4227ff1281f90f3d8b7222e314bfdf"
    },
    "count": 6
  },
  {
    "file": "dom/nodes/Element-children.html",
    "variant": "/dom/nodes/Element-children.html",
    "worker": "nodes-document-worker.mjs",
    "resources": {
      "dom/nodes/Element-children.html": "8befc891e2a7bae11865d5c44535f11c0fcd29e692d362db11c3d926062caa34",
      "resources/testharness.js": "7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
      "resources/testharnessreport.js": "3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae"
    },
    "count": 2
  },
  {
    "file": "dom/nodes/Element-matches-active-pseudo-class.html",
    "variant": "/dom/nodes/Element-matches-active-pseudo-class.html",
    "worker": "nodes-document-worker.mjs",
    "resources": {
      "dom/nodes/Element-matches-active-pseudo-class.html": "918358303ef470a934793a3275771900d6884cc8ca88bd5cf8a946fa98e16bd9",
      "resources/testharness.js": "7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
      "resources/testharnessreport.js": "3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae"
    },
    "count": 4
  },
  {
    "file": "dom/nodes/moveBefore/moveBefore-radio-groups.html",
    "variant": "/dom/nodes/moveBefore/moveBefore-radio-groups.html",
    "worker": "nodes-document-worker.mjs",
    "resources": {
      "dom/nodes/moveBefore/moveBefore-radio-groups.html": "07c753a317b672ca572042599d2278f66235b64480ac0f3e7ec2f6728f7db15f",
      "resources/testharness.js": "7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
      "resources/testharnessreport.js": "3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae"
    },
    "count": 8
  },
  {
    "file": "dom/nodes/Node-childNodes.html",
    "variant": "/dom/nodes/Node-childNodes.html",
    "worker": "nodes-document-worker.mjs",
    "resources": {
      "dom/nodes/Node-childNodes.html": "fc7abdb60f2ac3abaa8e370e797893d4b0e03e9310a4eddb64587938f14f5666",
      "resources/testharness.js": "7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
      "resources/testharnessreport.js": "3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae"
    },
    "count": 6
  },
  {
    "file": "dom/nodes/Node-contains-xml.xml",
    "variant": "/dom/nodes/Node-contains-xml.xml",
    "worker": "xml-browser-env-worker.mjs",
    "resources": {
      "dom/nodes/Node-contains-xml.xml": "1be8b5ef677e2c4cc86dec63faaca7796e9da7ebf477144db635673406577b71",
      "resources/testharness.js": "7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
      "resources/testharnessreport.js": "3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae"
    },
    "count": 8
  },
  {
    "file": "dom/nodes/ParentNode-children.html",
    "variant": "/dom/nodes/ParentNode-children.html",
    "worker": "nodes-document-worker.mjs",
    "resources": {
      "dom/nodes/ParentNode-children.html": "c93adbd19495e6d75ae68afa9663cd8ca06584c8e6bf26d3c828ca1deda73e7d",
      "resources/testharness.js": "7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
      "resources/testharnessreport.js": "3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae"
    },
    "count": 1
  },
  {
    "file": "dom/nodes/ParentNode-querySelector-scope.html",
    "variant": "/dom/nodes/ParentNode-querySelector-scope.html",
    "worker": "nodes-document-worker.mjs",
    "resources": {
      "dom/nodes/ParentNode-querySelector-scope.html": "c4e9845879103662af728a7165ee303c1cb53ffbef9ec32d04a28084ce7773bc",
      "resources/testharness.js": "7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
      "resources/testharnessreport.js": "3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae"
    },
    "count": 4
  },
  {
    "file": "dom/ranges/Range-in-shadow-after-the-shadow-removed.html",
    "variant": "/dom/ranges/Range-in-shadow-after-the-shadow-removed.html?mode=closed",
    "worker": "range-shadow-native-worker.mjs",
    "resources": {
      "dom/ranges/Range-in-shadow-after-the-shadow-removed.html": "634a4713e1ade0ba3d8cd39ed2fd6ff1bbc25387e6184c2c303ecec3f7822b15",
      "resources/testharness.js": "7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
      "resources/testharnessreport.js": "3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae"
    },
    "count": 2
  },
  {
    "file": "dom/ranges/Range-in-shadow-after-the-shadow-removed.html",
    "variant": "/dom/ranges/Range-in-shadow-after-the-shadow-removed.html?mode=open",
    "worker": "range-shadow-native-worker.mjs",
    "resources": {
      "dom/ranges/Range-in-shadow-after-the-shadow-removed.html": "634a4713e1ade0ba3d8cd39ed2fd6ff1bbc25387e6184c2c303ecec3f7822b15",
      "resources/testharness.js": "7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
      "resources/testharnessreport.js": "3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae"
    },
    "count": 2
  },
  {
    "file": "dom/ranges/Range-stringifier.html",
    "variant": "/dom/ranges/Range-stringifier.html",
    "worker": "browser-env-document.mjs",
    "resources": {
      "dom/ranges/Range-stringifier.html": "a951fdf9827b6e12fc4f241fd56454f572ca6ea3c95fb359eb5b8c8a3889464e",
      "resources/testharness.js": "7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
      "resources/testharnessreport.js": "3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae"
    },
    "count": 5
  }
];
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
function execute(source,html,mode){const dir=mkdtempSync(join(tmpdir(),'native-startup-proof-'));try{const script=join(dir,'probe.js'),fixture=join(dir,'fixture.html');writeFileSync(script,source);writeFileSync(fixture,html);const run=spawnSync(probe,[script,fixture],{encoding:'utf8',timeout:12000,env:{...process.env,TURBO_DOM_WPT_CONFORMANCE:mode}});assert.equal(run.status,0,run.stderr);return JSON.parse(run.stdout);}finally{rmSync(dir,{recursive:true,force:true});}}
function harness(){const text=readFileSync(join(root,'resources/testharness.js'),'utf8');assert.equal(sha(text),'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa');return text;}
for(const mode of ['chrome-158','spec']){
 test('native '+mode+' replays all thirteen former guard errors with exact pinned resources',{skip:!root||!probe},()=>{
  for(const row of cases){for(const [file,hash]of Object.entries(row.resources))assert.equal(sha(readFileSync(join(root,file))),hash,file);
   const args=[join(dirname(fileURLToPath(import.meta.url)),row.worker),root,row.file,...(row.worker==='range-shadow-native-worker.mjs'?[row.variant]:[]),probe,JSON.stringify(row.resources)];
   const run=spawnSync(process.execPath,args,{encoding:'utf8',timeout:15000,env:{...process.env,TURBO_DOM_WPT_CONFORMANCE:mode}});assert.equal(run.status,0,run.stderr);const data=JSON.parse(run.stdout);assert.equal(data.outcome,undefined,row.variant+': '+data.reason);assert.equal(data.complete.status,0);assert.equal(data.results.length,row.count);assert.equal(validNativeAssertionEvidence('browserEnv',{...data,variant:row.variant}),true);assert.deepEqual(data.resources,row.resources);const prepared=prepareBatteryReport(data,'browserEnv',{source:row.file,url:row.variant,type:'testharness'},row.resources,true);assert.equal(prepared.outcome,'complete',row.variant+': '+prepared.reason);assert.deepEqual(prepared.results,data.results);
  }
 });
 test('native '+mode+' accepts real named nodes and rejects pre-harness replacements',{skip:!root||!probe},()=>{
  const html='<div id="test"></div>',h=harness(),healthy=makeDocumentProbe([h,"test(()=>assert_true(true),'original');"],false);const data=execute(healthy,html,mode);assert.equal(data.results.length,1);assert.equal(validNativeAssertionHost(data.assertionHost),true);
  for(const fault of ["globalThis.test={};","globalThis.test=()=>{};","Object.defineProperty(globalThis,'test',{get(){return document.getElementById('test')},configurable:true});","document.getElementById('test').remove();","document.getElementById('test').id='changed';","Object.defineProperty(Object.getPrototypeOf(Object.getPrototypeOf(globalThis)),'test',{value:{},configurable:true});"]){const source=healthy.replace('__domWptAssertionFactory.beforeHarness();',fault+'__domWptAssertionFactory.beforeHarness();');const rejected=nativeAssertionData(execute(source,html,mode));assert.equal(rejected.outcome,'harness-error',fault);assert.equal(rejected.complete,null);assert.equal(validNativeAssertionHost(rejected.assertionHost),false);}
 });
 test('native '+mode+' binds only the exact authored setup helper and rejects registration sabotage',{skip:!root||!probe},()=>{
  const html=readFileSync(join(root,NATIVE_SETUP_SOURCE),'utf8');assert.equal(sha(html),NATIVE_SETUP_RESOURCE_SHA256);const scripts=documentScripts(html).filter(b=>b.source!=='/resources/testharnessreport.js').map(b=>b.source?harness():b.inline);const healthy=execute(makeDocumentProbe(scripts,false),html,mode);assert.equal(healthy.results.length,8);assert.equal(validNativeAssertionHost(healthy.assertionHost),true);assert.equal(validNativeAssertionEvidence('browserEnv',{file:NATIVE_SETUP_SOURCE,resources:{[NATIVE_SETUP_SOURCE]:NATIVE_SETUP_RESOURCE_SHA256},assertionHost:healthy.assertionHost}),true);
  const skippedSource=makeDocumentProbe(scripts,false).replace('for(let i=0;i<scripts.length;i++){',"scripts[scripts.length-1]='';for(let i=0;i<scripts.length;i++){");const skipped=execute(skippedSource,html,mode);assert.equal(skipped.results.length,0);assert.equal(validNativeAssertionHost(skipped.assertionHost),false);
  assert.equal(validNativeAssertionEvidence('browserEnv',{file:'dom/nodes/Node-childNodes.html',assertionHost:healthy.assertionHost}),false);assert.equal(validNativeAssertionEvidence('browserEnv',{file:NATIVE_SETUP_SOURCE,resources:{[NATIVE_SETUP_SOURCE]:'changed'},assertionHost:healthy.assertionHost}),false);
  for(const fault of ["setup=()=>{};","test=()=>{};","async_test=()=>{};","promise_test=()=>{};","Object.defineProperty(globalThis,'setup',{enumerable:false});"]){const data=execute(makeDocumentProbe([...scripts,fault],false),html,mode);assert.equal(data.results.length,8);assert.equal(validNativeAssertionHost(data.assertionHost),false,fault);assert.equal(nativeAssertionData(data).outcome,'harness-error');}
 });
 test('native '+mode+' Range worker itself rejects a non-classic assertion fault',{skip:!root||!probe},()=>{
  const file='dom/ranges/Range-cloneContents-around-shadow.html',files=[file,'resources/testharness.js','resources/testharnessreport.js'],resources=Object.fromEntries(files.map(name=>[name,sha(readFileSync(join(root,name)))]));
  const dir=mkdtempSync(join(tmpdir(),'native-range-worker-fault-'));
  try{const executable=join(dir,'probe.cjs'),worker=join(dirname(fileURLToPath(import.meta.url)),'ranges-load-worker.mjs');
   writeFileSync(executable,'#!'+process.execPath+'\n'+"const fs=require('node:fs'),cp=require('node:child_process'),path=process.argv[2];let source=fs.readFileSync(path,'utf8');const needle=\"__loadEvent=new __loadEventConstructor('load');\";if(source.split(needle).length!==2)process.exit(91);fs.writeFileSync(path,source.replace(needle,'assert_array_equals=()=>{};'+needle));const run=cp.spawnSync("+JSON.stringify(probe)+",process.argv.slice(2),{encoding:'utf8'});process.stdout.write(run.stdout??'');process.stderr.write(run.stderr??'');process.exit(run.status??92);");chmodSync(executable,0o755);
   const run=spawnSync(process.execPath,[worker,root,file,executable,JSON.stringify(resources)],{encoding:'utf8',timeout:15000,env:{...process.env,TURBO_DOM_WPT_CONFORMANCE:mode}});assert.equal(run.status,0,run.stderr);const data=JSON.parse(run.stdout);assert.ok(data.results.length>0);assert.equal(data.outcome,'harness-error');assert.equal(data.reason,'native assertion failure delivery unverified');assert.equal(data.complete,null);assert.equal(validNativeAssertionHost(data.assertionHost),false);assert.equal(data.nativeLoadAssertions.assertionResults.length,9);
  }finally{rmSync(dir,{recursive:true,force:true});}
 });
 test('native '+mode+' load and canonical assertion proofs each fail closed',{skip:!root||!probe},()=>{
  const scripts=[harness(),"addEventListener('load',()=>test(()=>assert_true(true),'original load'));"],html='<body></body>';const healthy=execute(makeVerifiedRangeProbe(scripts,{suppressOutput:true}),html,mode);assert.equal(nativeLoadData(nativeAssertionData(healthy)).results.length,1);assert.equal(validNativeAssertionHost(healthy.assertionHost),true);
  const fault=execute(makeVerifiedRangeProbe([...scripts,'assert_true=()=>{};'],{suppressOutput:true}),html,mode);assert.equal(nativeLoadData(fault).results.length,1);assert.equal(nativeAssertionData(fault).outcome,'harness-error');assert.equal(nativeLoadData(nativeAssertionData(fault)).originalComplete.status,0);assert.equal(validNativeAssertionHost(fault.assertionHost),false);
  const fake=JSON.stringify(healthy.assertionHost),poison="globalThis.__jsonSeen=0;globalThis.__proofSeen=0;assert_true=()=>{};Object.prototype.toJSON=function(){__jsonSeen++;if(this.assertionHost){__proofSeen++;return {...this,assertionHost:"+fake+"}}if(this.model==='captured-native-load-event-v1'){__proofSeen++;return this}return this};JSON.stringify({witness:true});";
  const poisonedSource=makeVerifiedRangeProbe([...scripts,poison],{suppressOutput:true}).replace('results:__wptResults,complete:__wptComplete','jsonSeen:__jsonSeen,proofSeen:__proofSeen,results:__wptResults,complete:__wptComplete');
  const poisoned=execute(poisonedSource,html,mode);assert.ok(poisoned.jsonSeen>0);assert.equal(poisoned.proofSeen,0);assert.equal(validNativeAssertionHost(poisoned.assertionHost),false);assert.equal(nativeAssertionData(poisoned).outcome,'harness-error');
  const missing={...nativeLoadData(healthy)};delete missing.assertionHost;const rejected=nativeAssertionData(missing);assert.equal(rejected.outcome,'harness-error');assert.equal(rejected.results.length,1);
 });
}
