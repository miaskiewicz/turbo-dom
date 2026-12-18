import {nativeAssertionHarness,nativeAssertionFactory,nativeAssertionReceiptSource,nativeAssertionData} from './native-assertion-delivery.mjs';
import { heldListener } from './listener-held.mjs';
import { HISTORICAL_PROOF_MODEL, HISTORICAL_PROOF_SCRIPT, consumeHistoricalProof } from './historical-mutation-proof.mjs';
import { ABORT_PROOF_SOURCES, ABORT_PROOF_MODEL, ABORT_PROOF_SCRIPT, consumeAbortProof, validAbortProofResources } from './abort-listener-proof.mjs';
import { snapshotResources } from './resource-snapshot.mjs';
// Bounded virtual-timer adapter for exact, reviewed generated Window tests.
// This models ordered timer tasks and microtask checkpoints, not wall-clock time,
// networking, frames, navigation, or rendering. Same-realm timer throws dispatch
// error events; such runs remain diagnostic and never enter totals.
import { mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { assertSynchronousSource, generatedWindow, UnsupportedGeneratedTest } from './generated-window.mjs';
import { chromeAsyncNode, validChromeAsyncHelper } from './chrome-async-nodes.mjs';

export function makeAsyncProbe(scripts, {output = true, scriptCheckpoints = false, abortSentinel = false, historicalSentinel = false, deferRootLoad = false} = {}) {
  const guardedHarness=nativeAssertionHarness(scripts[0]),assertionFactory=nativeAssertionFactory(scripts);
  return `(async()=>{
    const queue=[]; let now=0, nextId=0;
    globalThis.setTimeout=(fn,delay=0,...args)=>{
      if(typeof fn!=='function')throw new TypeError('timer callback must be callable');
      const n=Number(delay), ms=Number.isFinite(n)?Math.max(0,n):0, id=++nextId;
      queue.push({id,due:now+ms,fn,args}); return id;
    };
    globalThis.clearTimeout=id=>{const index=queue.findIndex(task=>task.id===id);if(index>=0)queue.splice(index,1)};
    globalThis.__wptTakeTask=()=>{
      if(!queue.length)return null;
      queue.sort((a,b)=>a.due-b.due||a.id-b.id);
      if(queue[0].due>5000)return null;
      const task=queue.shift();now=task.due;
      return [()=>Reflect.apply(task.fn,globalThis,task.args),task.fn];
    };
    globalThis.__wptResults=[];globalThis.__wptComplete=null;
    let completed; const completion=new Promise(resolve=>{completed=resolve});
    const scripts=${JSON.stringify(scripts)};
    const __domWptAssertionFactory=${guardedHarness===null?'null':assertionFactory.source};
    const __nativeAssertionStringify=JSON.stringify,__nativeAssertionSetPrototypeOf=Object.setPrototypeOf;
    let __nativeAssertionMeasure;
    const partial=[];Object.setPrototypeOf(partial,null);
    const safeStringify=JSON.stringify,safeCreate=Object.create,safeApply=Reflect.apply,safeSetPrototypeOf=Object.setPrototypeOf;
    const partialFailure=reason=>{
      const report=safeCreate(null),empty=[];safeSetPrototypeOf(empty,null);
      report.outcome='harness-error';report.reason=reason;
      report.results=empty;report.partialResults=partial;report.complete=null;
      return safeStringify(report);
    };
    const registerSnapshot=globalThis.__wptRegisterSnapshot;
    if(typeof registerSnapshot==='function') {
      registerSnapshot(()=>safeStringify(partial));
      if(!delete globalThis.__wptRegisterSnapshot) throw new Error('snapshot registration not removed');
    }
    for(let i=0;i<scripts.length;i++){
      try {
        if (${scriptCheckpoints} && i > 0) await new Promise(resolve=>setTimeout(resolve,0));
        if(i===0&&__domWptAssertionFactory){
      __domWptAssertionFactory.beforeHarness();
      ${guardedHarness??''}
      __nativeAssertionMeasure=__domWptAssertionFactory.bind();
    }else{(0,eval)(scripts[i]);}
      } catch(error) {
        if(i===0&&__domWptAssertionFactory) return __nativeAssertionStringify({outcome:'harness-error',reason:'native assertion helper startup unverified',results:[],complete:null});
        return partialFailure('virtual script failed');
      }
      if(i===0){
        setup({explicit_done:true,output:${output}});
        add_result_callback(t=>{const target=__wptResults,push=target.push,name=t.name,status=t.status,message=t.message,row=safeCreate(null);row.name=typeof name==='string'?name:null;row.status=typeof status==='number'?status:null;row.message=typeof message==='string'?message:null;safeApply(push,target,[{name,status,message}]);partial[partial.length]=row});
        add_completion_callback((_,s)=>{__wptComplete={status:s.status,message:s.message};completed()});
        if (${historicalSentinel}) {
          const before=__wptResults.length;
          (0,eval)(${JSON.stringify(HISTORICAL_PROOF_SCRIPT)});
          if (!(${consumeHistoricalProof.toString()})(__wptResults,before)) throw new Error('historical event delivery proof failed');
        }
        if (${abortSentinel}) {
          const before=__wptResults.length;
          (0,eval)(${JSON.stringify(ABORT_PROOF_SCRIPT)});
          if (!(${consumeAbortProof.toString()})(__wptResults,before)) throw new Error('abort listener assertion proof failed');
        }
        partial.length=0; // Internal proof rows are not fixture results.
      }
    }
    try {
      if(${deferRootLoad}){await Promise.resolve();await new Promise(resolve=>setTimeout(()=>{done();dispatchEvent(new Event('load'));resolve()},0));}
      else {done();dispatchEvent(new Event('load'));}
      await completion;
      return __nativeAssertionStringify(__nativeAssertionSetPrototypeOf({results:__wptResults,complete:__wptComplete,${guardedHarness===null?'':'assertionHost:'+nativeAssertionReceiptSource(scripts[0],'',assertionFactory.captureSha256)+','}...(${abortSentinel} ? {windowHost:{model:'abort-listener-sentinel',abortSentinel:${JSON.stringify(ABORT_PROOF_MODEL)}}} : {}),...(${historicalSentinel} ? {windowHost:{model:'historical-mutation-sentinel',historicalMutationProof:${JSON.stringify(HISTORICAL_PROOF_MODEL)}}} : {})},null));
    } catch(error) {
      return partialFailure('virtual completion failed');
    }
  })()`;
}

function cli([rootArg, file, variant, executable, expectedArg]) {
  if (!rootArg || !file || !variant || !executable) throw new Error('usage: browser-env-async.mjs WPT_ROOT SOURCE VARIANT_URL ASYNC_PROBE');
  if (heldListener('browserEnv',file)) { process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:'listener delivery unverified',results:[],complete:null})); return; }
  let snapshot;
  try { snapshot = snapshotResources(rootArg, file, JSON.parse(expectedArg)); }
  catch (error) {
    process.stdout.write(JSON.stringify({file,variant,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,observedResources:error.observedResources ?? {},resources:error.observedResources ?? {},results:[],complete:null}));
    return;
  }
  const {frozen,observed} = snapshot;
  if (ABORT_PROOF_SOURCES.includes(file) && !validAbortProofResources(file,variant,frozen)) { process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:'unreviewed abort proof resources',resources:observed,results:[],complete:null})); return; }
  const sourceBytes = frozen.get('/'+file);
  const source = sourceBytes.toString('utf8');
  let plan;
  try {
    plan = generatedWindow(file, variant, source);
    if (!plan.allowAsync) throw new UnsupportedGeneratedTest('async source is not an exact reviewed blob');
  } catch (error) {
    if (!(error instanceof UnsupportedGeneratedTest)) throw error;
    process.stdout.write(JSON.stringify({ file, variant, outcome:'unsupported', reason:error.message, results:[], complete:null }));
    return;
  }
  if (JSON.stringify([...new Set(plan.resources)].sort()) !== JSON.stringify([...frozen.keys()].sort())) {
    process.stdout.write(JSON.stringify({file,variant,outcome:'harness-error',reason:'async resource closure mismatch',resourceMismatch:true,observedResources:observed,resources:observed,results:[],complete:null}));
    return;
  }
  const resourceBytes = frozen;
  if (chromeAsyncNode(file, variant, source) && plan.resources.some(resource => resource !== `/${file}` && !validChromeAsyncHelper(resource, resourceBytes.get(resource)))) {
    process.stdout.write(JSON.stringify({file, variant, outcome:'unsupported', reason:'reviewed observer async helper changed', results:[], complete:null})); return;
  }
  for (const resource of plan.resources.slice(2, -1)) {
    try { assertSynchronousSource(resourceBytes.get(resource).toString('utf8')); }
    catch (error) { process.stdout.write(JSON.stringify({file, variant, outcome:'unsupported', reason:error.message, results:[], complete:null})); return; }
  }
  const scripts = [resourceBytes.get('/resources/testharness.js').toString('utf8'), ...plan.resources.slice(2).map(item=>resourceBytes.get(item).toString('utf8'))];
  const resources = observed;
  const dir = mkdtempSync(join(tmpdir(), 'turbo-dom-wpt-async-'));
  try {
    const probe = join(dir, 'probe.js');
    writeFileSync(probe, makeAsyncProbe(scripts,{abortSentinel:ABORT_PROOF_SOURCES.includes(file)}));
    const run = spawnSync(executable, [probe], {encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
    if (run.error?.code === 'ETIMEDOUT') { process.stdout.write(JSON.stringify({file, variant, outcome:'timeout', reason:'native async probe timed out', resources, results:[], complete:null})); return; }
    if (run.error || run.status !== 0) throw new Error(run.error?.message || run.stderr || `exit ${run.status}`);
    const data = nativeAssertionData(JSON.parse(run.stdout));
    process.stdout.write(JSON.stringify({file, variant, host:run.stderr.trim(), clock:'virtual', resources, ...data}));
  } finally { rmSync(dir, {recursive:true,force:true}); }
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
