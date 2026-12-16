import test from 'node:test';
import assert from 'node:assert/strict';
import {dispatch} from './dispatch.mjs';
import {requiresNativeAssertion,validNativeAssertionEvidence} from './native-assertion-scope.mjs';
import {workerRequiresResources,checkedBatteryOutcome} from './battery-run.mjs';
import {OBSERVER_NEXT50_BLOBS} from './cohorts/observer-next50.mjs';

test('new observer routes require resources and canonical assertion delivery',()=>{
 for(const source of Object.keys(OBSERVER_NEXT50_BLOBS)){
  const row={source,url:'/'+source,type:'testharness',support:{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'}};
  assert.equal(dispatch(row,'browserEnv',{}),null);
  for(const engine of ['npm','browserEnv']){
   const route=dispatch(row,engine,{asyncProbe:'probe'});
   assert.equal(route.script,'observer-next50-worker.mjs');
   assert.equal(workerRequiresResources(route.script,row),true);
   assert.equal(checkedBatteryOutcome({results:[{name:'unproven pass',status:0}],complete:{status:0}},engine,source),'harness-error');
  }
  assert.equal(requiresNativeAssertion(source),true);
  assert.equal(validNativeAssertionEvidence('browserEnv',{file:source}),false);
 }
});
