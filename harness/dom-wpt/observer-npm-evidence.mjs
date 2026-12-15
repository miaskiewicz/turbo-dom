import {validObserverExecution} from './observer-execution-proof.mjs';
export {verifyObserverExecution} from './observer-execution-proof.mjs';
// A provisional host must share Node's Promise/queueMicrotask queue and let
// WPT observe assertions made in MutationObserver callbacks.
import vm from 'node:vm';

export const NPM_OBSERVER_ASYNC=Object.freeze([
  'dom/nodes/MutationObserver-callback-order.window.js',
  'dom/nodes/MutationObserver-transient-registered-observers.window.js',
  'dom/nodes/moveBefore/mutation-observer-moved-subtree.window.js',
]);
export const OBSERVER_MICROTASK_MODEL='actual-vm-shared-promise-queue-v3';
export const OBSERVER_ASSERTION_MODEL='actual-vm-callback-assertion-v3';
export const validObserverEvidence=host=>host?.microtasks===OBSERVER_MICROTASK_MODEL && host?.observerAssertion===OBSERVER_ASSERTION_MODEL && validObserverExecution(host.observerExecution);

export async function verifyObserverHost(create,harness) {
  const env=create('<!doctype html><html><head></head><body></body></html>');
  try {
    const sandbox={};for(const key of env.globalKeys) if(typeof key==='string') try{sandbox[key]=env.window[key]}catch{}
    const context=vm.createContext(sandbox);
    context.window=context.self=context.parent=context.top=context.globalThis=context;
    Object.assign(context,{setTimeout,clearTimeout,setInterval,clearInterval});
    const order=await vm.runInContext(`(async()=>{const order=[];Promise.resolve().then(()=>order.push('promise'));queueMicrotask(()=>order.push('microtask'));await new Promise(r=>setTimeout(r,0));return order})()`,context,{timeout:5000});
    if(JSON.stringify(order)!=='["promise","microtask"]') return false;
    vm.runInContext(harness,context,{filename:'resources/testharness.js',timeout:5000});
    if(typeof context.setup!=='function'||typeof context.done!=='function'||typeof context.add_result_callback!=='function'||typeof context.add_completion_callback!=='function')return false;
    context.setup({explicit_done:true,output:false});
    const results=[];let complete=null;
    context.add_result_callback(t=>results.push({name:t.name,status:t.status,message:t.message}));
    context.add_completion_callback((_,s)=>{complete={status:s.status}});
    vm.runInContext(`globalThis.observerSentinelCalled=false;async_test(t=>{const target=document.createElement('div');const observer=new MutationObserver(()=>{globalThis.observerSentinelCalled=true;t.unreached_func('sentinel')()});observer.observe(target,{attributes:true});target.setAttribute('data-sentinel','');t.step_timeout(()=>t.done(),0)},'observer sentinel')`,context,{timeout:5000});
    context.done();env.window.dispatchEvent(new env.window.Event('load'));
    const deadline=Date.now()+1000;while(!complete&&Date.now()<deadline)await new Promise(resolve=>setTimeout(resolve,10));
    return complete?.status===0 && results.length===1 && results[0].name==='observer sentinel' && results[0].status===1 && results[0].message==='assert_unreached: sentinel Reached unreachable code' && context.observerSentinelCalled===true;
  } catch {return false;} finally {env.reset?.();}
}
