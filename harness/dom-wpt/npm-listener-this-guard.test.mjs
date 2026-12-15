import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../../src/runtime/index.mjs';
import {THIS_SOURCE,THIS_GUARD,validThisResources,validThisSentinel,npmThisSentinel} from './npm-listener-this-guard.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
const root=process.env.WPT_TEST_ROOT,digest=x=>createHash('sha256').update(x).digest('hex');
function fixture(){const files=[THIS_SOURCE,'resources/testharness.js','resources/testharnessreport.js'],bytes=Object.fromEntries(files.map(x=>[x,readFileSync(root+'/'+x,'utf8')]));return {bytes,resources:Object.fromEntries(files.map(x=>[x,digest(bytes[x])]))};}
test('exact resources and versioned npm evidence required', {skip:!root},()=>{const {bytes,resources}=fixture(),source=bytes[THIS_SOURCE];assert.equal(validThisResources(source,resources),true);for(const file of Object.keys(resources)){const changed={...resources,[file]:digest(bytes[file]+' ')};assert.equal(validThisResources(file===THIS_SOURCE?source+' ':source,changed),false);}assert.equal(validThisResources(source,{...resources,'extra.js':digest('x')}),false);assert.equal(validWindowHost('npm',{file:THIS_SOURCE}),false);assert.equal(validWindowHost('npm',{file:THIS_SOURCE,windowHost:{model:'listener-this-assertion-probe',assertion:THIS_GUARD}}),true);assert.equal(validWindowHost('browserEnv',{file:THIS_SOURCE,windowHost:{model:'listener-assertion-probe',assertions:'ten-reported'}}),true);});
test('sentinel requires every node and listener form to report exact failure', {skip:!root},()=>{const {bytes}=fixture(),h=bytes['resources/testharness.js'];assert.equal(npmThisSentinel(h),true);assert.equal(validThisSentinel(Array.from({length:20},()=>({name:'setup',status:1,message:'setup failed'}))),false);for(const fault of ['swallow-function','swallow-object','skip-text','freeze-object']){const broken=html=>{const env=createEnvironment(html),p=env.window.EventTarget.prototype,old=p.addEventListener;p.addEventListener=function(type,listener,...args){if(type==='someevent'){if(fault==='skip-text'&&this.nodeType===3)return;if(fault==='freeze-object'&&listener&&typeof listener==='object'){const handler=listener.handleEvent;listener={handleEvent(...a){return handler?.apply(this,a)}};}if(fault==='swallow-function'&&typeof listener==='function'){const original=listener;listener=function(...a){try{return original.apply(this,a)}catch{}};}if(fault==='swallow-object'&&listener&&typeof listener==='object'){const original=listener;listener={handleEvent(...a){try{return original.handleEvent(...a)}catch{}}};}}return old.call(this,type,listener,...args)};const reset=env.reset;env.reset=()=>{p.addEventListener=old;reset?.()};return env};assert.equal(npmThisSentinel(h,broken),false,fault);}});

async function originalReceiverFault(form) {
 const {documentScripts}=await import('./browser-env-document.mjs'),vm=await import('node:vm');
 const {createHarnessTimeoutOwner}=await import('./harness-timeout-owner.mjs');
 const {bytes}=fixture(),html=bytes[THIS_SOURCE],inline=documentScripts(html).filter(block=>!block.source).map(block=>block.inline),env=createEnvironment(html),timers=createHarnessTimeoutOwner();
 const prototype=env.window.EventTarget.prototype,original=prototype.addEventListener,results=[],reported=[];
 let complete,finish,deadline;
 const completed=new Promise(resolve=>{finish=resolve;});
 try {
  prototype.addEventListener=function(type,listener,...args){
   if(type==='someevent'&&form==='function'&&typeof listener==='function'){const callback=listener;listener=function(...values){return callback.call({},...values);};}
   if(type==='someevent'&&form==='object'&&listener&&typeof listener==='object'){const callback=listener;listener={handleEvent(...values){return callback.handleEvent.apply({},values);}};}
   return original.call(this,type,listener,...args);
  };
  const box={};for(const key of env.globalKeys)if(typeof key==='string')try{box[key]=env.window[key];}catch{}
  const context=vm.createContext(box);context.self=context.window=context.parent=context.top=context.globalThis=context;
  Object.assign(context,{setTimeout:timers.setTimeout,clearTimeout:timers.clearTimeout,setInterval,clearInterval});
  timers.capture(()=>vm.runInContext(bytes['resources/testharness.js'],context));
  timers.capture(()=>context.setup({explicit_done:true,output:false}));
  context.add_result_callback(row=>results.push({name:row.name,status:row.status}));
  context.add_completion_callback((_,status)=>{complete=status;timers.complete();finish();});
  env.window.addEventListener('error',event=>{reported.push(event.error);event.preventDefault();});
  for(const script of inline)vm.runInContext(script,context);
  context.done();env.window.dispatchEvent(new env.window.Event('load'));
  await Promise.race([completed,new Promise(resolve=>{deadline=setTimeout(resolve,1000);})]);
  assert.ok(complete,'WPT completion missing');assert.equal(complete.status,1);assert.match(complete.message,/assert_equals:/);
  assert.ok(reported.length>=5);assert.ok(reported.every(error=>String(error?.message).startsWith('assert_equals:')));
  return results;
 }finally{clearTimeout(deadline);timers.complete();prototype.addEventListener=original;env.reset?.();}
}
test('wrong function listener receiver makes the original fixture report a harness error',{skip:!root},async()=>{
 const results=await originalReceiverFault('function');assert.equal(results.find(row=>row.name==='the this value inside the event listener callback should be the node')?.status,0);
});
test('wrong object listener receiver makes the original fixture report a harness error',{skip:!root},async()=>{
 const results=await originalReceiverFault('object');for(const name of ['the this value inside the event listener object handleEvent should be the object','dispatchEvent should invoke the current handleEvent method of the object','addEventListener should not require handleEvent to be defined on object listeners'])assert.equal(results.find(row=>row.name===name)?.status,0,name);
});

test('manual callbacks plus a real reportError cannot fake active listener dispatch',{skip:!root},()=>{
 const harness=fixture().bytes['resources/testharness.js'];
 const create=html=>{
  const env=createEnvironment(html),prototype=env.window.EventTarget.prototype,original=prototype.dispatchEvent,reset=env.reset;
  env.window.onerror=()=>true;
  prototype.dispatchEvent=function(event){
   if(event.type!=='someevent')return original.call(this,event);
   for(const listener of this.__listeners?.get(event.type)??[]){
    try{if(typeof listener.callback==='function')listener.callback.call(this,event);else listener.callback.handleEvent(event);}
    catch(error){env.window.reportError(error);}
   }
   return true;
  };
  env.reset=()=>{prototype.dispatchEvent=original;reset?.();};return env;
 };
 assert.equal(npmThisSentinel(harness,create),false);
});
