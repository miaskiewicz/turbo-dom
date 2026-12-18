import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,realpathSync,mkdtempSync,writeFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {spawnSync,execFileSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {preflightResource} from './battery-run.mjs';
import {NPM_OBSERVER_ASYNC,validObserverEvidence} from './observer-npm-evidence.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {validObserverExecution} from './observer-execution-proof.mjs';
const root=process.env.WPT_TEST_ROOT,sha=value=>createHash('sha256').update(value).digest('hex');
const first=JSON.parse(readFileSync(new URL('./fixtures/observer-execution-control.json',import.meta.url)));
test('only actual execution context receipts satisfy observer evidence',()=>{
  const proof=first[0].windowHost.observerExecution;assert.equal(validObserverExecution(proof),true);
  assert.equal(validObserverEvidence(first[0].windowHost),true);
  const foreign=structuredClone(first[0]);foreign.authoredHost={model:'foreign'};assert.equal(validWindowHost('npm',foreign),false);
  for(const key of Object.keys(proof)){const bad=structuredClone(proof);delete bad[key];assert.equal(validObserverExecution(bad),false,key);}
  for(const mutate of [p=>p.order.reverse(),p=>p.callbackCount=0,p=>p.assertion.status=0,p=>p.context='fresh-window']){const bad=structuredClone(proof);mutate(bad);assert.equal(validObserverExecution(bad),false);}
  assert.equal(validObserverEvidence({microtasks:'node-shared-promise-queue',observerAssertion:'callback-assertion-v2'}),false);
});
test('all three original WPT arrays survive and actual-context faults reject',{skip:!root,timeout:30000},()=>{
  const dir=mkdtempSync(join(tmpdir(),'observer-execution-'));
  try{
    const baseline=join(dir,'baseline.mjs'),old=execFileSync('git',['show','be6e83673:harness/dom-wpt/nodes-generated-worker.mjs'],{encoding:'utf8'});
    // Relocate controller imports only; WPT resources remain unchanged.
    writeFileSync(baseline,old.replace(/from '(\.\.?\/[^']+)'/g,(_,name)=>'from '+JSON.stringify(new URL(name,new URL('./nodes-generated-worker.mjs',import.meta.url)).href)).replace("new URL('./cohorts', import.meta.url)",JSON.stringify(new URL('./cohorts',import.meta.url).href)));
    const worker=new URL('./nodes-generated-worker.mjs',import.meta.url).pathname;
    for(const file of NPM_OBSERVER_ASYNC){
      const variant='/'+file.replace(/\.js$/,'.html'),preflight=preflightResource(root,{source:file,url:variant,type:'testharness'},'npm',new Set());assert.equal(preflight.status,'ready',preflight.reason);
      const args=[root,file,variant,JSON.stringify(preflight.resources)],run=(path,preload)=>{
        const child=spawnSync(process.execPath,[...(preload?['--import',preload]:[]),realpathSync(path),...args],{encoding:'utf8',timeout:12000,maxBuffer:16000000});assert.equal(child.status,0,child.stderr);return JSON.parse(child.stdout);
      };
      const original=run(baseline),actual=run(worker);assert.deepEqual(actual.results,original.results,file);assert.deepEqual(actual.complete,original.complete,file);
      assert.equal(validObserverEvidence(actual.windowHost),true,file);assert.equal(actual.results.some(row=>row.name==='__npm_observer_execution__'),false);
      console.log('observer-original-control '+JSON.stringify({file,rows:actual.results.length,failures:actual.results.filter(row=>row.status===1).length,resultSha256:sha(JSON.stringify([actual.results,actual.complete])),baselineSha256:sha(JSON.stringify([original.results,original.complete]))}));
      for(const [name,patch] of [
        ['drop-observer',`ctx.MutationObserver.prototype.observe=function(){}`],
        ['drop-queue',`ctx.queueMicrotask=ctx.document.defaultView.queueMicrotask=()=>{}`],
        ['timer-queue',`ctx.queueMicrotask=ctx.document.defaultView.queueMicrotask=callback=>setTimeout(callback,0)`],
        ['swallow-assertion',`ctx.assert_unreached=()=>{}`],
        ['promise-alias',`ctx.Promise=Promise`],
        ['array-alias',`ctx.Array=Array`],
        ['synchronous-timer',`ctx.setTimeout=callback=>{callback();return 0}`],
      ]){
        const preload=join(dir,name+'.mjs');writeFileSync(preload,`import vm from 'node:vm';const run=vm.runInContext;vm.runInContext=function(source,ctx,options){if(options?.filename==='observer-execution-proof.js'){${patch}}return Reflect.apply(run,this,arguments)}`);
        const result=run(worker,preload);assert.equal(result.outcome,'unsupported',name);assert.match(result.reason,/actual observer execution proof failed/,name);assert.equal(result.results.length,0,name);
      }
    }
  }finally{rmSync(dir,{recursive:true,force:true});}
});
