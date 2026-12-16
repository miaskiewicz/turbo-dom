import {initializeAssertionFactory,executeAssertionHarness} from './npm-assertion-execution.mjs';
import {assertionDeliveryObservation,validAssertionDelivery} from './assertion-delivery-proof.mjs';
// Exact takeRecords fixture: pre-parsed HTML, with Node microtasks drained
// between its classic scripts and WPT timers held until parsing completes.
import {createHash} from 'node:crypto';
import {resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import vm from 'node:vm';
import {createEnvironment} from './npm-conformance-runtime.mjs';
import {snapshotResources} from './resource-snapshot.mjs';
import {TAKE_RECORDS, OBSERVER_AUTHORED_BLOBS, OBSERVER_HELPER, OBSERVER_HELPER_SHA} from './cohorts/observer-authored-async.mjs';
import {verifyObserverHost} from './observer-npm-evidence.mjs';

export const CHECKPOINT_MODEL='node-drained-between-classic-scripts';
export const BROKEN_OBSERVER_MODEL='detected';
const HARNESS='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa';
const REPORTER='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
const stringify=JSON.stringify;
const hash=bytes=>createHash('sha256').update(bytes).digest('hex');
export function takeRecordsPlan(root,file,variant,expected) {
  if(file!==TAKE_RECORDS||variant!==`/${file}`)throw Error('unreviewed takeRecords variant');
  const {frozen,observed}=snapshotResources(root,file,expected);
  const keys=[file,OBSERVER_HELPER,'resources/testharness.js','resources/testharnessreport.js'].sort();
  if(JSON.stringify(Object.keys(observed).sort())!==JSON.stringify(keys))throw Error('unexpected takeRecords resource closure');
  for(const [name,wanted] of [[file,OBSERVER_AUTHORED_BLOBS[file]],[OBSERVER_HELPER,OBSERVER_HELPER_SHA],['resources/testharness.js',HARNESS],['resources/testharnessreport.js',REPORTER]]) if(hash(frozen.get('/'+name))!==wanted)throw Error('unreviewed takeRecords resource bytes');
  const source=frozen.get('/'+file).toString('utf8'),blocks=[...source.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)];
  if(blocks.length!==5)throw Error('unexpected takeRecords script count');
  const scripts=blocks.map(([,attrs,inline])=>{const match=/\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(attrs);if(!match)return {name:file,code:inline};const path=match[1]??match[2]??match[3];const relative=path.startsWith('/')?path.slice(1):'dom/nodes/'+path;const bytes=frozen.get('/'+relative);if(!bytes)throw Error('undeclared takeRecords script');return {name:relative,code:bytes.toString('utf8')};});
  if(scripts[0].name!=='resources/testharness.js'||scripts[1].name!=='resources/testharnessreport.js'||scripts[2].name!==OBSERVER_HELPER||scripts[3].name!==file||scripts[4].name!==file)throw Error('unexpected takeRecords script order');
  return {file,variant,source,scripts,resources:observed};
}
function sandboxFor(env) {
  const sandbox={};for(const key of env.globalKeys)if(typeof key==='string')try{sandbox[key]=env.window[key]}catch{}
  const context=vm.createContext(sandbox);context.self=context.window=context.parent=context.top=context.globalThis=context;
  let next=0;const timers=new Map();
  context.setTimeout=(fn,delay=0,...args)=>{if(typeof fn!=='function')throw TypeError('timer callback must be callable');const id=++next;if(timers.size>=1000)throw Error('timer budget exceeded');timers.set(id,{fn,args,delay:Number(delay)||0});return id;};
  context.clearTimeout=id=>timers.delete(id);
  context.setInterval=()=>{throw Error('interval unavailable')};context.clearInterval=context.clearTimeout;
  return {context,timers};
}
const checkpoint=()=>new Promise(resolve=>setImmediate(resolve));
export async function verifyScriptCheckpoint(create=createEnvironment) {
  const env=create('<!doctype html><html><body></body></html>');
  try {const {context,timers}=sandboxFor(env);vm.runInContext(`globalThis.order=[];Promise.resolve().then(()=>{order.push('outer');queueMicrotask(()=>order.push('inner'))});setTimeout(()=>order.push('timer'),0)`,context,{timeout:5000});await checkpoint();vm.runInContext(`order.push('second-script')`,context,{timeout:5000});for(const task of timers.values())if(task.delay<=0)Reflect.apply(task.fn,context,task.args);await checkpoint();return JSON.stringify(context.order)==='["outer","inner","second-script","timer"]';}catch{return false;}finally{env.reset?.();}
}
export async function runTakeRecords(plan,create=createEnvironment,{broken=false}={}) {
  const env=create(plan.source),results=[];let complete=null;
  try {
    if(broken){const Native=env.window.MutationObserver;env.window.MutationObserver=class extends Native {constructor(callback){super(callback);this.callback=callback}observe(...args){super.observe(...args);queueMicrotask(()=>this.callback([],this))}};}
    const {context,timers}=sandboxFor(env);
    const factory=initializeAssertionFactory(context,context);let measure;
    for(const script of plan.scripts){
      if(script.name==='resources/testharnessreport.js')continue;
      if(script.name==='resources/testharness.js'){
        measure=executeAssertionHarness(script.code,context,factory);
        if(!validAssertionDelivery(assertionDeliveryObservation(measure)))throw Error('takeRecords canonical assertion proof failed before fixture');
      }else vm.runInContext(script.code,context,{filename:script.name,timeout:5000});
      if(script.name==='resources/testharness.js'){
        if(typeof context.setup!=='function'||typeof context.add_result_callback!=='function'||typeof context.add_completion_callback!=='function')throw Error('invalid testharness');
        context.setup({output:false});context.add_result_callback(t=>results.push({name:t.name,status:t.status,message:t.message}));context.add_completion_callback((_,s)=>{complete={status:s.status,message:s.message}});
      }
      await checkpoint();
    }
    env.window.dispatchEvent(new env.window.Event('load'));await checkpoint();
    let tasks=0;for(const [id,task] of timers){if(complete)break;if(task.delay>0)continue;timers.delete(id);if(++tasks>1000)break;Reflect.apply(task.fn,context,task.args);await checkpoint();}
    const assertionHost=assertionDeliveryObservation(measure);
    if(!validAssertionDelivery(assertionHost))return {results,complete:null,originalComplete:complete,outcome:'harness-error',reason:'takeRecords canonical assertion proof failed after fixture',assertionHost};
    return {results,complete,assertionHost};
  } catch(error) {
    const timeout=error?.code==='ERR_SCRIPT_EXECUTION_TIMEOUT';
    return {results,complete:null,outcome:timeout?'timeout':'harness-error',reason:`script or timer failed: ${error?.message??error}`};
  } finally {env.reset?.();}
}
export async function executeTakeRecords(plan,create=createEnvironment) {
  const harness=plan.scripts[0].code;
  if(!await verifyObserverHost(create,harness)||!await verifyScriptCheckpoint(create))return {__proto__:null,file:plan.file,variant:plan.variant,outcome:'unsupported',reason:'observer or script checkpoint sentinel failed',results:[],complete:null,resources:plan.resources};
  const broken=await runTakeRecords(plan,create,{broken:true});
  if(broken.assertionHost&&!validAssertionDelivery(broken.assertionHost))return {__proto__:null,file:plan.file,variant:plan.variant,...broken,resources:plan.resources,diagnosticPhase:'broken-observer-control'};
  if(broken.outcome || !broken.results.some(row=>row.name==='unreachabled test'&&row.status===1&&row.message?.includes('the observer callback should not fire')))return {__proto__:null,file:plan.file,variant:plan.variant,outcome:'unsupported',reason:'broken observer was not detected',results:[],complete:null,resources:plan.resources};
  const result=await runTakeRecords(plan,create);
  return {__proto__:null,file:plan.file,variant:plan.variant,...result,resources:plan.resources,...(!result.complete&&!result.outcome?{outcome:'timeout',reason:'takeRecords did not complete after bounded tasks'}:{}),classicHost:{model:'preparsed-document-output-suppressed',scriptCheckpoint:CHECKPOINT_MODEL,brokenObserver:BROKEN_OBSERVER_MODEL}};
}
async function main(){
  const [root,file,variant,expectedArg]=process.argv.slice(2);let plan;
  try{plan=takeRecordsPlan(root,file,variant,JSON.parse(expectedArg));}catch(error){process.stdout.write(stringify({__proto__:null,file,variant,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,observedResources:error.observedResources??{},resources:error.observedResources??{},results:[],complete:null}),()=>process.exit(0));return;}
  const result=await executeTakeRecords(plan);process.stdout.write(stringify(result),()=>process.exit(0));
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url))main().catch(error=>{process.stderr.write(String(error.stack??error));process.exit(1)});
