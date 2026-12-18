import {scopedFaultPreload} from './test-support/npm-scoped-fault.mjs';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {mkdtempSync,mkdirSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname,join} from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {NODELIST_ITERABLE_SOURCE as file,NODELIST_PROOF_MODEL,validNodeListResources,guardNodeListScript,consumeNodeListSentinel} from './nodelist-iteration-proof.mjs';
import {makeDocumentProbe} from './nodes-document-worker.mjs';
const names=[file,'resources/testharness.js','resources/testharnessreport.js'],hash=x=>createHash('sha256').update(x).digest('hex');
const target='NodeList is iterable via for-of loop.';

test('NodeList guard requires exact loop shape and captured sentinel failure',()=>{
 assert.throws(()=>guardNodeListScript('other'),/loop shape/);
 const row={name:'__wpt_nodelist_sentinel__',status:1,message:'assert_equals: nodelist assertion sentinel expected "__nodelist_guard__" but got "1"'};
 const rows=[{name:'prior',status:1},row];assert.equal(consumeNodeListSentinel(rows,1),true);assert.deepEqual(rows,[{name:'prior',status:1}]);
 for(const x of [[],[{...row,status:0}],[{...row,message:'wrong'}],[row,row]])assert.equal(consumeNodeListSentinel([...x],0),false);
 assert.equal(validNodeListResources({}),false);
});

test('real npm worker catches a broken later iterator and swallowed assertions',{skip:!process.env.WPT_ROOT,timeout:30000},()=>{
 const root=process.env.WPT_ROOT,dir=mkdtempSync(join(tmpdir(),'wpt-nodelist-npm-')),worker=fileURLToPath(new URL('./worker.mjs',import.meta.url));
 const resources=Object.fromEntries(names.map(name=>[name,hash(readFileSync(join(root,name)))]));assert.equal(validNodeListResources(resources),true);
 try {
  const runtime=pathToFileURL(fileURLToPath(new URL('../../src/runtime/index.mjs',import.meta.url))).href;
  for(const [mode,patch] of [
   ['healthy',''],
   ['first-only',scopedFaultPreload(file,`const old=Document.prototype.querySelectorAll;let count=0;Document.prototype.querySelectorAll=function(s){const list=Reflect.apply(old,this,[s]);if(s==='p'&&count++===0){const copy=Array.from(list);Object.defineProperty(copy,Symbol.iterator,{value:function*(){}});return copy}return list};`)],
   ['every-list',scopedFaultPreload(file,`const old=Document.prototype.querySelectorAll;Document.prototype.querySelectorAll=function(s){const list=Reflect.apply(old,this,[s]);if(s==='p'){const copy=Array.from(list);Object.defineProperty(copy,Symbol.iterator,{value:function*(){}});return copy}return list};`)],
   ['swallow',`import vm from 'node:vm';const old=vm.runInContext;vm.runInContext=function(code,ctx,opts){const value=Reflect.apply(old,this,[code,ctx,opts]);if(opts?.filename==='resources/testharness.js')Reflect.apply(old,this,['assert_equals=()=>{}',ctx]);return value};`],
  ]){
   const preload=join(dir,mode+'.mjs');writeFileSync(preload,patch);const run=spawnSync(process.execPath,['--import',preload,worker,root,file,JSON.stringify(resources)],{encoding:'utf8',timeout:8000});assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout);
   if(mode==='healthy'){assert.equal(result.complete.status,0);assert.equal(result.windowHost.model,NODELIST_PROOF_MODEL);assert.equal(result.results.length,8);assert.ok(result.results.every(x=>x.status===0));}
   else if(mode==='first-only'){assert.equal(result.complete.status,0);assert.equal(result.windowHost.model,NODELIST_PROOF_MODEL);const row=result.results.find(x=>x.name===target);assert.equal(row.status,1);assert.match(row.message,/nodelist iteration count guard/);}
   else {assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'NodeList assertion sentinel failed');assert.equal(result.results.length,8);assert.ok(result.results.every(x=>!x.name.startsWith('__wpt_nodelist_')));}
  }
 } finally {rmSync(dir,{recursive:true,force:true})}
});

test('native real harness catches a broken later iterator and swallowed assertions',{skip:!process.env.WPT_ROOT || !process.env.WPT_NATIVE_DOCUMENT_PROBE,timeout:30000},()=>{
 const root=process.env.WPT_ROOT,html=readFileSync(join(root,file),'utf8'),harness=readFileSync(join(root,names[1]),'utf8'),dir=mkdtempSync(join(tmpdir(),'wpt-nodelist-native-'));
 const scripts=[...html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)].filter(x=>!x[1].includes('src')).map(x=>guardNodeListScript(x[2]));assert.equal(scripts.length,1);
 try {const doc=join(dir,'fixture.html');writeFileSync(doc,html);
  for(const [mode,patch] of [
   ['healthy',''],
   ['first-only',`{const old=document.querySelectorAll.bind(document);let count=0;document.querySelectorAll=function(s){const list=old(s);if(s==='p'&&count++===0)Object.defineProperty(list,Symbol.iterator,{value:function*(){}});return list}}`],
   ['every-list',`{const old=document.querySelectorAll.bind(document);document.querySelectorAll=function(s){const list=old(s);if(s==='p')Object.defineProperty(list,Symbol.iterator,{value:function*(){}});return list}}`],
   ['swallow','assert_equals=()=>{};'],
  ]){
   const probe=join(dir,mode+'.js');writeFileSync(probe,makeDocumentProbe([harness,patch,...scripts],false,0,false,false,false,true));const run=spawnSync(process.env.WPT_NATIVE_DOCUMENT_PROBE,[probe,doc],{encoding:'utf8',timeout:8000});assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout);const observed=result.outcome==='harness-error'?result.partialResults:result.results;if(result.outcome==='harness-error')assert.deepEqual(result.results,[]);
   if(mode==='healthy'){assert.equal(result.complete.status,0);assert.equal(observed.length,8);assert.ok(observed.every(x=>x.status===0));}
   else if(mode==='first-only'){assert.equal(result.complete.status,0);const row=observed.find(x=>x.name===target);assert.equal(row.status,1);assert.match(row.message,/nodelist iteration count guard/);}
   else {assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'NodeList assertion sentinel failed');assert.equal(observed.length,8);assert.ok(observed.every(x=>!x.name.startsWith('__wpt_nodelist_')));}
  }
 }finally{rmSync(dir,{recursive:true,force:true})}
});

test('both workers reject changed fixture or harness even with adjusted expected hashes',{skip:!process.env.WPT_ROOT,timeout:15000},()=>{
 const root=mkdtempSync(join(tmpdir(),'wpt-nodelist-pin-')),original={};
 try {for(const name of names){const bytes=readFileSync(join(process.env.WPT_ROOT,name));original[name]=bytes;mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),bytes)}
  for(const name of names){writeFileSync(join(root,name),Buffer.concat([original[name],Buffer.from(' ')]));const resources=Object.fromEntries(names.map(n=>[n,hash(readFileSync(join(root,n)))]));
   for(const [worker,args] of [['worker.mjs',[root,file,JSON.stringify(resources)]],['nodes-document-worker.mjs',[root,file,'/unused',JSON.stringify(resources)]]]){const run=spawnSync(process.execPath,[fileURLToPath(new URL('./'+worker,import.meta.url)),...args],{encoding:'utf8',timeout:5000});assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout);assert.equal(result.outcome,'unsupported');assert.deepEqual(result.results,[])}
   writeFileSync(join(root,name),original[name]);
  }
 } finally {rmSync(root,{recursive:true,force:true})}
});
