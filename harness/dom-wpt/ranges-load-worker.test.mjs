import { test } from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import { makeRangeProbe, RANGE_LOAD_CASES } from './ranges-load-worker.mjs';

const fakeHarness = `
  let result, completion, finished=false;
  globalThis.setup = () => {};
  globalThis.add_result_callback = fn => { result=fn; };
  globalThis.add_completion_callback = fn => { completion=fn; };
  globalThis.done = () => { if(!finished){finished=true;completion([],{status:0})} };
  const listeners={};
  globalThis.addEventListener=(type,fn)=>{(listeners[type]??=[]).push(fn)};
  globalThis.Event=class {constructor(type){this.type=type}};
  globalThis.ErrorEvent=class extends Event {constructor(type,init){super(type);Object.assign(this,init)}};
  globalThis.dispatchEvent=e=>{if(e.type==='error'){finished=true;completion([],{status:1,message:e.message})} else for(const fn of listeners[e.type]??[])fn(e)};
  globalThis.test=(fn,name)=>{try{fn();result({name,status:0})}catch(e){result({name,status:1,message:String(e)})}};
`;

test('load callbacks register before testharness completes', async () => {
  const source = `addEventListener('load',()=>{test(()=>{},'on load');test(()=>{throw Error('bad')},'fail')});`;
  const result = JSON.parse(await vm.runInNewContext(makeRangeProbe([fakeHarness, source]), {}));
  assert.deepEqual(result.results.map(row => [row.name, row.status]), [['on load',0],['fail',1]]);
  assert.equal(result.complete.status, 0);
});

test('uncaught script errors are harness errors, not passes', async () => {
  const result = JSON.parse(await vm.runInNewContext(makeRangeProbe([fakeHarness, 'throw Error("boom")']), {}));
  assert.equal(result.complete.status, 1);
  assert.equal(result.results.length, 0);
});

test('only the reviewed Range fixtures are admitted', () => {
  assert.equal(RANGE_LOAD_CASES.length, 10);
  assert.ok(RANGE_LOAD_CASES.includes('dom/ranges/Range-intersectsNode-2.html'));
  assert.ok(!RANGE_LOAD_CASES.includes('dom/ranges/Range-collapse.html'));
});

test('range worker passes fixture and scripts to the document probe', async () => {
  const { chmodSync, mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } = await import('node:fs');
  const { tmpdir } = await import('node:os');
  const { join } = await import('node:path');
  const { spawnSync } = await import('node:child_process');
  const { fileURLToPath } = await import('node:url');
  const root = mkdtempSync(join(tmpdir(), 'wpt-range-load-'));
  try {
    mkdirSync(join(root, 'resources'));
    mkdirSync(join(root, 'dom/ranges'), { recursive: true });
    writeFileSync(join(root, 'resources/testharness.js'), 'function harnessMarker() {}');
    const path = RANGE_LOAD_CASES[0];
    writeFileSync(join(root, path), '<script src="/resources/testharness.js"></script><div id="fixture"></div><script>addEventListener("load",()=>{})</script>');
    const probe = join(root, 'probe');
    writeFileSync(probe, `#!/usr/bin/env node\nconst fs=require('node:fs');const js=fs.readFileSync(process.argv[2],'utf8'),html=fs.readFileSync(process.argv[3],'utf8');if(!js.includes('harnessMarker')||!html.includes('id="fixture"'))process.exit(2);process.stdout.write(JSON.stringify({results:[{name:'fixture',status:0}],complete:{status:0}}));`);
    chmodSync(probe, 0o755);
    const worker = fileURLToPath(new URL('./ranges-load-worker.mjs', import.meta.url));
    const {createHash}=await import('node:crypto');
    const expected=()=>JSON.stringify(Object.fromEntries([path,'resources/testharness.js'].map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')])));
    const run = spawnSync(process.execPath, [worker, root, path, probe, expected()], {encoding:'utf8'});
    assert.equal(run.status, 0, run.stderr);
    assert.equal(JSON.parse(run.stdout).results[0].name, 'fixture');
    writeFileSync(join(root, path), '<script src="/resources/testharness.js"></script><script>promise_test(async()=>{})</script>');
    const rejected = spawnSync(process.execPath, [worker, root, path, probe, expected()], {encoding:'utf8'});
    assert.equal(rejected.status, 0, rejected.stderr);
    assert.equal(JSON.parse(rejected.stdout).outcome, 'unsupported');
  } finally { rmSync(root, { recursive: true, force: true }); }
});
