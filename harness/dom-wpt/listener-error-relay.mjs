// Fresh guard contexts rethrow reported callback errors after real dispatch.
import {Event,EventTarget,isEventTarget,isWindowEventTarget} from '../../src/runtime/events.mjs';
import {ErrorEvent} from '../../src/runtime/error-reporting.mjs';
const own=Object.getOwnPropertyDescriptor,apply=Reflect.apply;
const errorValue=own(ErrorEvent.prototype,'error')?.get,targetValue=own(Event.prototype,'target')?.get,pathValue=Event.prototype.composedPath;
const add=EventTarget.prototype.addEventListener,remove=EventTarget.prototype.removeEventListener;
export function listenerErrorRelay(window) {
 if(!isWindowEventTarget(window)||typeof errorValue!=='function'||typeof targetValue!=='function'||typeof pathValue!=='function')throw new TypeError('Listener error ABI unavailable');
 return (target,event)=>{
  if(!isEventTarget(target))throw new TypeError('Expected runtime EventTarget');
  let count=0,error;
  const report=reported=>{
   try {
    const path=apply(pathValue,reported,[]),active=apply(pathValue,event,[]);
    if(apply(targetValue,event,[])!==target||active.length===0||active[0]!==target)return;
    if(apply(targetValue,reported,[])!==window||path.length!==1||path[0]!==window||reported.isTrusted!==true)return;
    error=apply(errorValue,reported,[]);count++;reported.preventDefault();
   }catch{}
  };
  apply(add,window,['error',report]);
  try {target.dispatchEvent(event);}
  finally {apply(remove,window,['error',report]);}
  if(count===1)throw error;
  if(count>1)throw new TypeError('Ambiguous listener error reports');
 };
}
