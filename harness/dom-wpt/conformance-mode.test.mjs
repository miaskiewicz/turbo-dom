import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,writeFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {spawnSync} from 'node:child_process';
import {runWorker} from './worker-process.mjs';
import {CONFORMANCE_ENV,conformanceMode,validModeEvidence} from './conformance-mode.mjs';

const wrapper = new URL('./npm-conformance-runtime.mjs',import.meta.url).href;
const runtime = new URL('../../src/runtime/index.mjs',import.meta.url).href;
test('mode transport defaults to Chrome and rejects unknown policy',()=>{
  assert.equal(conformanceMode(),'chrome-158');
  for (const mode of ['chrome-158','spec']) assert.equal(conformanceMode(mode),mode);
  for (const mode of [null,'','chrome','SPEC',1,{}]) assert.throws(()=>conformanceMode(mode),/conformance/);
});
test('parallel workers select actual policy with no environment or runtime default leak',async()=>{
  const dir=mkdtempSync(join(tmpdir(),'wpt-mode-'));
  const original=process.env[CONFORMANCE_ENV];
  try {
    const script=join(dir,'mode.mjs');
    writeFileSync(script,`import assert from 'node:assert/strict';
      import {createEnvironment} from ${JSON.stringify(wrapper)};
      import {createEnvironment as raw} from ${JSON.stringify(runtime)};
      const mode=process.env.${CONFORMANCE_ENV};
      const html='<body><i name=x></i><b id=x></b>';
      const first=createEnvironment(html);
      assert.equal(first.document.body.children.namedItem('x').tagName,mode==='spec'?'I':'B');
      process.env.${CONFORMANCE_ENV}=mode==='spec'?'chrome-158':'spec';
      const other=createEnvironment(html);
      assert.equal(other.document.body.children.namedItem('x').tagName,mode==='spec'?'B':'I');
      assert.equal(first.document.body.children.namedItem('x').tagName,mode==='spec'?'I':'B');
      assert.equal(raw(html).document.body.children.namedItem('x').tagName,'B');
      assert.throws(()=>createEnvironment(html,{domConformance:mode}),/mismatch/);
      console.log(JSON.stringify({mode}));`);
    const runs=await Promise.all(['spec','chrome-158'].map(mode=>runWorker(script,[],{timeout:10000,env:{[CONFORMANCE_ENV]:mode}})));
    for(const [i,mode] of ['spec','chrome-158'].entries()) {
      assert.equal(runs[i].status,0,runs[i].stderr);
      assert.equal(JSON.parse(runs[i].stdout).mode,mode);
      const controls=runs[i].execution.trace.filter(row=>row.stage==='dom-conformance');
      assert.deepEqual(controls.map(row=>row.mode),[mode,mode==='spec'?'chrome-158':'spec']);
      assert.equal(validModeEvidence(runs[i].execution,'npm',mode),false,'mixed mode worker cannot attest a battery row');
    }
    assert.equal(process.env[CONFORMANCE_ENV],original);
  } finally {rmSync(dir,{recursive:true,force:true});}
});
test('mode attestation rejects missing, wrong, or forged-control evidence',()=>{
  const row={stage:'dom-conformance',engine:'npm',mode:'spec',control:'pi-replacement-character',accepted:true};
  assert.equal(validModeEvidence({trace:[row]},'npm','spec'),true);
  for (const trace of [[],[{...row,mode:'chrome-158'}],[{...row,accepted:false}],[{...row,control:'label-only'}],[row,{...row,accepted:false}]]) assert.equal(validModeEvidence({trace},'npm','spec'),false);
});
const probe=process.env.WPT_MODE_PARITY_PROBE;
test('native probe selects and proves actual binding policy',{skip:!probe},()=>{
  const dir=mkdtempSync(join(tmpdir(),'wpt-native-mode-'));
  try {
    const path=join(dir,'probe.js');
    writeFileSync(path,`(async()=>JSON.stringify({collection:(()=>{const d=document.implementation.createHTMLDocument();d.body.innerHTML='<i name=x></i><b id=x></b>';return d.body.children.namedItem('x').tagName})()}))()`);
    for(const mode of ['spec','chrome-158']) {
      const run=spawnSync(probe,[path],{encoding:'utf8',env:{...process.env,[CONFORMANCE_ENV]:mode},timeout:10000});
      assert.equal(run.status,0,run.stderr);
      assert.equal(JSON.parse(run.stdout).collection,mode==='spec'?'I':'B');
      const evidence=run.stderr.split('\n').find(row=>row.startsWith('turbo-dom-wpt-conformance:'));
      assert.ok(evidence);
      const control=JSON.parse(evidence.slice('turbo-dom-wpt-conformance:'.length));
      assert.equal(validModeEvidence({trace:[{stage:'dom-conformance',...control}]},'browserEnv',mode),true);
    }
    const invalid=spawnSync(probe,[path],{encoding:'utf8',env:{...process.env,[CONFORMANCE_ENV]:'invalid'},timeout:10000});
    assert.notEqual(invalid.status,0);assert.equal(invalid.stdout,'');
  } finally {rmSync(dir,{recursive:true,force:true});}
});

test('battery rejects invalid or inapplicable explicit mode before WPT access',()=>{
  const runner=new URL('./battery-run.mjs',import.meta.url).pathname;
  for(const [engine,mode,message] of [['npm','invalid','dom conformance must'],['chrome','spec','applies to npm and browserEnv only']]) {
    const run=spawnSync(process.execPath,[runner,'--execute','--wpt','/missing-wpt-root','--engine',engine,'--dom-conformance',mode],{encoding:'utf8',timeout:10000});
    assert.notEqual(run.status,0);assert.ok(run.stderr.includes(message),run.stderr);assert.equal(run.stdout,'');
  }
});
