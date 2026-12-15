import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync,mkdtempSync,mkdirSync,writeFileSync,rmSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {tmpdir} from 'node:os';
import {fileURLToPath} from 'node:url';
import {executeGenerated} from './nodes-generated-worker.mjs';
import {runWorker} from './worker-process.mjs';

const root=process.env.WPT_TEST_ROOT??process.env.WPT_ROOT;
const worker=fileURLToPath(new URL('./nodes-generated-worker.mjs',import.meta.url));
function resources(folder,names){return Object.fromEntries(names.map(name=>[name,createHash('sha256').update(readFileSync(join(folder,name))).digest('hex')]))}

test('pinned generated XML CLI exits after completed report without watchdog tail',{skip:!root},async()=>{
  const file='dom/nodes/ParentNode-querySelector-xml-capitalization.window.js';
  const expected=resources(root,[file,'resources/testharness.js','resources/testharnessreport.js']);
  const run=await runWorker(worker,[root,file,'/'+file.replace(/\.js$/,'.html'),JSON.stringify(expected)],{timeout:3000});
  assert.equal(run.error,undefined,run.stderr);
  assert.equal(run.status,0,run.stderr);
  const result=JSON.parse(run.stdout);
  assert.equal(result.complete.status,0);
  assert.equal(result.results.length,3);
  assert.ok(result.results.every(row=>[0,1].includes(row.status)));
});

test('pinned async AbortSignal fixture still completes its real timers',{skip:!root},async()=>{
  const file='dom/abort/timeout.any.js';
  const expected=resources(root,[file,'resources/testharness.js','resources/testharnessreport.js']);
  const run=await runWorker(worker,[root,file,'/'+file.replace(/\.js$/,'.html'),JSON.stringify(expected)],{timeout:3000});
  assert.equal(run.error,undefined,run.stderr);assert.equal(run.status,0,run.stderr);
  const result=JSON.parse(run.stdout);
  assert.equal(result.complete.status,0);
  assert.deepEqual(result.results.map(row=>row.status),[0,0,0]);
});

test('pinned pending harness retains its real timeout until completion',{skip:!root},async()=>{
  const harness=readFileSync(join(root,'resources/testharness.js'),'utf8');
  const result=await executeGenerated({file:'dom/abort/timeout.any.js',harness,source:"setup({timeout_multiplier:0.002});test(()=>assert_true(false),'observed failure');async_test(()=>{},'pending');",scripts:[],resources:{}},undefined,{timeoutMs:1000});
  assert.equal(result.complete.status,2);
  assert.deepEqual(result.results.map(({name,status})=>[name,status]),[['observed failure',1]]);
});

test('fixture callback error after WPT completion remains visible to CLI',{skip:!root},async()=>{
  const folder=mkdtempSync(join(tmpdir(),'generated-late-callback-'));
  try{
    const file='dom/nodes/NodeList-live-mutations.window.js';
    const source="test(()=>assert_true(true),'completed');setTimeout(()=>{throw Error('late fixture callback')},30);";
    for(const name of ['resources/testharness.js','resources/testharnessreport.js']){mkdirSync(dirname(join(folder,name)),{recursive:true});writeFileSync(join(folder,name),readFileSync(join(root,name)))}
    mkdirSync(dirname(join(folder,file)),{recursive:true});writeFileSync(join(folder,file),source);
    const expected=resources(folder,[file,'resources/testharness.js','resources/testharnessreport.js']);
    const run=await runWorker(worker,[folder,file,'/'+file.replace(/\.js$/,'.html'),JSON.stringify(expected)],{timeout:3000});
    assert.equal(run.error,undefined);
    assert.notEqual(run.status,0,'late fixture error was swallowed');
    assert.match(run.stderr,/late fixture callback/);
    const result=JSON.parse(run.stdout);
    assert.equal(result.complete.status,0);
    assert.deepEqual(result.results.map(row=>row.status),[0]);
  }finally{rmSync(folder,{recursive:true,force:true})}
});


test('fixture initialization error cancels only pinned harness watchdog',{skip:!root},async()=>{
  const folder=mkdtempSync(join(tmpdir(),'generated-throwing-fixture-'));
  try{
    const file='dom/nodes/NodeList-live-mutations.window.js';
    for(const name of ['resources/testharness.js','resources/testharnessreport.js']){mkdirSync(dirname(join(folder,name)),{recursive:true});writeFileSync(join(folder,name),readFileSync(join(root,name)))}
    mkdirSync(dirname(join(folder,file)),{recursive:true});
    for(const lateCallback of [false,true]){
      writeFileSync(join(folder,file),(lateCallback?"setTimeout(()=>{throw Error('late fixture error')},30);":"")+"throw Error('fixture initialization failed');");
      const expected=resources(folder,[file,'resources/testharness.js','resources/testharnessreport.js']);
      const run=await runWorker(worker,[folder,file,'/'+file.replace(/\.js$/,'.html'),JSON.stringify(expected)],{timeout:3000});
      assert.equal(run.error,undefined,run.stderr);
      assert.notEqual(run.status,0);
      assert.match(run.stderr,/fixture initialization failed/);
      assert.equal(run.stdout,'');
      if(lateCallback)assert.match(run.stderr,/late fixture error/);
      else assert.equal(run.status,2);
    }
  }finally{rmSync(folder,{recursive:true,force:true})}
});
