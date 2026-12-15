import { test } from 'node:test';
import assert from 'node:assert/strict';
import { nativeClassicPlan, runClassicProbe } from './ranges-classic-worker.mjs';
import { summarizeBatteryReports } from './battery-run.mjs';

const source = 'dom/ranges/tentative/OpaqueRange-unsupported-elements.html';
const root = process.env.WPT_CHECKOUT;
const probe = process.env.WPT_CLASSIC_PROBE;

test('classic script failure keeps earlier rows outside battery totals', { skip: !root || !probe }, () => {
  const plan = nativeClassicPlan(root, source);
  plan.scripts.splice(plan.scripts.length - 1, 0, `test(()=>{}, 'retained pass');test(()=>assert_true(false), 'retained failure');throw new Error('injected error');`);
  const result = runClassicProbe(plan, probe);
  assert.equal(result.outcome, 'harness-error');
  assert.match(result.reason, /^classic script \d+ failed$/);
  assert.equal(result.complete, null);
  assert.deepEqual(result.results, []);
  assert.deepEqual(result.partialResults.map(({name, status}) => ({name, status})), [
    {name: 'retained pass', status: 0},
    {name: 'retained failure', status: 1},
  ]);
  const totals = summarizeBatteryReports([{type:'testharness'}], [result], 'browserEnv');
  assert.equal(totals.harnessError, 1);
  assert.equal(totals.pass + totals.fail + totals.classicHostPass + totals.classicHostFail, 0);
});

test('classic error snapshot ignores patched public result globals', { skip: !root || !probe }, () => {
  const plan = nativeClassicPlan(root, source);
  plan.scripts.splice(plan.scripts.length - 1, 0, `test(()=>{}, 'retained pass');globalThis.__wptResults=[];JSON.stringify=()=>{throw new Error('poison')};throw new Error('injected error');`);
  const result = runClassicProbe(plan, probe);
  assert.equal(result.outcome, 'harness-error');
  assert.equal(result.complete, null);
  assert.deepEqual(result.results, []);
  assert.deepEqual(result.partialResults.map(({name, status}) => ({name, status})), [{name: 'retained pass', status: 0}]);
});

test('classic result capture reads each callback field once', { skip: !root || !probe }, () => {
  const plan = nativeClassicPlan(root, source);
  plan.scripts = [
    `let cb;globalThis.setup=()=>{};globalThis.add_result_callback=f=>cb=f;globalThis.add_completion_callback=()=>{};globalThis.emit=()=>{const counts={name:0,status:0,message:0};cb({get name(){if(++counts.name>1)throw Error('name twice');return 'once'},get status(){if(++counts.status>1)throw Error('status twice');return 0},get message(){if(++counts.message>1)throw Error('message twice');return null}})};`,
    `emit();throw new Error('injected error');`,
  ];
  const result = runClassicProbe(plan, probe);
  assert.equal(result.outcome, 'harness-error');
  assert.deepEqual(result.partialResults, [{name:'once', status:0, message:null}]);
});

test('classic result capture keeps public sink access order', { skip: !root || !probe }, () => {
  const plan = nativeClassicPlan(root, source);
  plan.scripts = [
    `let cb;globalThis.setup=()=>{};globalThis.add_result_callback=f=>cb=f;globalThis.add_completion_callback=()=>{};globalThis.emit=()=>{const order=[];const sink={get push(){order.push('push');return function(){if(order.join(',')!=='sink,push,name,status,message')throw Error('wrong order')}}};Object.defineProperty(globalThis,'__wptResults',{configurable:true,get(){order.push('sink');return sink}});cb({get name(){order.push('name');return 'first'},get status(){order.push('status');return 0},get message(){order.push('message');return null}});if(order.join(',')!=='sink,push,name,status,message')throw Error('wrong sink order');Object.defineProperty(globalThis,'__wptResults',{configurable:true,value:[],writable:true});cb({name:'second',status:0,message:null})};`,
    `emit();throw new Error('injected error');`,
  ];
  const result = runClassicProbe(plan, probe);
  assert.equal(result.outcome, 'harness-error');
  assert.deepEqual(result.partialResults, [{name:'first', status:0, message:null}, {name:'second', status:0, message:null}]);
});

test('classic error snapshot excludes a callback whose sink throws', { skip: !root || !probe }, () => {
  const plan = nativeClassicPlan(root, source);
  plan.scripts = [
    `let cb;globalThis.setup=()=>{};globalThis.add_result_callback=f=>cb=f;globalThis.add_completion_callback=()=>{};globalThis.emit=()=>{cb({name:'delivered',status:0,message:null});__wptResults={push(){throw Error('sink failed')}};cb({name:'not delivered',status:1,message:null})};`,
    `emit();`,
  ];
  const result = runClassicProbe(plan, probe);
  assert.equal(result.outcome, 'harness-error');
  assert.deepEqual(result.partialResults, [{name:'delivered',status:0,message:null}]);
});

test('classic completion errors retain only delivered diagnostic rows', { skip: !root || !probe }, () => {
  for (const [stage, inject] of [
    ['load', `globalThis.dispatchEvent=()=>{throw {get message(){throw Error('message read')}}}`],
    ['done', `globalThis.done=()=>{throw Error('done')}`],
    ['task', `setTimeout(()=>{throw Error('task')},0)`],
    ['serialization', `JSON.stringify=()=>{throw Error('serialize')}`],
  ]) {
    const plan = nativeClassicPlan(root, source);
    plan.scripts[plan.scripts.length - 1] = `test(()=>{},'before');${inject}`;
    const result = runClassicProbe(plan, probe);
    assert.equal(result.outcome, 'harness-error', stage);
    assert.equal(result.reason, 'classic completion failed', stage);
    assert.equal(result.complete, null, stage);
    assert.deepEqual(result.results, [], stage);
    assert.deepEqual(result.partialResults.map(({name,status})=>({name,status})), [{name:'before',status:0}], stage);
    const totals = summarizeBatteryReports([{type:'testharness'}], [result], 'browserEnv');
    assert.equal(totals.harnessError, 1, stage);
    assert.equal(totals.pass + totals.fail + totals.classicHostPass + totals.classicHostFail, 0, stage);
  }
});

test('classic completion timeout is not a result', { skip: !root || !probe, timeout: 20000 }, () => {
  const plan = nativeClassicPlan(root, source);
  plan.scripts[plan.scripts.length - 1] = `test(()=>{},'before');setTimeout(()=>{while(true){}},0)`;
  const result = runClassicProbe(plan, probe);
  assert.equal(result.outcome, 'timeout');
  assert.deepEqual(result.results, []);
  assert.equal(result.complete, null);
  assert.equal(result.partialResults, undefined);
});
