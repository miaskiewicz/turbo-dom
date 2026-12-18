// Opt-in local control: the temporary hooks change delivered code, not WPT files.
// This proves only delivery of one sentinel for these authored worker routes.
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {mkdtempSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {validateRouteControl} from './host-route-control.mjs';
import {validNativeAssertionHost} from './native-assertion-delivery.mjs';

const root=process.env.WPT_ROOT, probe=process.env.WPT_NATIVE_DOCUMENT_PROBE;
const chrome=process.env.WPT_CHROME, playwright=process.env.PLAYWRIGHT_CORE;
const file='dom/nodes/Document-createTreeWalker.html';
const resources={[file]:'12885fbbc80b1d1e35815b925eacb50ae5cc5cfcb2b047a62b3ba53f1409826d',
 'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
 'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'};
const sentinel={name:'route assertion sentinel',message:'assert_true: route sentinel expected true got false'};
const assertion=`test(()=>assert_true(false,'route sentinel'),'route assertion sentinel');`;
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');

test('authored workers deliver a failing assertion and reject a dropped report', {skip:!root||!probe||!chrome||!playwright,timeout:120000},()=>{
 for(const [path,hash] of Object.entries(resources)) assert.equal(sha(readFileSync(join(root,path))),hash,path);
 const dir=mkdtempSync(join(tmpdir(),'host-route-workers-'));
 // This synthetic one-row manifest is only for a local mechanism test.
 const identity={implementation:'a'.repeat(40),sourceTree:'b'.repeat(40),wptRevision:'c'.repeat(40),trackedDiffSha256:sha('')};
 try {
  const npm=join(dir,'npm.mjs');
  writeFileSync(npm,`import vm from 'node:vm';const old=vm.runInContext;let injected=false;vm.runInContext=function(code,ctx,opts){if(opts?.filename===${JSON.stringify(file)}&&!injected){injected=true;Reflect.apply(old,this,[${JSON.stringify(assertion)},ctx]);}const out=Reflect.apply(old,this,[code,ctx,opts]);if(opts?.filename==='resources/testharness.js'&&process.env.ROUTE_DROP==='1'){const add=ctx.add_result_callback;ctx.add_result_callback=cb=>add(t=>{if(t.name!=='route assertion sentinel')cb(t)});}return out};`);
  const native=join(dir,'native.cjs');
  writeFileSync(native,`#!/usr/bin/env node\nconst fs=require('node:fs'),cp=require('node:child_process');const [p,d]=process.argv.slice(2);let s=fs.readFileSync(p,'utf8');const needle='add_completion_callback((_,s)=>__wptComplete={status:s.status,message:s.message});';if(s.split(needle).length!==2)process.exit(91);s=s.replace(needle,needle+${JSON.stringify(assertion)});if(process.env.ROUTE_DROP==='1'){const from='add_result_callback(t=>{const target=__wptResults';if(s.split(from).length!==2)process.exit(92);s=s.replace(from,\"add_result_callback(t=>{if(t.name==='route assertion sentinel')return;const target=__wptResults\");}fs.writeFileSync(p,s);const r=cp.spawnSync(${JSON.stringify(probe)},[p,d],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??93);`,{mode:0o755});
  const chromeHook=join(dir,'chrome.cjs');
  writeFileSync(chromeHook,`const {createRequire}=require('node:module');const requireP=createRequire(${JSON.stringify(join(resolve(playwright),'package.json'))});const {chromium}=requireP('playwright-core');const old=chromium.launch;chromium.launch=async function(...args){const browser=await Reflect.apply(old,this,args);const create=browser.newPage;browser.newPage=async function(...a){const page=await Reflect.apply(create,this,a);await page.route('**/resources/testharness.js',async route=>{const response=await route.fetch();let body=await response.text();if(process.env.ROUTE_DROP==='1'){const n='add_result_callback(t => window.__wptResults.push';if(body.split(n).length!==2)throw Error('callback missing');body=body.replace(n,\"add_result_callback(t => t.name === 'route assertion sentinel' ? undefined : window.__wptResults.push\");}await route.fulfill({response,body:body+'\\n'+${JSON.stringify(assertion)}})});return page};return browser};`);
  const workers=[['npm','harness/dom-wpt/nodes-npm-authored-worker.mjs',[root,file,JSON.stringify(resources)],['--import',npm]],['browserEnv','harness/dom-wpt/nodes-document-worker.mjs',[root,file,probe,JSON.stringify(resources)],[]],['chrome','harness/dom-wpt/chrome-worker.mjs',[root,file,chrome,playwright,JSON.stringify(resources)],['--require',chromeHook]]];
  for(const [name,worker,args,hook] of workers){
   const run=mode=>{const a=[...args];if(name==='browserEnv'&&mode!=='baseline')a[2]=native;const prefix=mode==='baseline'?[]:hook;const child=spawnSync(process.execPath,[...prefix,worker,...a],{encoding:'utf8',timeout:30000,maxBuffer:4*1024*1024,env:{...process.env,ROUTE_DROP:mode==='drop'?'1':'0'}});assert.equal(child.status,0,`${name} ${mode}: ${child.stderr}`);return JSON.parse(child.stdout)};
   const baseline=run('baseline'),fault=run('fault'),dropped=run('drop');
   if(name==='browserEnv'){assert.equal(dropped.complete?.status,0);assert.equal(validNativeAssertionHost(dropped.assertionHost),true);assert.deepEqual(dropped.results,baseline.results,'native drop changes only sentinel delivery');}
   const route={script:worker.split('/').at(-1),args};
   const workerSha256=sha(readFileSync(worker)),artifactSha256={probe:sha(readFileSync(probe)),chrome:sha(readFileSync(chrome))};
   const manifest={schema:1,kind:'source-pinned host inventory; not certification',identity,selection:{count:1,sha256:sha(file)},artifacts:{probe:{sha256:artifactSha256.probe,sourceProvenance:'unverified'},chrome:{sha256:artifactSha256.chrome,sourceProvenance:'unverified'}},variants:[{source:file,url:'/'+file,hosts:{[name]:{status:'unproven',preflight:'ready',route,workerSha256,resources}}}]};
   const manifestBytes=JSON.stringify(manifest),manifestSha256=sha(manifestBytes);
   const input={manifestBytes,manifestSha256,host:name,variant:'/'+file,observed:{identity,route,workerSha256,resources,artifactSha256},sentinel,baseline,fault};
   assert.ok(validateRouteControl(input),`${name} sentinel delivery`);
   assert.equal(validateRouteControl({...input,fault:dropped}),null,`${name} dropped sentinel`);
  }
 } finally {rmSync(dir,{recursive:true,force:true})}
});
