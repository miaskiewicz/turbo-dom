import vm from 'node:vm';
import {mkdtempSync,writeFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname,join,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {snapshotResources} from './resource-snapshot.mjs';
import {documentScripts} from './browser-env-document.mjs';
import {createEnvironment} from './npm-conformance-runtime.mjs';
import {executeAssertionHarness,initializeAssertionFactory} from './npm-assertion-execution.mjs';
import {assertionDeliveryObservation,validAssertionDelivery,OBSERVER_TEXT_SCRIPT_SHA256,OBSERVER_TEXT_ASSERTION_FACTORY_SOURCE,observerTextAssertionObservation} from './assertion-delivery-proof.mjs';
import {makeAsyncProbe} from './browser-env-async.mjs';
import {nativeAssertionData} from './native-assertion-delivery.mjs';
import {isObserverNext50,isObserverNext50Helper} from './cohorts/observer-next50.mjs';
export function observerNext50Plan(root,file,variant,expected) {
 let snapshot;
 try{snapshot=snapshotResources(root,file,expected)}catch(error){error.observerResourceMismatch=true;throw error}
 const {frozen,observed:resources}=snapshot,bytes=frozen.get('/'+file);
 if(!isObserverNext50(file,variant,bytes))throw Error('unreviewed observer fixture');
 const source=bytes.toString('utf8'),scripts=[];
 for(const block of documentScripts(source)){
  if(!block.source){scripts.push({name:file,code:block.inline});continue;}
  const name=block.source.startsWith('/')?block.source.slice(1):join(dirname(file),block.source),content=frozen.get('/'+name);
  if(!content||!isObserverNext50Helper(file,variant,bytes,name,content))throw Error('unreviewed observer helper');
  if(name!=='resources/testharnessreport.js')scripts.push({name,code:content.toString('utf8')});
 }
 const wanted=new Set([file,'resources/testharness.js','resources/testharnessreport.js',...scripts.filter(x=>x.name!==file).map(x=>x.name)]);
 if(scripts[0]?.name!=='resources/testharness.js'||Object.keys(resources).length!==wanted.size||Object.keys(resources).some(x=>!wanted.has(x)))throw Error('unexpected observer closure');
 return {file,variant,source,scripts,resources};
}
const checkpoint=()=>new Promise(resolve=>setImmediate(resolve));
export async function executeObserverNext50(plan) {
 const env=createEnvironment(plan.source),results=[];let complete=null;
 const saved=new Map(),install=(key,value)=>{if(!saved.has(key))saved.set(key,Object.getOwnPropertyDescriptor(globalThis,key));Object.defineProperty(globalThis,key,{value,writable:true,configurable:true,enumerable:true});};
 const intrinsic=new Set(['globalThis','Object','Array','Function','Promise','Error','TypeError','RangeError','SyntaxError','ReferenceError','EvalError','URIError','Symbol','Reflect','Number','String','Boolean','BigInt','Date','RegExp','Map','Set','WeakMap','WeakSet','Proxy','JSON','Math','Intl','console','setTimeout','clearTimeout','setInterval','clearInterval','queueMicrotask','performance']);
 const timers=new Map();let next=0,measure,observe=assertionDeliveryObservation;
 try {
  for(const key of env.globalKeys)if(typeof key==='string'&&!intrinsic.has(key))try{install(key,env.window[key])}catch{}
  for(const key of ['window','self','parent','top'])install(key,globalThis);
  if(plan.file.endsWith('/moveBefore/mutation-observer.html'))for(const key of ['oldParent','target','newParent'])install(key,env.document.getElementById(key));
  install('setTimeout',(fn,delay=0,...args)=>{if(typeof fn!=='function')throw TypeError('timer callback must be callable');const id=++next;timers.set(id,{fn,args,delay:Number(delay)||0});return id;});
  install('clearTimeout',id=>timers.delete(id));
  const exact=plan.scripts.some(x=>createHash('sha256').update(x.code).digest('hex')===OBSERVER_TEXT_SCRIPT_SHA256);
  const factory=exact?vm.runInThisContext(OBSERVER_TEXT_ASSERTION_FACTORY_SOURCE)(globalThis):initializeAssertionFactory(globalThis,globalThis,{main:true});
  if(exact)observe=observerTextAssertionObservation;
  for(const script of plan.scripts){
   if(script.name==='resources/testharness.js'){
    measure=executeAssertionHarness(script.code,globalThis,factory,{main:true});
    if(!validAssertionDelivery(observe(measure)))throw Error('observer assertion proof failed before fixture');
    globalThis.setup({output:false,explicit_done:true});
    globalThis.add_result_callback(t=>results.push({name:t.name,status:t.status,message:t.message}));
    globalThis.add_completion_callback((_,s)=>{complete={status:s.status,message:s.message}});
   }else vm.runInThisContext(script.code,{filename:script.name,timeout:5000});
   await checkpoint();
  }
  globalThis.done();env.window.dispatchEvent(new env.window.Event('load'));await checkpoint();
  let turns=0;
  for(const [id,task] of timers){if(complete)break;if(task.delay>5000)continue;timers.delete(id);if(++turns>1000)throw Error('observer task budget');Reflect.apply(task.fn,env.window,task.args);await checkpoint();}
  const assertionHost=observe(measure);
  if(!validAssertionDelivery(assertionHost))return {outcome:'harness-error',reason:'observer assertion proof failed after fixture',results,complete:null,originalComplete:complete,assertionHost};
  return {results,complete,assertionHost,...(!complete?{outcome:'timeout',reason:'observer did not complete after bounded tasks'}:{})};
 }catch(error){return {outcome:error?.code==='ERR_SCRIPT_EXECUTION_TIMEOUT'?'timeout':'harness-error',reason:String(error.stack??error),results,complete:null};}
 finally {env.reset?.();for(const [key,descriptor] of saved){try{if(descriptor)Object.defineProperty(globalThis,key,descriptor);else delete globalThis[key]}catch{}}}
}
async function main(){
 const [root,file,variant,engine,...rest]=process.argv.slice(2),expected=rest.pop();let plan;
 try{plan=observerNext50Plan(root,file,variant,JSON.parse(expected));}catch(error){return {file,variant,outcome:error.observerResourceMismatch?'harness-error':'unsupported',reason:error.message,...(error.observerResourceMismatch?{resourceMismatch:true,observedResources:error.observedResources??{},resources:error.observedResources??{}}:{}),results:[],complete:null};}
 if(engine==='npm')return {file,variant,resources:plan.resources,...await executeObserverNext50(plan),observerHost:{scriptCheckpoints:'real-node-microtasks',realm:'node-main'}};
 if(engine!=='browserEnv'||rest.length!==1)throw Error('invalid observer engine');
 const dir=mkdtempSync(join(tmpdir(),'observer-next50-'));
 try{const probe=join(dir,'probe.js'),fixture=join(dir,'fixture.html');writeFileSync(probe,makeAsyncProbe(plan.scripts.map(x=>x.code),{output:false,scriptCheckpoints:true}));writeFileSync(fixture,plan.source);const run=spawnSync(rest[0],[probe,fixture],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});if(run.error||run.status!==0)return {file,variant,outcome:run.error?.code==='ETIMEDOUT'?'timeout':'harness-error',reason:run.error?.message??run.stderr,results:[],complete:null,resources:plan.resources};return {file,variant,resources:plan.resources,clock:'virtual',observerHost:{scriptCheckpoints:'virtual-tasks-with-microtask-drain'},...nativeAssertionData(JSON.parse(run.stdout))};}finally{rmSync(dir,{recursive:true,force:true});}
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url))main().then(result=>process.stdout.write(JSON.stringify(result),()=>process.exit(0))).catch(error=>{process.stderr.write(String(error.stack??error));process.exit(1)});
