import {MutationObserver as RuntimeObserver} from './npm-conformance-runtime.mjs';
const hostRoot=globalThis,apply=Reflect.apply,proto=Object.getPrototypeOf,own=Object.getOwnPropertyDescriptor;
const observerPrototype=RuntimeObserver.prototype,takeRecords=observerPrototype.takeRecords,disconnect=observerPrototype.disconnect,observe=observerPrototype.observe;
const queues=new WeakMap();
const nodeTimer=setTimeout,nodeClear=clearTimeout,NodePromise=Object.getPrototypeOf((async()=>{})()).constructor;
const arrayPrototype=proto([]),functionSource=Function.prototype.toString;
export const NODE_CLASSLIST_OBSERVER_ORDER=Object.freeze(['promise-before','observer','microtask-after','promise-after','observer-microtask','observer-promise','timer']);
export function nodeClassListObserverBindings(env,host){
 return host===hostRoot&&host.document===env.document&&host.window===env.window&&host.self===env.window&&env.document.defaultView===env.window&&
  host.MutationObserver===RuntimeObserver&&env.window.MutationObserver===RuntimeObserver&&observerPrototype.takeRecords===takeRecords&&observerPrototype.disconnect===disconnect&&observerPrototype.observe===observe&&
  host.queueMicrotask===queues.get(env.window)&&env.window.queueMicrotask===queues.get(env.window)&&host.Promise===NodePromise&&host.Array?.prototype===arrayPrototype;
}
// Provider control only; the worker must separately prove real WPT assertion delivery.
export async function nodeClassListObserver(env,host,onCallback=()=>{}) {
 if(host!==hostRoot||host.document!==env.document||host.window!==env.window||host.self!==env.window||env.document.defaultView!==env.window||
  host.MutationObserver!==RuntimeObserver||env.window.MutationObserver!==RuntimeObserver||host.queueMicrotask!==env.window.queueMicrotask||
  host.Promise!==NodePromise||host.Array?.prototype!==arrayPrototype||
  apply(functionSource,host.Promise,[])!=='function Promise() { [native code] }')throw Error('classList observer host bindings changed');
 queues.set(env.window,host.queueMicrotask);
 if(!nodeClassListObserverBindings(env,host))throw Error('classList observer private bindings changed');
 const order=[],target=env.document.createElement('div');let calls=0,records,receiver,argument,timer;
 const observer=new RuntimeObserver(function(rows,value){calls++;records=rows;receiver=this;argument=value;order.push('observer');
  host.queueMicrotask(()=>order.push('observer-microtask'));NodePromise.resolve().then(()=>order.push('observer-promise'));onCallback();
 });
 try{
  if(proto(observer)!==observerPrototype||apply(takeRecords,observer,[]).length!==0)throw Error('classList observer private provider changed');
  apply(observe,observer,[target,{attributes:true}]);
  NodePromise.resolve().then(()=>order.push('promise-before'));target.setAttribute('class','node-main-control');
  host.queueMicrotask(()=>order.push('microtask-after'));NodePromise.resolve().then(()=>order.push('promise-after'));
  await new NodePromise(resolve=>{timer=nodeTimer(()=>{order.push('timer');resolve()},10)});
  const record=records?.[0];
  if(calls!==1||receiver!==observer||argument!==observer||proto(records)!==arrayPrototype||records.length!==1||
   record.type!=='attributes'||record.target!==target||record.attributeName!=='class'||record.attributeNamespace!==null||record.oldValue!==null||
   apply(takeRecords,observer,[]).length!==0||JSON.stringify(order)!==JSON.stringify(NODE_CLASSLIST_OBSERVER_ORDER))throw Error('classList observer delivery changed');
  return {model:'actual-node-main-classlist-observer-v1',context:'before-original-source',order:[...order],calls,
   observer:'canonical-runtime-private-provider',record:'one-owned-class-attribute',receiver:'same-observer',recordArrayRealm:'node-main'};
 }finally{if(timer)nodeClear(timer);apply(disconnect,observer,[])}
}
