// A bounded virtual-task host for the exact reviewed Observable promise tests.
// This does not model wall-clock time, networking, frames or global errors.
import { createHash } from 'node:crypto';
import { readFileSync, realpathSync } from 'node:fs';
import { resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';
import { createEnvironment } from './npm-conformance-runtime.mjs';
import { generatedWindow, gitBlobHash, REVIEWED_ASYNC_BLOBS, UnsupportedGeneratedTest } from './generated-window.mjs';
import { OBSERVABLE_ASYNC_CASES } from './cohorts/observable-async-window.mjs';

export function observablePlan(rootArg, file, variant) {
  if (!OBSERVABLE_ASYNC_CASES.includes(file) || variant !== `/${file.replace(/\.js$/,'.html')}`) throw new UnsupportedGeneratedTest('unreviewed Observable Window variant');
  const root=realpathSync(rootArg);
  const read=item=>{const target=realpathSync(resolve(root,item));if(!target.startsWith(root+sep))throw new Error('resource outside WPT root');return readFileSync(target);};
  const sourceBytes=read(file), source=sourceBytes.toString('utf8');
  if (gitBlobHash(source)!==REVIEWED_ASYNC_BLOBS[file]) throw new UnsupportedGeneratedTest('Observable source differs from reviewed WPT blob');
  const wrapper=generatedWindow(file,variant,source);
  if (!wrapper.allowAsync || wrapper.resources.length!==3) throw new UnsupportedGeneratedTest('unexpected Observable helper or metadata');
  const harness=read('resources/testharness.js'), report=read('resources/testharnessreport.js');
  const hash=bytes=>createHash('sha256').update(bytes).digest('hex');
  return {file,variant,source,harness:harness.toString('utf8'),resources:{[file]:hash(sourceBytes),'resources/testharness.js':hash(harness),'resources/testharnessreport.js':hash(report)}};
}
export async function executeObservable(plan, create=createEnvironment) {
  const env=create('<!doctype html><html><head></head><body></body></html>');
  try {
    const sandbox={};for(const key of env.globalKeys) if(typeof key==='string') try{sandbox[key]=env.window[key]}catch{}
    const context=vm.createContext(sandbox);context.self=context.window=context.parent=context.top=context.globalThis=context;
    let now=0,nextId=0,budgetExceeded=false; const queue=[];
    context.setTimeout=(fn,delay=0,...args)=>{if(typeof fn!=='function')throw new TypeError('timer callback must be callable');const number=Number(delay);const due=now+(Number.isFinite(number)?Math.max(0,number):0);const id=++nextId;if(queue.length>=1000){budgetExceeded=true;return id;}queue.push({id,due,fn,args});return id;};
    context.clearTimeout=id=>{const index=queue.findIndex(task=>task.id===id);if(index>=0)queue.splice(index,1);};
    const results=[];let complete=null;
    vm.runInContext(plan.harness,context,{filename:'resources/testharness.js',timeout:5000});
    if(typeof context.setup!=='function'||typeof context.done!=='function'||typeof context.add_result_callback!=='function'||typeof context.add_completion_callback!=='function') throw new Error('invalid WPT testharness');
    context.setup({explicit_done:true,output:false});
    context.add_result_callback(t=>results.push({name:t.name,status:t.status,message:t.message}));
    context.add_completion_callback((_,s)=>{complete={status:s.status,message:s.message};});
    try {
      vm.runInContext(plan.source,context,{filename:plan.file,timeout:5000});
      context.done();env.window.dispatchEvent(new env.window.Event('load'));
    } catch {
      return {file:plan.file,variant:plan.variant,clock:'virtual',resources:plan.resources,outcome:'harness-error',reason:'source or completion setup failed',results,complete:null};
    }
    let tasks=0;
    for(let turn=0;turn<10000&&!complete;turn++){
      // A host turn lets the entire native microtask queue drain before a timer.
      await new Promise(resolve=>setImmediate(resolve));
      if(complete) break;
      queue.sort((a,b)=>a.due-b.due||a.id-b.id);
      if(queue.length&&queue[0].due<=5000){const task=queue.shift();now=task.due;if(++tasks>1000)break;try{Reflect.apply(task.fn,context,task.args)}catch{return {file:plan.file,variant:plan.variant,clock:'virtual',resources:plan.resources,outcome:'harness-error',reason:'virtual timer task threw',results,complete:null};}}
    }
    return {file:plan.file,variant:plan.variant,clock:'virtual',resources:plan.resources,results,complete:budgetExceeded?null:complete};
  } finally {env.reset?.();}
}
async function main(){
  const [root,file,variant]=process.argv.slice(2);if(!root||!file||!variant)throw new Error('usage: observable-async-npm WPT_ROOT SOURCE VARIANT');
  try{process.stdout.write(JSON.stringify(await executeObservable(observablePlan(root,file,variant))));}
  catch(error){if(!(error instanceof UnsupportedGeneratedTest))throw error;process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:error.message,results:[],complete:null}));}
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url))await main();
