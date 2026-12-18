import { test } from 'node:test';
import assert from 'node:assert/strict';
import { consumeHistoricalProof, HISTORICAL_TYPES } from './historical-mutation-proof.mjs';
const expected=HISTORICAL_TYPES.map((_,i)=>({name:`__wpt_historical_${i}__`,status:1,message:'assert_false: historical mutation sentinel expected false got true'}));
test('historical proof requires every exact-type captured failure',()=>{
 const prior={name:'prior',status:1},rows=[prior,...expected];assert.equal(consumeHistoricalProof(rows,1),true);assert.deepEqual(rows,[prior]);
 for(const change of [[],expected.slice(1),expected.map((x,i)=>i===4?{...x,status:0}:x),expected.map((x,i)=>i===7?{...x,message:'wrong'}:x),[...expected,{name:'extra'}]]){const rows=[prior,...change];assert.equal(consumeHistoricalProof(rows,1),false);assert.equal(rows[0],prior)}
});

test('real npm and native harnesses reject lost delivery and swallowed assertions',{skip:!process.env.WPT_ROOT || !process.env.WPT_ASYNC_PROBE,timeout:60000},async()=>{
 const {spawnSync}=await import('node:child_process');const {readFileSync,mkdtempSync,writeFileSync,rmSync}=await import('node:fs');const {tmpdir}=await import('node:os');const {join}=await import('node:path');const {makeAsyncProbe}=await import('./browser-env-async.mjs');
 const harness=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8'), index=new URL('../../src/runtime/index.mjs',import.meta.url).href,proof=new URL('./historical-mutation-proof.mjs',import.meta.url).href;
 const sabotage={good:'',target:"{const p=EventTarget.prototype,old=p.dispatchEvent;p.dispatchEvent=function(e){if(e.type==='DOMNodeRemoved')return true;return old.call(this,e)}}",body:"{const b=document.body,old=b.addEventListener;b.addEventListener=function(t,...a){if(t==='DOMNodeRemoved')return;return old.call(this,t,...a)}}",swallow:'assert_false=()=>{}'};
 const dir=mkdtempSync(join(tmpdir(),'historical-proof-'));
 try {for(const [mode,patch] of Object.entries(sabotage)){
  const script=`import{readFileSync}from'node:fs';import vm from'node:vm';import{createEnvironment}from${JSON.stringify(index)};import{HISTORICAL_PROOF_SCRIPT,consumeHistoricalProof}from${JSON.stringify(proof)};const env=createEnvironment('<!doctype html><body></body>'),sandbox={};for(const k of env.globalKeys)if(typeof k==='string')try{sandbox[k]=env.window[k]}catch{};const ctx=vm.createContext(sandbox);ctx.window=env.window;ctx.self=env.window;ctx.globalThis=env.window;Object.assign(ctx,{setTimeout,clearTimeout,setInterval,clearInterval,console});vm.runInContext(readFileSync(process.env.WPT_ROOT+'/resources/testharness.js','utf8'),ctx);for(const k of Object.getOwnPropertyNames(env.window))if(!(k in ctx))try{ctx[k]=env.window[k]}catch{};ctx.setup({explicit_done:true,output:false});const rows=[];ctx.add_result_callback(t=>rows.push({name:t.name,status:t.status,message:t.message}));vm.runInContext(${JSON.stringify(patch)},ctx);vm.runInContext(HISTORICAL_PROOF_SCRIPT,ctx);console.log(JSON.stringify({ok:consumeHistoricalProof(rows,0)}));process.exit(0)`;
  const npm=spawnSync(process.execPath,['--input-type=module','-e',script],{encoding:'utf8',timeout:8000,env:process.env});assert.equal(npm.status,0,npm.stderr);assert.equal(JSON.parse(npm.stdout).ok,mode==='good',`npm ${mode}`);
  const file=join(dir,mode+'.js');writeFileSync(file,makeAsyncProbe([harness+'\n'+patch,"test(()=>assert_true(true),'fixture')"],{historicalSentinel:true}));
  const native=spawnSync(process.env.WPT_ASYNC_PROBE,[file],{encoding:'utf8',timeout:8000});
  if(mode==='good'){assert.equal(native.status,0,native.stderr);const output=JSON.parse(native.stdout);assert.deepEqual(output.results.map(x=>x.name),['fixture'])}else assert.ok(native.status!==0 || !native.stdout.includes('"fixture"'),`native ${mode} accepted fixture`);
 }} finally {rmSync(dir,{recursive:true,force:true})}
});

test('historical workers reject changed source and harness bytes',{skip:!process.env.WPT_ROOT,timeout:30000},async()=>{
 const {spawnSync}=await import('node:child_process');const {readFileSync,mkdtempSync,mkdirSync,writeFileSync,rmSync}=await import('node:fs');const {tmpdir}=await import('node:os');const {join,dirname}=await import('node:path');const {createHash}=await import('node:crypto');const {fileURLToPath}=await import('node:url');
 const file='dom/historical-mutation-events.html',names=[file,'resources/testharness.js','resources/testharnessreport.js'],original=Object.fromEntries(names.map(n=>[n,readFileSync(join(process.env.WPT_ROOT,n))]));
 const hash=b=>createHash('sha256').update(b).digest('hex'),baseline=Object.fromEntries(names.map(n=>[n,hash(original[n])])),root=mkdtempSync(join(tmpdir(),'historical-pin-'));
 try {for(const n of names){mkdirSync(dirname(join(root,n)),{recursive:true});writeFileSync(join(root,n),original[n])}
 for(const changed of names){writeFileSync(join(root,changed),Buffer.concat([original[changed],Buffer.from(' ')]));for(const adjusted of [false,true]){
  const expected={...baseline,...(adjusted?{[changed]:hash(readFileSync(join(root,changed)))}:{})};
  for(const [worker,args] of [['npm-window-event-worker.mjs',[root,file,JSON.stringify(expected)]],['observer-authored-async-worker.mjs',[root,file,'/'+file,'/unused',JSON.stringify(expected)]]]){
   const run=spawnSync(process.execPath,[fileURLToPath(new URL('./'+worker,import.meta.url)),...args],{encoding:'utf8',timeout:5000});
   if(run.status===0){const result=JSON.parse(run.stdout);assert.ok(['unsupported','harness-error'].includes(result.outcome));assert.deepEqual(result.results,[])}else assert.ok(run.stderr.length>0,`${worker} failed without error`);
  }
 }writeFileSync(join(root,changed),original[changed])}
 }finally{rmSync(root,{recursive:true,force:true})}
});
