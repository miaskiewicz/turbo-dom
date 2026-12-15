// Actual fixture-VM controls, before its original source. No fresh probe window.
import vm from 'node:vm';
import {MutationObserver as RuntimeObserver} from './npm-conformance-runtime.mjs';
const apply=Reflect.apply,prototypeOf=Object.getPrototypeOf,own=Object.getOwnPropertyDescriptor,toSource=Function.prototype.toString;
const disconnect=RuntimeObserver.prototype.disconnect,takeRecords=RuntimeObserver.prototype.takeRecords;
const nodeArrayPrototype=prototypeOf([]),nodeTimer=setTimeout,nodeImmediate=setImmediate;
export const OBSERVER_EXECUTION_MODEL='actual-vm-observer-scheduler-v3';
export const OBSERVER_CONTROL_NAME='__npm_observer_execution__';
export const OBSERVER_CONTROL_MESSAGE='assert_unreached: observer execution sentinel Reached unreachable code';
export const OBSERVER_ORDER=Object.freeze(['promise-before','observer','microtask-after','promise-after','observer-microtask','observer-promise','timer']);
export const OBSERVER_SCRIPT=`
(()=>{
  const state=__observerExecution;
  state.document=document;state.queue=queueMicrotask;state.constructor=MutationObserver;
  state.intrinsicPromise=(async()=>{})();state.promiseConstructor=Promise;
  state.intrinsicArray=[];state.arrayConstructor=Array;
  async_test(t=>{
    const target=document.createElement('span');state.target=target;
    const observer=new MutationObserver(function(records,argument){
      state.calls++;state.receiver=this;state.argument=argument;state.records=records;
      state.order.push('observer');
      queueMicrotask(()=>state.order.push('observer-microtask'));
      Promise.resolve().then(()=>state.order.push('observer-promise'));
      t.step(()=>assert_unreached('observer execution sentinel'));
    });
    state.observer=observer;observer.observe(target,{attributes:true});
    Promise.resolve().then(()=>state.order.push('promise-before'));
    target.setAttribute('data-wpt-observer-control','value');
    queueMicrotask(()=>state.order.push('microtask-after'));
    Promise.resolve().then(()=>state.order.push('promise-after'));
    state.timer=setTimeout(()=>{state.order.push('timer');state.timerDone=true;t.done()},0);
  },'${OBSERVER_CONTROL_NAME}');
})();`;
function intrinsic(value,constructor,name) {
  const prototype=prototypeOf(value),actual=own(prototype,'constructor')?.value;
  return typeof actual==='function' && actual===constructor && actual.prototype===prototype && apply(toSource,actual,[])===`function ${name}() { [native code] }`;
}
export function validObserverExecution(proof) {
  return proof?.model===OBSERVER_EXECUTION_MODEL && proof.context==='fixture-vm-before-source' &&
    JSON.stringify(proof.order)===JSON.stringify(OBSERVER_ORDER) && proof.callbackCount===1 &&
    proof.observer==='canonical-runtime-private-brand' && proof.document==='actual-environment' &&
    proof.vmIntrinsics==='engine-prototype-checked' && proof.recordArrayRealm==='runtime-array-foreign-to-vm' &&
    proof.records==='one-owned-attribute-record' && proof.receiver==='same-observer' &&
    proof.assertion?.name===OBSERVER_CONTROL_NAME && proof.assertion.status===1 && proof.assertion.message===OBSERVER_CONTROL_MESSAGE;
}
export async function verifyObserverExecution(context,env,results) {
  if(context.document!==env.document || context.MutationObserver!==RuntimeObserver || env.window.MutationObserver!==RuntimeObserver || context.queueMicrotask!==env.window.queueMicrotask)throw Error('observer execution bindings unverified');
  const previous=own(context,'__observerExecution'),state={order:[],calls:0,timerDone:false},before=results.length;
  Object.defineProperty(context,'__observerExecution',{value:state,writable:true,configurable:true});
  try {
    vm.runInContext(OBSERVER_SCRIPT,context,{filename:'observer-execution-proof.js',timeout:5000});
    const deadline=Date.now()+1000;
    while(!state.timerDone && Date.now()<deadline)await new Promise(resolve=>nodeImmediate(resolve));
    // Let callbacks queued from the timer finish before checking the whole order.
    await new Promise(resolve=>nodeTimer(resolve,0));
    const rows=results.slice(before),record=state.records?.[0];
    if(!state.timerDone || context.document!==env.document || state.document!==env.document || state.queue!==env.window.queueMicrotask || state.constructor!==RuntimeObserver ||
      prototypeOf(state.observer)!==RuntimeObserver.prototype || apply(takeRecords,state.observer,[]).length!==0 ||
      !intrinsic(state.intrinsicPromise,state.promiseConstructor,'Promise') || !intrinsic(state.intrinsicArray,state.arrayConstructor,'Array') ||
      !Array.isArray(state.records) || prototypeOf(state.records)!==nodeArrayPrototype || prototypeOf(state.records)===prototypeOf(state.intrinsicArray) ||
      state.records.length!==1 || record.target!==state.target || record.type!=='attributes' || record.attributeName!=='data-wpt-observer-control' || record.attributeNamespace!==null || record.oldValue!==null ||
      state.receiver!==state.observer || state.argument!==state.observer || rows.length!==1)throw Error('observer execution callback or intrinsics unverified');
    const proof={model:OBSERVER_EXECUTION_MODEL,context:'fixture-vm-before-source',order:[...state.order],callbackCount:state.calls,
      observer:'canonical-runtime-private-brand',document:'actual-environment',vmIntrinsics:'engine-prototype-checked',recordArrayRealm:'runtime-array-foreign-to-vm',
      records:'one-owned-attribute-record',receiver:'same-observer',assertion:{...rows[0]}};
    if(!validObserverExecution(proof))throw Error('observer execution order or assertion unverified');
    results.splice(before,1);return proof;
  } finally {
    if(state.observer)try{apply(disconnect,state.observer,[])}catch{}
    if(state.timer)context.clearTimeout(state.timer);
    if(previous)Object.defineProperty(context,'__observerExecution',previous);else delete context.__observerExecution;
  }
}
