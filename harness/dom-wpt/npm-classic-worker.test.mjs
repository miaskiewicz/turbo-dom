import { test } from 'node:test';
import assert from 'node:assert/strict';
import { executeClassic, classicPlan, checkClassicHelper } from './npm-classic-worker.mjs';

const harness = `
let resultCallback, completionCallback;
function setup(opts) { if (!opts.output && opts.explicit_done) globalThis.configured = true; }
function add_result_callback(fn) { resultCallback = fn; }
function add_completion_callback(fn) { completionCallback = fn; }
function emit(name, status) { resultCallback({name, status, message: null}); }
function done() { completionCallback([], {status:0, message:null}); }
`;
function plan(source) {
  return { file:'synthetic', variant:'/synthetic', html:'<html><body></body></html>', resources:{},
    scripts:[{name:'harness',source:harness},{name:'helper',source:'var common = 7; let lexical = 9;'}, {name:'fixture',source}] };
}
test('classic scripts share global declarations and preserve result IDs', async () => {
  const result = await executeClassic(plan(`emit('shared binding', common === 7 && lexical === 9 && configured ? 0 : 1)`));
  assert.deepEqual(result.results, [{name:'shared binding',status:0,message:null}]);
  assert.deepEqual(result.complete, {status:0,message:null});
  assert.equal(result.classicHost.model, 'preparsed-document-output-suppressed');
});
test('top-level errors retain earlier failures as harness errors', async () => {
  const result = await executeClassic(plan(`emit('observed failure', 1); throw new Error('bad setup')`));
  assert.equal(result.outcome, 'harness-error');
  assert.equal(result.complete, null);
  assert.deepEqual(result.results, [{name:'observed failure',status:1,message:null}]);
});
test('classic plan rejects unreviewed sources and variants', () => {
  assert.throws(() => classicPlan('/private/tmp', 'other.html', '/other.html'), /unreviewed/);
  assert.throws(() => classicPlan('/private/tmp', 'dom/ranges/Range-collapse.html', '/dom/ranges/Range-collapse.html?x'), /unreviewed/);
});

test('changed classic and mutation helper bytes are rejected', () => {
  assert.throws(() => checkClassicHelper('resources/testharness.js','tampered',true), /unreviewed WPT harness/);
  assert.throws(() => checkClassicHelper('resources/testharnessreport.js','tampered',true), /unreviewed WPT harness/);
  assert.throws(() => checkClassicHelper('dom/common.js','tampered',true), /unreviewed classic helper/);
  assert.throws(() => checkClassicHelper('dom/ranges/Range-mutations.js','tampered',true), /unreviewed mutation helper/);
  assert.throws(() => checkClassicHelper('dom/ranges/Range-mutations.js','tampered',false), /unreviewed mutation helper/);
});
test('script timeout preserves already observed failures', async () => {
  const result = await executeClassic(plan(`emit('before timeout', 1); while (true) {}`), undefined, 10);
  assert.equal(result.outcome,'timeout');
  assert.equal(result.complete,null);
  assert.deepEqual(result.results,[{name:'before timeout',status:1,message:null}]);
});

test('mutation routes retain their reviewed host status', async () => {
  const { CASES } = await import('./cohorts/range-classic.mjs');
  for (const name of ['appendData','deleteData','insertData','replaceData']) {
    const path = `dom/ranges/Range-mutations-${name}.html`;
    const row = CASES.find(entry => entry.path === path);
    assert.deepEqual(row.support, {npm:'reviewed',browserEnv:['appendData','deleteData','insertData'].includes(name)?'reviewed':'unreviewed',chrome:'reviewed'});
  }
});
test('classic reset clears timers after success and top-level failure',async()=>{
  const {createEnvironment}=await import('./npm-conformance-runtime.mjs');
  for(const tail of ['',"throw new Error('stop')"]){
    let marker;
    await executeClassic(plan(`setTimeout(()=>document.__marker.push('late'),20);setInterval(()=>document.__marker.push('interval'),20);${tail}`),html=>{
      const env=createEnvironment(html);marker=[];env.document.__marker=marker;return env;
    });
    await new Promise(resolve=>setTimeout(resolve,35));assert.deepEqual(marker,[]);
  }
});
