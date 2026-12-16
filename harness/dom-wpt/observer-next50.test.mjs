import {test} from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {createEnvironment} from './npm-conformance-runtime.mjs';
import {executeAssertionHarness} from './npm-assertion-execution.mjs';
import {OBSERVER_TEXT_ASSERTION_FACTORY_SOURCE,observerTextAssertionObservation,validAssertionDelivery} from './assertion-delivery-proof.mjs';
import {OBSERVER_NEXT50_BLOBS,isObserverNext50} from './cohorts/observer-next50.mjs';

test('observer cohort pins twelve unique authored variants',()=>{
 assert.equal(Object.keys(OBSERVER_NEXT50_BLOBS).length,12);
 for(const source of Object.keys(OBSERVER_NEXT50_BLOBS))assert.equal(isObserverNext50(source,'/'+source,Buffer.from('changed')),false);
});
test('textContent entrypoint allowance rejects changed registrations',{skip:!process.env.WPT_ROOT},()=>{
 const root=process.env.WPT_ROOT,env=createEnvironment('');
 try {
  const sandbox={};for(const key of env.globalKeys)if(typeof key==='string')try{sandbox[key]=env.window[key]}catch{}
  const context=vm.createContext(sandbox);context.self=context.window=context.parent=context.top=context.globalThis=context;
  Object.assign(context,{setTimeout:()=>1,clearTimeout:()=>{},setInterval:()=>1,clearInterval:()=>{}});
  const factory=vm.runInContext(OBSERVER_TEXT_ASSERTION_FACTORY_SOURCE,context)(context);
  const measure=executeAssertionHarness(readFileSync(join(root,'resources/testharness.js'),'utf8'),context,factory);
  assert.equal(validAssertionDelivery(observerTextAssertionObservation(measure)),true);
  const source=readFileSync(join(root,'dom/nodes/MutationObserver-textContent.html'),'utf8');
  const script=source.match(/<script>([\s\S]*?)<\/script>/)[1];
  const declaration=script.slice(script.indexOf('async function test()'),script.lastIndexOf('\ntest();')).trimEnd();
  vm.runInContext(declaration,context);
  assert.equal(validAssertionDelivery(observerTextAssertionObservation(measure)),true);
  vm.runInContext('test=async function test(){return 1}',context);
  assert.equal(validAssertionDelivery(observerTextAssertionObservation(measure)),false);
 } finally {env.reset();}
});
test('observer worker stops on changed source before native launch',{skip:!process.env.WPT_ROOT},async()=>{
 const {mkdtempSync,mkdirSync,writeFileSync,rmSync}=await import('node:fs');
 const {tmpdir}=await import('node:os');
 const {dirname}=await import('node:path');
 const {createHash}=await import('node:crypto');
 const {spawnSync}=await import('node:child_process');
 const root=mkdtempSync(join(tmpdir(),'observer-next50-pin-'));
 const file='dom/nodes/MutationObserver-callback-arguments.html',expected={};
 try {
  for(const name of [file,'resources/testharness.js','resources/testharnessreport.js']){
   const bytes=readFileSync(join(process.env.WPT_ROOT,name));mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),bytes);expected[name]=createHash('sha256').update(bytes).digest('hex');
  }
  const changed=Buffer.concat([readFileSync(join(root,file)),Buffer.from(' ')]);writeFileSync(join(root,file),changed);
  for(const repin of [false,true]){
   const hashes=repin?{...expected,[file]:createHash('sha256').update(changed).digest('hex')}:expected;
   const run=spawnSync(process.execPath,[new URL('./observer-next50-worker.mjs',import.meta.url).pathname,root,file,'/'+file,'browserEnv','/missing-probe',JSON.stringify(hashes)],{encoding:'utf8'});
   assert.equal(run.status,0);const report=JSON.parse(run.stdout);
   assert.equal(report.outcome,repin?'unsupported':'harness-error');
   assert.match(report.reason,repin?/unreviewed observer fixture/:/resource differs from preflight/);
   assert.deepEqual(report.results,[]);
  }
 } finally {rmSync(root,{recursive:true,force:true});}
});
