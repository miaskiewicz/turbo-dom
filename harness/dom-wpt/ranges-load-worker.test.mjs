import {CLASSIC_ASSERTION_ROWS} from './npm-classic-assertion-proof.mjs';
import {nativeLoadData} from './native-load-proof.mjs';
import {nativeLoadReceipt} from './test-support/native-load-receipt.mjs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import { makeRangeProbe, makeVerifiedRangeProbe, RANGE_LOAD_CASES } from './ranges-load-worker.mjs';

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

test('range worker rejects unpinned fixture and scripts', async () => {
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
    writeFileSync(probe, `#!/usr/bin/env node\nconst fs=require('node:fs');const js=fs.readFileSync(process.argv[2],'utf8'),html=fs.readFileSync(process.argv[3],'utf8');if(!js.includes('harnessMarker')||!html.includes('id="fixture"'))process.exit(2);process.stdout.write(JSON.stringify({results:[{name:'fixture',status:0},...${JSON.stringify(CLASSIC_ASSERTION_ROWS)}],complete:{status:0},nativeLoadProof:${JSON.stringify(nativeLoadReceipt().nativeLoadProof)}}));`);
    chmodSync(probe, 0o755);
    const worker = fileURLToPath(new URL('./ranges-load-worker.mjs', import.meta.url));
    const {createHash}=await import('node:crypto');
    const expected=()=>JSON.stringify(Object.fromEntries([path,'resources/testharness.js'].map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')])));
    const run = spawnSync(process.execPath, [worker, root, path, probe, expected()], {encoding:'utf8'});
    assert.equal(run.status, 0, run.stderr);
    assert.equal(JSON.parse(run.stdout).outcome, 'unsupported');
    writeFileSync(join(root, path), '<script src="/resources/testharness.js"></script><script>promise_test(async()=>{})</script>');
    const rejected = spawnSync(process.execPath, [worker, root, path, probe, expected()], {encoding:'utf8'});
    assert.equal(rejected.status, 0, rejected.stderr);
    assert.equal(JSON.parse(rejected.stdout).outcome, 'unsupported');
  } finally { rmSync(root, { recursive: true, force: true }); }
});

test('range load evidence is exact to source, engine and preparsed host', async () => {
  const {expectsPrecreatedLoad,validPrecreatedLoad}=await import('./cohorts/interface-objects.mjs');
  const {rangeLoadHost}=await import('./range-load-evidence.mjs');
  for(const file of RANGE_LOAD_CASES) for(const engine of ['npm','browserEnv']) {
    assert.equal(expectsPrecreatedLoad(engine,file),true);
    assert.equal(validPrecreatedLoad(engine,{file}),false);
    const host=rangeLoadHost(engine,file,engine==='browserEnv'?nativeLoadReceipt():undefined);
    assert.equal(validPrecreatedLoad(engine,{file,loadHost:host}),true);
    for(const broken of [{...host,source:RANGE_LOAD_CASES.find(x=>x!==file)},{...host,engine:'chrome'},{...host,document:'native'},{...host,model:'precreated-synthetic-load-event'}])
      assert.equal(validPrecreatedLoad(engine,{file,loadHost:broken}),false);
    assert.equal(expectsPrecreatedLoad('chrome',file),false);
  }
});

test('real load fixture cannot complete without load callbacks', {skip:!process.env.WPT_ROOT || !process.env.WPT_DOCUMENT_PROBE}, async () => {
  const {readFileSync,writeFileSync,mkdtempSync,rmSync}=await import('node:fs');
  const {join}=await import('node:path'); const {tmpdir}=await import('node:os');
  const {spawnSync}=await import('node:child_process'); const {documentScripts}=await import('./browser-env-document.mjs');
  const file='dom/ranges/Range-cloneContents-around-shadow.html',html=readFileSync(join(process.env.WPT_ROOT,file),'utf8');
  const harness=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8');
  const inline=documentScripts(html).filter(block=>!block.source).map(block=>block.inline);
  assert.equal(inline.length,1);
  const dir=mkdtempSync(join(tmpdir(),'wpt-range-no-load-'));
  try {
    const fixture=join(dir,'fixture.html'),probe=join(dir,'probe.js');writeFileSync(fixture,html);
    for(const broken of [false,true]) {
      let source=makeVerifiedRangeProbe([harness,...inline]);
      if(broken) {const needle="__loadApply(__loadDispatch,__loadGlobal,[__loadEvent]);";assert.equal(source.split(needle).length,2);source=source.replace(needle,'');}
      writeFileSync(probe,source);const run=spawnSync(process.env.WPT_DOCUMENT_PROBE,[probe,fixture],{encoding:'utf8',timeout:12000});
      assert.equal(run.status,0,run.stderr);const data=nativeLoadData(JSON.parse(run.stdout));
      if(broken) assert.equal(data.results.length,0);else assert.ok(data.results.length>0);
      if(broken) {const {checkedBatteryOutcome}=await import('./battery-run.mjs');assert.notEqual(checkedBatteryOutcome({...data,file},'browserEnv',file),'complete');}
    }
  } finally {rmSync(dir,{recursive:true,force:true});}
});

test('range workers reject refreshed-hash resource tampering', {skip:!process.env.WPT_ROOT}, async () => {
  const {readFileSync,writeFileSync,mkdtempSync,mkdirSync,rmSync}=await import('node:fs');
  const {join,dirname}=await import('node:path');const {tmpdir}=await import('node:os');
  const {spawnSync}=await import('node:child_process');const {fileURLToPath}=await import('node:url');const {createHash}=await import('node:crypto');
  const {RANGE_LOAD_HARNESS,validRangeResources}=await import('./range-load-evidence.mjs');
  const file=RANGE_LOAD_CASES[0], names=[file,...Object.keys(RANGE_LOAD_HARNESS)], root=mkdtempSync(join(tmpdir(),'wpt-range-tamper-'));
  try {
    const original=Object.fromEntries(names.map(name=>[name,readFileSync(join(process.env.WPT_ROOT,name))]));
    const write=()=>{for(const name of names){mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),original[name]);}};
    for(const tamper of names) {
      write();writeFileSync(join(root,tamper),Buffer.concat([original[tamper],Buffer.from(' ')]));
      const resources=Object.fromEntries(names.map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]));
      assert.equal(validRangeResources(file,resources),false);
      for(const [worker,args] of [['ranges-load-worker.mjs',[root,file,'/not/a/probe',JSON.stringify(resources)]],['worker.mjs',[root,file,JSON.stringify(resources)]]]) {
        const run=spawnSync(process.execPath,[fileURLToPath(new URL('./'+worker,import.meta.url)),...args],{encoding:'utf8',timeout:12000});
        assert.equal(run.status,0,run.stderr);assert.equal(JSON.parse(run.stdout).outcome,'unsupported');
      }
    }
  } finally {rmSync(root,{recursive:true,force:true});}
});

test('all range load pins match the pinned checkout and exact closure', {skip:!process.env.WPT_ROOT}, async () => {
  const {readFileSync}=await import('node:fs');const {join}=await import('node:path');const {createHash}=await import('node:crypto');
  const {RANGE_LOAD_HARNESS,validRangeResources}=await import('./range-load-evidence.mjs');
  for(const file of RANGE_LOAD_CASES) {
    const names=[file,...Object.keys(RANGE_LOAD_HARNESS)], resources=Object.fromEntries(names.map(name=>[name,createHash('sha256').update(readFileSync(join(process.env.WPT_ROOT,name))).digest('hex')]));
    assert.equal(validRangeResources(file,resources),true,file);
    assert.equal(validRangeResources(file,{...resources,'unexpected.js':'0'.repeat(64)}),false);
    delete resources['resources/testharnessreport.js'];assert.equal(validRangeResources(file,resources),false);
  }
});

test('range worker forwards pinned fixture and harness to the probe', {skip:!process.env.WPT_ROOT}, async () => {
  const {chmodSync,mkdtempSync,writeFileSync,rmSync}=await import('node:fs');const {tmpdir}=await import('node:os');const {join}=await import('node:path');const {spawnSync}=await import('node:child_process');const {fileURLToPath}=await import('node:url');
  const {RANGE_LOAD_SHA256,RANGE_LOAD_HARNESS,rangeLoadHost}=await import('./range-load-evidence.mjs');
  const file='dom/ranges/Range-cloneContents-around-shadow.html',dir=mkdtempSync(join(tmpdir(),'wpt-range-positive-'));
  try {
    const probe=join(dir,'probe');writeFileSync(probe,`#!/usr/bin/env node\nconst fs=require('node:fs'),js=fs.readFileSync(process.argv[2],'utf8'),html=fs.readFileSync(process.argv[3],'utf8');if(!js.includes('add_completion_callback')||!js.includes('Range.cloneContents()')||!js.includes("__loadApply(__loadDispatch,__loadGlobal,[__loadEvent])")||!html.includes('id="container"'))process.exit(2);process.stdout.write(JSON.stringify({results:[{name:'fixture',status:0},...${JSON.stringify(CLASSIC_ASSERTION_ROWS)}],complete:{status:0},nativeLoadProof:${JSON.stringify(nativeLoadReceipt().nativeLoadProof)}}));`);chmodSync(probe,0o755);
    const resources={...RANGE_LOAD_HARNESS,[file]:RANGE_LOAD_SHA256[file]},worker=fileURLToPath(new URL('./ranges-load-worker.mjs',import.meta.url));
    const run=spawnSync(process.execPath,[worker,process.env.WPT_ROOT,file,probe,JSON.stringify(resources)],{encoding:'utf8',timeout:12000});
    assert.equal(run.status,0,run.stderr);const data=JSON.parse(run.stdout);assert.equal(data.results[0].name,'fixture');assert.deepEqual(data.loadHost,rangeLoadHost('browserEnv',file,nativeLoadReceipt()));
  } finally {rmSync(dir,{recursive:true,force:true});}
});
