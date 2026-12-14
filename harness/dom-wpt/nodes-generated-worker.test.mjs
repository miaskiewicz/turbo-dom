import { test } from 'node:test';
import { createHash } from 'node:crypto';
import assert from 'node:assert/strict';
import { existsSync, mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { executeGenerated, generatedPlan, validateGeneratedUrl } from './nodes-generated-worker.mjs';

const path = 'dom/nodes/NodeList-live-mutations.window.js';
const url = '/dom/nodes/NodeList-live-mutations.window.html';
const harness = `
let onResult, onComplete;
function setup() {}
function add_result_callback(fn) { onResult = fn; }
function add_completion_callback(fn) { onComplete = fn; }
function test(fn, name) { try { fn(); onResult({name, status: 0}); }
  catch (e) { onResult({name, status: 1, message: e.message}); } }
function async_test() {}
function done() { onComplete([], {status: 0}); }
`;
function pinnedPlan(root) {
  const files = [path,'resources/testharness.js'];
  if (existsSync(join(root,'dom/nodes/helper.js'))) files.push('dom/nodes/helper.js');
  const expected=Object.fromEntries(files.map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]));
  return generatedPlan(root,path,url,expected);
}
function fakeEnv() {
  class Event { constructor(type) { this.type = type; } }
  return { globalKeys: ['Event'], window: { Event, dispatchEvent() {} }, reset() {} };
}
function fixture(source, fn) {
  const root = mkdtempSync(join(tmpdir(), 'dom-nodes-generated-'));
  try {
    mkdirSync(join(root, 'resources'));
    mkdirSync(join(root, 'dom', 'nodes'), { recursive: true });
    writeFileSync(join(root, 'resources', 'testharness.js'), harness);
    writeFileSync(join(root, path), source);
    return fn(root);
  } catch (error) { rmSync(root, { recursive: true, force: true }); throw error; }
}

test('generated adapter runs helpers before the synchronous test', async () => {
  let root;
  try {
    root = fixture('// META: script=helper.js\ntest(() => { if (helper !== 42) throw Error("order"); }, "runs");', x => x);
    writeFileSync(join(root, 'dom/nodes/helper.js'), 'var helper = 42;');
    const result = await executeGenerated(pinnedPlan(root), fakeEnv);
    assert.deepEqual(result.results.map(({name, status}) => [name, status]), [['runs', 0]]);
    assert.equal(result.complete.status, 0);
  } finally { if (root) rmSync(root, { recursive: true, force: true }); }
});

test('generated adapter rejects unsupported variants, URLs and globals', () => {
  assert.doesNotThrow(() => validateGeneratedUrl('dom/a.any.js', '/dom/a.any.html'));
  assert.throws(() => validateGeneratedUrl('dom/a.any.js', '/dom/a.any.html?x=1'));
  assert.throws(() => validateGeneratedUrl('dom/a.any.js', '/dom/b.any.html'));
  const root = fixture('// META: global=worker\n', x => x);
  try {
    assert.throws(() => pinnedPlan(root), /window global/);
    writeFileSync(join(root, path), '// META: variant=?x=1\n');
    assert.throws(() => pinnedPlan(root), /unsupported META variant/);
    writeFileSync(join(root, path), '// META: script=https://example.com/a.js\n');
    assert.throws(() => pinnedPlan(root), /unsupported META script/);
  } finally { rmSync(root, { recursive: true, force: true }); }
});

test('async tests are unsupported, never DOM failures', async () => {
  const root = fixture('test(() => async_test(), "async");', x => x);
  try {
    await assert.rejects(executeGenerated(pinnedPlan(root), fakeEnv), /async WPT unsupported/);
  } finally { rmSync(root, { recursive: true, force: true }); }
});

test('host abort route rejects a mismatched constructor provider', async () => {
  const { executeGenerated } = await import('./nodes-generated-worker.mjs');
  const { HOST_ABORT_SOURCE } = await import('./cohorts/npm-window-events.mjs');
  await assert.rejects(executeGenerated({file:HOST_ABORT_SOURCE}, () => ({window:{},reset(){}})), /host abort provider unavailable/);
});

test('host abort route rejects altered source even with matching preflight hashes', () => {
  const root=mkdtempSync(join(tmpdir(),'wpt-host-abort-'));
  try {
    mkdirSync(join(root,'dom/abort'),{recursive:true});
    mkdirSync(join(root,'resources'),{recursive:true});
    const source='dom/abort/event.any.js',files={[source]:'tampered','resources/testharness.js':'harness','resources/testharnessreport.js':'report'};
    for (const [name,text] of Object.entries(files)) writeFileSync(join(root,name),text);
    const expected=Object.fromEntries(Object.entries(files).map(([name,text])=>[name,createHash('sha256').update(text).digest('hex')]));
    assert.throws(()=>generatedPlan(root,source,'/dom/abort/event.any.html',expected),/unreviewed host abort source/);
  } finally {rmSync(root,{recursive:true,force:true})}
});


test('touch fixture rejects altered source even with matching preflight hashes', async () => {
  const {TOUCH_SOURCE}=await import('./cohorts/npm-window-events.mjs');
  const root=mkdtempSync(join(tmpdir(),'wpt-touch-pin-'));
  try {
    mkdirSync(join(root,'dom/nodes'),{recursive:true}); mkdirSync(join(root,'resources'),{recursive:true});
    const files={[TOUCH_SOURCE]:'tampered','resources/testharness.js':'harness','resources/testharnessreport.js':'report'};
    for (const [name,text] of Object.entries(files)) writeFileSync(join(root,name),text);
    const expected=Object.fromEntries(Object.entries(files).map(([name,text])=>[name,createHash('sha256').update(text).digest('hex')]));
    assert.throws(()=>generatedPlan(root,TOUCH_SOURCE,'/dom/nodes/Document-createEvent-touchevent.window.html',expected),/unreviewed touch feature source/);
  } finally { rmSync(root,{recursive:true,force:true}); }
});

test('touch fixture records the observed feature branch', async () => {
  const {TOUCH_SOURCE}=await import('./cohorts/npm-window-events.mjs');
  for (const present of [true,false]) {
    const env=fakeEnv(); env.document=present ? {ontouchstart:null} : {};
    const result=await executeGenerated({file:TOUCH_SOURCE,harness,source:'test(()=>{}, "one");',scripts:[],resources:{}},()=>env);
    assert.equal(result.windowHost.touchFeature,present);
    assert.deepEqual(result.results.map(row=>row.name),['one']);
  }
});
