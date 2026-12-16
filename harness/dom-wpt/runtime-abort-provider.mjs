import { AbortController, AbortSignal, readControllerSignal } from '../../src/runtime/abort.mjs';
import { EventTarget, isWindowEventTarget, eventWindowHasScopedTargets } from '../../src/runtime/events.mjs';
import {documentConformance} from '../../src/runtime/conformance.mjs';

// Capture trusted brands and native interop before the guest host is installed.
const signalGet=Object.getOwnPropertyDescriptor(AbortSignal.prototype,'aborted').get;
const reasonGet=Object.getOwnPropertyDescriptor(AbortSignal.prototype,'reason').get;
const controllerGet=Object.getOwnPropertyDescriptor(AbortController.prototype,'signal').get;
const HostSignal=globalThis.AbortSignal, HostController=globalThis.AbortController, HostRequest=globalThis.Request, HostDOMException=globalThis.DOMException;
const hostAborted=Object.getOwnPropertyDescriptor(HostSignal.prototype,'aborted').get;
const hostReason=Object.getOwnPropertyDescriptor(HostSignal.prototype,'reason').get;
const own=Object.getOwnPropertyDescriptor, proto=Object.getPrototypeOf, apply=Reflect.apply;
function runtimeSignal(signal, Constructor) {
  return proto(signal)===Constructor.prototype && typeof apply(signalGet,signal,[])==='boolean' && typeof apply(hostAborted,signal,[])==='boolean';
}
function policy(signal, Event, spec) {
  const order=[];
  signal.addEventListener('provider-policy',()=>order.push('bubble'));
  signal.addEventListener('provider-policy',()=>order.push('capture'),true);
  signal.dispatchEvent(new Event('provider-policy'));
  return order.join(',')===(spec?'capture,bubble':'bubble,capture');
}
// Check real private state, selected policy, abort algorithms and native Request
// cancellation. Scoped constructors must prove more than a matching name/prototype.
export function validRuntimeAbortProvider(window) {
  try {
    const C=window.AbortController,S=window.AbortSignal;
    if(window.DOMException!==HostDOMException || typeof C!=='function' || typeof S!=='function')return false;
    const genuineWindow=isWindowEventTarget(window);
    const spec=genuineWindow && documentConformance(window.document)==='spec';
    if(spec || eventWindowHasScopedTargets(window)) {
      if(C===AbortController || S===AbortSignal || proto(C.prototype)!==AbortController.prototype || proto(S.prototype)!==AbortSignal.prototype)return false;
      if(own(C.prototype,'signal')?.get!==controllerGet || own(C.prototype,'abort')?.value!==AbortController.prototype.abort || own(S.prototype,'aborted')?.get!==signalGet || own(S.prototype,'reason')?.get!==reasonGet)return false;
    } else if(C!==AbortController || S!==AbortSignal)return false;
    const controller=new C(),signal=controller.signal;
    if(readControllerSignal(controller)!==signal || !runtimeSignal(signal,S) || apply(signalGet,signal,[]) || apply(reasonGet,signal,[])!==undefined || !policy(signal,window.Event,spec))return false;
    const dependent=S.any([signal]),staticReason={proof:'static'},already=S.abort(staticReason),timer=S.timeout(0);
    for(const result of [dependent,timer])if(apply(signalGet,result,[]) || apply(hostAborted,result,[]) || apply(reasonGet,result,[])!==undefined || apply(hostReason,result,[])!==undefined)return false;
    for(const result of [dependent,already,timer])if(!runtimeSignal(result,S) || !policy(result,window.Event,spec))return false;
    if(!apply(signalGet,already,[]) || apply(reasonGet,already,[])!==staticReason || apply(hostReason,already,[])!==staticReason)return false;
    let exactThrow=false;try{already.throwIfAborted()}catch(error){exactThrow=error===staticReason}if(!exactThrow)return false;
    const target=new EventTarget(),reason={proof:'source'},request=new HostRequest('http://wpt.test/provider-proof',{signal});
    let calls=0,observed=false,nativeObserved=false,events=0;
    target.addEventListener('x',()=>calls++,{signal});
    signal.addEventListener('abort',()=>{
      events++;target.dispatchEvent(new window.Event('x'));
      observed=apply(signalGet,dependent,[]) && apply(reasonGet,dependent,[])===reason;
      nativeObserved=apply(hostAborted,request.signal,[]) && apply(hostReason,request.signal,[])===reason;
    });
    target.dispatchEvent(new window.Event('x'));controller.abort(reason);controller.abort({ignored:true});
    if(calls!==1 || events!==1 || !observed || !nativeObserved || apply(reasonGet,signal,[])!==reason || apply(hostReason,signal,[])!==reason)return false;
    const native=new HostController(),mixed=S.any([native.signal]),mixedReason={proof:'native-source'};
    if(!runtimeSignal(mixed,S))return false;native.abort(mixedReason);
    if(!apply(signalGet,mixed,[]) || apply(reasonGet,mixed,[])!==mixedReason)return false;
    for(const forged of [null,{},Object.create(S.prototype),Object.create(AbortSignal.prototype)]) {
      let threw=false;try{target.addEventListener('x',null,{signal:forged})}catch(error){threw=error instanceof TypeError}if(!threw)return false;
    }
    return true;
  } catch {return false;}
}
