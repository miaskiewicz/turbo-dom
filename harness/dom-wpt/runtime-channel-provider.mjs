// Prove the paired runtime provider before loading authored WPT scripts.
import {readRuntimeChannelPorts,runtimePortPostMessage,isRuntimePortConstructor,isRuntimeChannelConstructor} from '../../src/runtime/window.mjs';
import {Event,EventTarget,isWindowEventTarget,isEventTarget} from '../../src/runtime/events.mjs';
import {documentConformance} from '../../src/runtime/conformance.mjs';
const own=Object.getOwnPropertyDescriptor,proto=Object.getPrototypeOf,apply=Reflect.apply;
const eventTarget=own(Event.prototype,'target').get,eventTime=own(Event.prototype,'timeStamp').get,eventPath=Event.prototype.composedPath;
const setTimer=globalThis.setTimeout,clearTimer=globalThis.clearTimeout;
const targetPrototype=EventTarget.prototype;
const targetMethods=['addEventListener','removeEventListener','dispatchEvent'].map(name=>[name,own(targetPrototype,name).value]);
function methods(port,portPrototype) {
  if(proto(portPrototype)!==targetPrototype || own(port,'postMessage') || own(portPrototype,'postMessage')?.value!==runtimePortPostMessage)return false;
  return targetMethods.every(([name,method])=>!own(port,name) && !own(portPrototype,name) && own(targetPrototype,name)?.value===method);
}
function make(env,mode) {
  const w=env?.window;
  if(!isWindowEventTarget(w) || documentConformance(w.document)!==mode ||
     !env.globalKeys?.includes('MessageChannel') || !isRuntimeChannelConstructor(w.MessageChannel) ||
     w.MessageChannel===globalThis.MessageChannel || !isRuntimePortConstructor(w.MessagePort) || proto(w.MessagePort)!==EventTarget)throw Error('invalid channel owner');
  const channel=new w.MessageChannel(),pair=readRuntimeChannelPorts(channel);
  if(!pair || pair[0]===pair[1])throw Error('missing private channel pair');
  for(const [index,name] of ['port1','port2'].entries()) {
    const port=pair[index];
    if(own(channel,name)?.value!==port || !isEventTarget(port) || proto(port)!==w.MessagePort.prototype || !methods(port,w.MessagePort.prototype))throw Error('invalid port');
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
export async function validRuntimeChannelProvider(env,reference) {
  const pairs=[];
  try {
    if(env?.window===reference?.window || env?.window?.document===reference?.window?.document)return false;
    const mode=documentConformance(env?.window?.document);
    for(const candidate of [env,reference])pairs.push(make(candidate,mode));
    if(pairs[0].some(port=>pairs[1].includes(port)))return false;
    for(const pair of pairs)await delivery(pair);
    return true;
  } catch{return false;}
  finally {for(const pair of pairs)for(const port of pair){try{port.onmessage=null;port.close();}catch{}}}
}
