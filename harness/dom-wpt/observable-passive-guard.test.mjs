import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {guardObservablePassive,OBSERVABLE_PASSIVE_SOURCE} from './observable-passive-guard.mjs';

test('guard proves callback delivery and catches swallowed subscriber assertions', {skip:!process.env.WPT_ROOT},()=>{
 const source=readFileSync(join(process.env.WPT_ROOT,OBSERVABLE_PASSIVE_SOURCE),'utf8');
 const resources={ [OBSERVABLE_PASSIVE_SOURCE]:'db71a89e90d40a3fe2f2b3910c453c3fc31e74cef098fe80bc5e0ccff358adaf','resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa','resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae' };
 assert.throws(()=>guardObservablePassive(source+' ',resources));assert.throws(()=>guardObservablePassive(source,{...resources,'resources/testharness.js':'0'.repeat(64)}));assert.throws(()=>guardObservablePassive(source,{...resources,'extra':'0'.repeat(64)}));
 const guarded=guardObservablePassive(source,resources),second=guarded.slice(guarded.lastIndexOf('test(t => {'));
 for(const mode of ['skip','bad','good']) {
  let status='pass',callback;
  class Target {when(){return {subscribe(fn){callback=fn;}}} dispatchEvent(event){if(mode!=='skip'){if(mode==='bad')event.defaultPrevented=true;try{callback(event)}catch{}}}}
  class Event {constructor(){this.defaultPrevented=false} preventDefault(){}}
  const context={EventTarget:Target,Event,assert_false:value=>{if(value)throw Error('assert false')},assert_equals:(a,b)=>{if(a!==b)throw Error('assert equals')},test:fn=>{const t={step_func:f=>(...args)=>{try{return f(...args)}catch{status='fail'}}};try{fn(t)}catch{status='fail'}}};
  vm.runInNewContext(second,context);assert.equal(status,mode==='good'?'pass':'fail',mode);
 }
});

test('guarded npm plan rejects edits after admission', {skip:!process.env.WPT_ROOT}, async()=>{
 const {generatedPlan,executeGenerated}=await import('./nodes-generated-worker.mjs');
 const {RANGE_LOAD_HARNESS}=await import('./range-load-evidence.mjs');
 const resources={...RANGE_LOAD_HARNESS,[OBSERVABLE_PASSIVE_SOURCE]:'db71a89e90d40a3fe2f2b3910c453c3fc31e74cef098fe80bc5e0ccff358adaf'};
 const variant='/'+OBSERVABLE_PASSIVE_SOURCE.replace(/\.js$/,'.html'), plan=generatedPlan(process.env.WPT_ROOT,OBSERVABLE_PASSIVE_SOURCE,variant,resources);
 plan.source+=' ';await assert.rejects(executeGenerated(plan),/unverified guarded plan/);
});
