import {readFileSync,writeFileSync,mkdtempSync,rmSync} from 'node:fs';
import {spawnSync,execFileSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {join} from 'node:path';
import {tmpdir} from 'node:os';
const root='/private/tmp/turbo-dom-wpt-checkout', file='dom/nodes/Element-insertAdjacentElement.html', probe='/private/tmp/dom-401-d365-artifacts/wpt_document_probe';
const chrome='/private/tmp/turbo-dom-chrome-158/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing',playwright='/Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core';
const pins={[file]:'5d600b84b82d8179b276c67c7fafa1a5332a19b52810b6e2f88cf36818425fed','resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa','resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'};
const workers=['harness/dom-wpt/nodes-npm-authored-worker.mjs','harness/dom-wpt/worker.mjs','harness/dom-wpt/nodes-document-worker.mjs','harness/dom-wpt/chrome-worker.mjs'];
const sha=path=>createHash('sha256').update(readFileSync(path)).digest('hex');
for(const [path,expected] of Object.entries(pins))if(sha(join(root,path))!==expected)throw Error('WPT resource drift '+path);
const provenance=JSON.parse(readFileSync('/private/tmp/dom-401-d365-build-provenance.json'));
for(const [path,key] of [[probe,probe],['turbo-dom-parser.darwin-arm64.node','/private/tmp/dom-401-d365-artifacts/turbo-dom-parser.darwin-arm64.node'],['native-css/turbo-dom-css.darwin-arm64.node','/private/tmp/dom-401-d365-artifacts/turbo-dom-css.darwin-arm64.node']])if(sha(path)!==provenance.artifactSha256[key])throw Error('artifact drift '+path);
if(sha(chrome)!=='61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97')throw Error('Chrome drift');
if(execFileSync('git',['-C',root,'rev-parse','HEAD'],{encoding:'utf8'}).trim()!=='e4262470e942d456c363f674c6b5eec749845aca'||execFileSync('git',['-C',root,'status','--porcelain','--untracked-files=no'],{encoding:'utf8'}).trim())throw Error('WPT checkout not pinned and clean');
if(execFileSync('git',['status','--porcelain','--untracked-files=no'],{encoding:'utf8'}).trim())throw Error('tracked source dirty');
const sourceCommit=execFileSync('git',['rev-parse','HEAD'],{encoding:'utf8'}).trim(),workerPins=Object.fromEntries(workers.map(path=>[path,sha(path)]));
if(sourceCommit!=='541768c6cc591b2d9227c0cf6ba3cdc9fcd2ac23')throw Error('worker source drift');
const expectedWorkers=['79c3af9658f64555a4716db9976d50f6a3c5be44f11c898a68c8963ddd9a1613','35f3fe7be9ea0612e5ec73fd37b175ef66a4dbf8dd60bc8c170f79ef8a132a5a','ecba46e984dfa97ea09ba919888f5262e527c99be2396ee72f2332065f669aba','894c122a1236708e57479149f607d230eb1e182212db52b1e3765c78b0ffa74f'];
for(let i=0;i<workers.length;i++)if(workerPins[workers[i]]!==expectedWorkers[i])throw Error('worker drift '+workers[i]);
const dir=mkdtempSync(join(tmpdir(),'adjacent-element-audit-'));
try {
 const fault=`Element.prototype.insertAdjacentElement=function(){}`;
 const npm=join(dir,'npm-fault.mjs');writeFileSync(npm,`import vm from 'node:vm';const old=vm.runInContext;vm.runInContext=function(code,ctx,opts){const value=Reflect.apply(old,this,[code,ctx,opts]);if(opts?.filename==='resources/testharness.js')Reflect.apply(old,this,[${JSON.stringify(fault)},ctx]);return value};`);
 const native=join(dir,'native-fault.cjs');writeFileSync(native,`#!/usr/bin/env node\nconst fs=require('node:fs'),cp=require('node:child_process');const [p,d]=process.argv.slice(2);let s=fs.readFileSync(p,'utf8');const needle='      if(i===0){';if(s.split(needle).length!==2)process.exit(91);s=s.replace(needle,${JSON.stringify(fault)}+';\\n'+needle);fs.writeFileSync(p,s);const r=cp.spawnSync(${JSON.stringify(probe)},[p,d],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??92);`,{mode:0o755});
 const chromeFault=join(dir,'chrome-fault.cjs');writeFileSync(chromeFault,`const {createRequire}=require('node:module');const requireP=createRequire(${JSON.stringify(join(playwright,'package.json'))});const {chromium}=requireP('playwright-core');const old=chromium.launch;chromium.launch=async function(...args){const browser=await Reflect.apply(old,this,args);const create=browser.newPage;browser.newPage=async function(...a){const page=await Reflect.apply(create,this,a);await page.addInitScript(()=>{Element.prototype.insertAdjacentElement=function(){}});return page};return browser};`);
 const runs={};for(const [name,worker,args] of [['npm',workers[0],[root,file,JSON.stringify(pins)]],['browserEnv',workers[2],[root,file,probe,JSON.stringify(pins)]],['chrome',workers[3],[root,file,chrome,playwright,JSON.stringify(pins)]]])for(const mode of ['baseline','fault']){let actual=[...args],prefix=[];if(mode==='fault'){if(name==='npm')prefix=['--import',npm];if(name==='chrome')prefix=['--require',chromeFault];if(name==='browserEnv')actual[2]=native}const run=spawnSync(process.execPath,[...prefix,worker,...actual],{encoding:'utf8',timeout:30000,maxBuffer:4*1024*1024});if(run.status!==0)throw Error(name+' '+mode+' '+run.stderr);runs[name+'-'+mode]=JSON.parse(run.stdout)}
 const names=runs['chrome-baseline'].results.map(row=>row.name);
 if(names.length!==6 || new Set(names).size!==6)throw Error('unexpected WPT rows');
 for(const [key,value] of Object.entries(runs)) {
  const expected=key.endsWith('-fault')?1:0;
  if(value.complete?.status!==0 || value.results?.length!==6 || value.results.some((row,i)=>row.name!==names[i] || row.status!==expected)) throw Error('unexpected observation '+key+' '+JSON.stringify(value));
 }
 console.log(JSON.stringify({sourceCommit,wptRevision:execFileSync('git',['-C',root,'rev-parse','HEAD'],{encoding:'utf8'}).trim(),resources:pins,workerPins,nativeProbeSha256:sha(probe),chromeSha256:sha(chrome),runs},null,2));
} finally {rmSync(dir,{recursive:true,force:true})}
