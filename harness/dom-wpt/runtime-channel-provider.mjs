// Prove the paired runtime provider before loading authored WPT scripts.
import {readRuntimeChannelPorts,runtimePortPostMessage,isRuntimePortConstructor,isRuntimeChannelConstructor} from '../../src/runtime/window.mjs';
import {Event,EventTarget,isWindowEventTarget,isEventTarget,eventWindowHasScopedTargets,eventWindowOwnsScopedTarget,eventWindowOwnsScopedTargetInstance,nativeScopedEventTargetPrototype} from '../../src/runtime/events.mjs';
import {documentConformance} from '../../src/runtime/conformance.mjs';
const own=Object.getOwnPropertyDescriptor,proto=Object.getPrototypeOf,apply=Reflect.apply;
const eventTarget=own(Event.prototype,'target').get,eventTime=own(Event.prototype,'timeStamp').get,eventPath=Event.prototype.composedPath;
const setTimer=globalThis.setTimeout,clearTimer=globalThis.clearTimeout;
const targetPrototype=EventTarget.prototype;
const targetMethods=['addEventListener','removeEventListener','dispatchEvent'].map(name=>[name,own(targetPrototype,name).value]);
const bindingNames=['EventTarget','Event','MessagePort','MessageChannel'];
const channelBindings=new WeakMap();
function sameBindings(record,target) {
  return bindingNames.every(name=>{const descriptor=own(target,name);return descriptor&&Object.hasOwn(descriptor,'value')&&descriptor.value===record[name];});
}
export function captureRuntimeChannelBindings(env) {
  const window=env?.window,record=Object.create(null);
  if(!isWindowEventTarget(window))return null;
  for(const name of bindingNames) {
    const descriptor=own(window,name);
    if(!descriptor||!Object.hasOwn(descriptor,'value'))return null;
    record[name]=descriptor.value;
  }
  Object.freeze(record);channelBindings.set(record,window);return record;
}
export function installRuntimeChannelBindings(record,target) {
  const window=channelBindings.get(record);
  if(!window||!sameBindings(record,window))return false;
  for(const name of bindingNames)Object.defineProperty(target,name,{value:record[name],writable:true,configurable:true,enumerable:true});
  return sameBindings(record,target);
}
function methods(port,portPrototype,ownerTargetPrototype) {
  if(proto(portPrototype)!==ownerTargetPrototype || own(port,'postMessage') || own(portPrototype,'postMessage')?.value!==runtimePortPostMessage)return false;
  return targetMethods.every(([name,method])=>!own(port,name) && !own(portPrototype,name) && own(ownerTargetPrototype,name)?.value===method);
}
function make(env,mode,bindings) {
  if(channelBindings.get(bindings)!==env?.window||!sameBindings(bindings,env.window))throw Error('changed channel bindings');
  const w=env?.window,scoped=eventWindowHasScopedTargets(w),Target=scoped?bindings.EventTarget:EventTarget;
  if(scoped&&(!eventWindowOwnsScopedTarget(w,Target)||nativeScopedEventTargetPrototype(Target.prototype)!==targetPrototype))throw Error('invalid scoped channel owner');
  if(!isWindowEventTarget(w) || documentConformance(w.document)!==mode ||
     !env.globalKeys?.includes('MessageChannel') || !isRuntimeChannelConstructor(w.MessageChannel) ||
     w.MessageChannel===globalThis.MessageChannel || !isRuntimePortConstructor(w.MessagePort) || proto(w.MessagePort)!==Target)throw Error('invalid channel owner');
  const channel=new w.MessageChannel(),pair=readRuntimeChannelPorts(channel);
  if(!pair || pair[0]===pair[1])throw Error('missing private channel pair');
  for(const [index,name] of ['port1','port2'].entries()) {
    const port=pair[index];
    if(scoped&&!eventWindowOwnsScopedTargetInstance(w,port))throw Error('foreign scoped port');
    if(own(channel,name)?.value!==port || !isEventTarget(port) || proto(port)!==w.MessagePort.prototype || !methods(port,w.MessagePort.prototype,Target.prototype))throw Error('invalid port');
    const order=[];
    port.addEventListener('channel-policy',()=>order.push('bubble'));
    port.addEventListener('channel-policy',()=>order.push('capture'),true);
    port.dispatchEvent(new w.Event('channel-policy'));
    if(order.join(',')!==(mode==='spec'?'capture,bubble':'bubble,capture'))throw Error('wrong port policy');
  }
  return pair;
}
function delivery(pair) {
  return new Promise((resolve,reject)=>{
    const sent={proof:'runtime-channel'},order=[];
    let synchronous=true,done=false,forwardEvent,backEvent;
    const deadline=setTimer(()=>finish(Error('channel delivery timed out')),1000);
    function finish(error) {if(done)return;done=true;clearTimer(deadline);error?reject(error):resolve();}
    pair[1].onmessage=event=>{
      try {
        if(synchronous || event.data!==sent || typeof apply(eventTime,event,[])!=='number' || apply(eventTarget,event,[])!==null || apply(eventPath,event,[]).length)throw Error('invalid queued delivery');
        forwardEvent=event;
        order.push('forward');pair[1].postMessage(sent);
      } catch(error){finish(error);}
    };
    pair[0].onmessage=event=>{
      try {if(event.data!==sent || order.join(',')!=='forward,listener' || typeof apply(eventTime,event,[])!=='number' || apply(eventTarget,event,[])!==null || apply(eventPath,event,[]).length)throw Error('invalid return delivery');backEvent=event;order.push('back');}
      catch(error){finish(error);}
    };
    pair[1].addEventListener('message',event=>{
      try {
        if(event!==forwardEvent || event.data!==sent || apply(eventTarget,event,[])!==pair[1] || apply(eventPath,event,[]).length!==1 || apply(eventPath,event,[])[0]!==pair[1] || event.currentTarget!==pair[1] || order.join(',')!=='forward')throw Error('invalid message dispatch');
        order.push('listener');
      } catch(error){finish(error);}
    },{once:true});
    pair[0].addEventListener('message',event=>{
      try {
        if(event!==backEvent || event.data!==sent || apply(eventTarget,event,[])!==pair[0] || apply(eventPath,event,[]).length!==1 || apply(eventPath,event,[])[0]!==pair[0] || event.currentTarget!==pair[0] || order.join(',')!=='forward,listener,back')throw Error('invalid return dispatch');
        finish();
      } catch(error){finish(error);}
    },{once:true});
    try {pair[0].postMessage(sent);synchronous=false;}catch(error){finish(error);}
  });
}
export async function validRuntimeChannelProvider(env,reference,bindings=captureRuntimeChannelBindings(env),executionTarget) {
  const pairs=[];
  try {
    if(env?.window===reference?.window || env?.window?.document===reference?.window?.document)return false;
    const mode=documentConformance(env?.window?.document);
    const referenceBindings=captureRuntimeChannelBindings(reference);
    if(!bindings||!referenceBindings||(executionTarget&&!sameBindings(bindings,executionTarget)))return false;
    pairs.push(make(env,mode,bindings),make(reference,mode,referenceBindings));
    if(pairs[0].some(port=>pairs[1].includes(port)))return false;
    for(const pair of pairs)await delivery(pair);
    return sameBindings(bindings,env.window)&&sameBindings(referenceBindings,reference.window)&&(!executionTarget||sameBindings(bindings,executionTarget));
  } catch{return false;}
  finally {for(const pair of pairs)for(const port of pair){try{port.onmessage=null;port.close();}catch{}}}
}
