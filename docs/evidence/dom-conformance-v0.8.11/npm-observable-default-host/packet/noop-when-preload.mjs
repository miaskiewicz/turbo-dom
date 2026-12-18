import {appendFileSync} from 'node:fs';
import {isEventTarget,isScopedEventTargetConstructor} from '/Users/grzegorz/.codex/worktrees/npm-observable-default-host/turbo-dom/src/runtime/events.mjs';
const define=Object.defineProperty,apply=Reflect.apply,witness=process.env.OBSERVABLE_SCOPE_WITNESS;
Object.defineProperty=function(target,key,descriptor){
  const result=apply(define,Object,[target,key,descriptor]);
  if(target===globalThis&&key==='EventTarget'&&descriptor?.value){
    const Constructor=descriptor.value;
    apply(define,Object,[Constructor.prototype,'when',{value:function(type){appendFileSync(witness,JSON.stringify({stage:'fault-call',type,branded:isEventTarget(this)})+'\n');return new globalThis.Observable(()=>{});},writable:true,enumerable:true,configurable:true}]);
    appendFileSync(witness,JSON.stringify({stage:'fault-installed',actualScopedPrototype:isScopedEventTargetConstructor(Constructor)})+'\n');
    Object.defineProperty=define;
  }
  return result;
};
