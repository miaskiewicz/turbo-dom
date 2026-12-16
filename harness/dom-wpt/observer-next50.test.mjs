import {test} from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {createEnvironment} from './npm-conformance-runtime.mjs';
import {executeAssertionHarness} from './npm-assertion-execution.mjs';
import {OBSERVER_TEXT_ASSERTION_FACTORY_SOURCE,observerTextAssertionObservation,validAssertionDelivery} from './assertion-delivery-proof.mjs';
import {OBSERVER_NEXT50_BLOBS,isObserverNext50} from './cohorts/observer-next50.mjs';

test('observer cohort pins ten unique authored variants',()=>{
 assert.equal(Object.keys(OBSERVER_NEXT50_BLOBS).length,10);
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
