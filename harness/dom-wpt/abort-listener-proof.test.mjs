import { test } from 'node:test';
import assert from 'node:assert/strict';
import { consumeAbortProof } from './abort-listener-proof.mjs';
const expected=[['__wpt_abort_handler__','abort handler sentinel'],['__wpt_abort_listener__','abort listener sentinel'],['__wpt_static_handler__','static handler sentinel'],['__wpt_static_listener__','static listener sentinel']].map(([name,message])=>({name,status:1,message:`assert_unreached: ${message} Reached unreachable code`}));
test('abort proof requires four captured assertion failures and preserves earlier results',()=>{
 const prior={name:'prior',status:1},rows=[prior,...expected];assert.equal(consumeAbortProof(rows,1),true);assert.deepEqual(rows,[prior]);
 for(const change of [[],expected.slice(0,3),[{...expected[0],status:0},...expected.slice(1)],[...expected.slice(0,3),{...expected[3],message:'other'}],[...expected,{name:'extra'}]]) {
  const rows=[prior,...change];assert.equal(consumeAbortProof(rows,1),false);assert.equal(rows[0],prior);
 }
});

test('native generated and virtual hosts reject dropped callbacks and swallowed failures',async()=>{
 const vm=await import('node:vm');const {makeGeneratedProbe}=await import('./browser-env-generated.mjs');const {makeAsyncProbe}=await import('./browser-env-async.mjs');
 const harness=mode=>`
 let result,completion;globalThis.setup=()=>{};globalThis.add_result_callback=f=>result=f;globalThis.add_completion_callback=f=>completion=f;globalThis.done=()=>completion([],{status:0});
 globalThis.Event=class {constructor(type){this.type=type}};globalThis.dispatchEvent=()=>{};
 globalThis.assert_unreached=m=>{throw Error('assert_unreached: '+m+' Reached unreachable code')};globalThis.assert_true=v=>{if(!v)throw Error('false')};
 class S {constructor(drop){this.drop=drop;this.handlers=[];this.handler=null}set onabort(f){if(!this.drop)this.handler=f}addEventListener(type,f){if(!this.drop)this.handlers.push(f)}dispatchEvent(e){if(this.handler)this.handler(e);for(const f of this.handlers)f(e)}}
 globalThis.AbortController=class {constructor(){this.signal=new S(${mode==='drop-fresh'})}abort(){this.signal.dispatchEvent(new Event('abort'))}};
 globalThis.AbortSignal=class {static abort(){return new S(${mode==='drop-static'})}};
 globalThis.test=(fn,name)=>{const t={step_func:f=>f,unreached_func:m=>()=>assert_unreached(m)};try{fn(t);result({name,status:0})}catch(e){result({name,status:${mode==='swallow'?0:1},message:e.message})}};`;
 for(const generator of [scripts=>makeGeneratedProbe(scripts,{abortSentinel:true}),scripts=>makeAsyncProbe(scripts,{abortSentinel:true})]){
  const good=JSON.parse(await vm.runInNewContext(generator([harness('good'),`test(()=>assert_true(true),'fixture')`]),{}));
  assert.deepEqual(good.results.map(x=>[x.name,x.status]),[['fixture',0]]);assert.equal(good.windowHost.abortSentinel,'captured-fresh-and-static-abort-assertions');
  for(const mode of ['drop-fresh','drop-static','swallow']) await assert.rejects(vm.runInNewContext(generator([harness(mode),`test(()=>{},'fixture')`]),{}),/abort listener assertion proof failed/);
 }
});

test('npm host proof rejects dropped fresh and static signal callbacks',{skip:!process.env.WPT_ROOT,timeout:15000},async()=>{
 const {spawnSync}=await import('node:child_process');const worker=new URL('./nodes-generated-worker.mjs',import.meta.url).href,index=new URL('../../src/runtime/index.mjs',import.meta.url).href;
 for(const mode of ['good','drop-handler','drop-static']){
  const script=`import{readFileSync}from'node:fs';import{executeGenerated}from${JSON.stringify(worker)};import{createEnvironment}from${JSON.stringify(index)};
   const mode=${JSON.stringify(mode)},proto=AbortSignal.prototype,old=Object.getOwnPropertyDescriptor(proto,'onabort'),abort=AbortSignal.abort;
   if(mode==='drop-handler')Object.defineProperty(proto,'onabort',{...old,set(){}});
   if(mode==='drop-static')AbortSignal.abort=function(...a){const s=Reflect.apply(abort,this,a);s.dispatchEvent=()=>true;return s};
   try{const r=await executeGenerated({file:'dom/abort/event.any.js',harness:readFileSync(process.env.WPT_ROOT+'/resources/testharness.js','utf8'),source:"test(()=>assert_true(true),'fixture')",scripts:[],resources:{}},()=>createEnvironment('<!doctype html><body></body>'));console.log(JSON.stringify({ok:true,results:r.results,proof:r.windowHost.abortSentinel}));}
   catch(e){console.log(JSON.stringify({ok:false,error:e.message}))}finally{Object.defineProperty(proto,'onabort',old);AbortSignal.abort=abort;process.exit(0)}`;
  const run=spawnSync(process.execPath,['--input-type=module','-e',script],{encoding:'utf8',timeout:8000,env:process.env});assert.equal(run.status,0,run.stderr);
  const result=JSON.parse(run.stdout);if(mode==='good'){assert.equal(result.ok,true);assert.deepEqual(result.results.map(x=>x.name),['fixture']);assert.equal(result.proof,'captured-fresh-and-static-abort-assertions')}else{assert.equal(result.ok,false);assert.match(result.error,/abort listener assertion proof failed/)}
 }
});

test('all abort proof workers reject changed pinned bytes even if preflight hashes change',{skip:!process.env.WPT_ROOT,timeout:15000},async()=>{
 const {mkdtempSync,mkdirSync,readFileSync,writeFileSync,rmSync}=await import('node:fs');const {dirname,join}=await import('node:path');const {tmpdir}=await import('node:os');const {createHash}=await import('node:crypto');const {spawnSync}=await import('node:child_process');const {fileURLToPath}=await import('node:url');
 const workers={npm:fileURLToPath(new URL('./nodes-generated-worker.mjs',import.meta.url)),sync:fileURLToPath(new URL('./browser-env-generated.mjs',import.meta.url)),async:fileURLToPath(new URL('./browser-env-async.mjs',import.meta.url))};
 for(const file of ['dom/abort/event.any.js','dom/abort/AbortSignal.any.js']){
  const root=mkdtempSync(join(tmpdir(),'abort-proof-pin-')),names=[file,'resources/testharness.js','resources/testharnessreport.js'],original={};
  try {
   for(const name of names){const bytes=readFileSync(join(process.env.WPT_ROOT,name));original[name]=bytes;mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),bytes)}
   for(const changed of names){writeFileSync(join(root,changed),Buffer.concat([original[changed],Buffer.from(' ')]));
    const expected=Object.fromEntries(names.map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')])),variant='/'+file.replace(/\.js$/,'.html');
    for(const kind of ['npm',file.endsWith('/event.any.js')?'sync':'async']){
     const args=kind==='npm'?[root,file,variant,JSON.stringify(expected)]:[root,file,variant,'/unused',JSON.stringify(expected)];
     const run=spawnSync(process.execPath,[workers[kind],...args],{encoding:'utf8',timeout:5000});assert.equal(run.status,0,run.stderr);
     const result=JSON.parse(run.stdout);assert.equal(result.outcome,'unsupported');assert.match(result.reason,/abort proof resources/);assert.deepEqual(result.results,[]);
    }
    writeFileSync(join(root,changed),original[changed]);
   }
  } finally {rmSync(root,{recursive:true,force:true})}
 }
});
