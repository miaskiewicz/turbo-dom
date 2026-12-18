import {scopedFaultPreload} from './test-support/npm-scoped-fault.mjs';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {mkdtempSync,mkdirSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname,join} from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {makeDocumentProbe} from './nodes-document-worker.mjs';
import {TOKENLIST_ITERATION_SOURCE as file,guardTokenListScript,validTokenListResources} from './tokenlist-iteration-proof.mjs';
const names=[file,'resources/testharness.js','resources/testharnessreport.js'],hash=x=>createHash('sha256').update(x).digest('hex');
const modes={healthy:'',entries:`Object.defineProperty(list,'entries',{value:function*(){},configurable:true});`,callback:`Object.defineProperty(list,'forEach',{value(){},configurable:true});`,swallow:'swallow',swallowCallback:`Object.defineProperty(list,'forEach',{value(fn){for(let i=0;i<2;i++){try{fn('a',i,list)}catch{}}},configurable:true});`};
function check(result,mode){
 if(mode==='swallow'||mode==='callback'||mode==='swallowCallback'){ assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'DOMTokenList assertion sentinel failed');if(result.partialResults)assert.deepEqual(result.results,[]);assert.equal((result.partialResults??result.results).length,6);return;}
 assert.equal(result.complete.status,0);
 if(mode==='entries')assert.equal(result.results.find(x=>x.name==='classList.entries').status,1);
 if(mode==='callback')assert.equal(result.results.find(x=>x.name==='classList.forEach').status,1);
}
test('native real harness catches empty entries, skipped callback and swallowed assertion',{skip:!process.env.WPT_ROOT || !process.env.WPT_NATIVE_DOCUMENT_PROBE,timeout:30000},()=>{
 const root=process.env.WPT_ROOT,html=readFileSync(join(root,file),'utf8'),harness=readFileSync(join(root,names[1]),'utf8'),dir=mkdtempSync(join(tmpdir(),'wpt-tokenlist-native-'));
 const scripts=[...html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)].filter(x=>!x[1].includes('src')).map(x=>guardTokenListScript(x[2]));assert.equal(scripts.length,1);
 try{const doc=join(dir,'fixture.html');writeFileSync(doc,html);
  for(const [mode,patch] of Object.entries(modes)){
   const injected=mode==='swallow'?'assert_equals=()=>{};':`{const list=document.querySelector('span').classList;${patch}}`;
   const probe=join(dir,mode+'.js');writeFileSync(probe,makeDocumentProbe([harness,injected,...scripts],false,0,false,false,false,false,true));
   const run=spawnSync(process.env.WPT_NATIVE_DOCUMENT_PROBE,[probe,doc],{encoding:'utf8',timeout:8000});assert.equal(run.status,0,run.stderr);check(JSON.parse(run.stdout),mode);
  }
 }finally{rmSync(dir,{recursive:true,force:true})}
});
test('npm real harness rejects skipped or swallowed callback assertions',{skip:!process.env.WPT_ROOT,timeout:30000},()=>{
 const root=process.env.WPT_ROOT,dir=mkdtempSync(join(tmpdir(),'wpt-tokenlist-npm-')),worker=fileURLToPath(new URL('./worker.mjs',import.meta.url));
 const resources=Object.fromEntries(names.map(name=>[name,hash(readFileSync(join(root,name)))]));assert.equal(validTokenListResources(resources),true);
 try{const runtime=pathToFileURL(fileURLToPath(new URL('../../src/runtime/index.mjs',import.meta.url))).href;
  for(const [mode,patch] of Object.entries(modes)){
   const preload=join(dir,mode+'.mjs');
   const source=mode==='swallow'?`import vm from 'node:vm';const old=vm.runInContext;vm.runInContext=function(code,ctx,opts){const value=Reflect.apply(old,this,[code,ctx,opts]);if(opts?.filename==='resources/testharness.js')Reflect.apply(old,this,['assert_equals=()=>{}',ctx]);return value};`:scopedFaultPreload(file,`const old=Document.prototype.querySelector;Document.prototype.querySelector=function(s){const el=Reflect.apply(old,this,[s]);if(s==='span'&&el){const list=el.classList;${patch}}return el};`);
   writeFileSync(preload,source);const run=spawnSync(process.execPath,['--import',preload,worker,root,file,JSON.stringify(resources)],{encoding:'utf8',timeout:8000});assert.equal(run.status,0,run.stderr);check(JSON.parse(run.stdout),mode);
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
