// A real runtime getter must accept its private brand and reject a foreign one.
import {Event as RuntimeEvent} from '../../src/runtime/events.mjs';
const own=Object.getOwnPropertyDescriptor,apply=Reflect.apply,toSource=Function.prototype.toString,prototypeOf=Object.getPrototypeOf;
let runtimeTypeErrorPrototype;
try { null.runtimeEventIntrinsic; } catch(error) { runtimeTypeErrorPrototype=prototypeOf(error); }
const RuntimeTypeError=own(runtimeTypeErrorPrototype,'constructor')?.value;
const canonicalGetter=own(RuntimeEvent.prototype,'target')?.get;
const getterSource='get target() { return this.#target; }';
export function runtimeEventBrandError(window) {
  if(typeof RuntimeTypeError!=='function' || RuntimeTypeError.prototype!==runtimeTypeErrorPrototype || apply(toSource,RuntimeTypeError,[])!=='function TypeError() { [native code] }' || globalThis.TypeError!==RuntimeTypeError || own(runtimeTypeErrorPrototype,'constructor')?.value!==RuntimeTypeError)throw Error('runtime TypeError intrinsic unverified');
  if(window?.Event!==RuntimeEvent)throw Error('runtime Event constructor unverified');
  const descriptor=own(RuntimeEvent.prototype,'target'),getter=descriptor?.get;
  if(typeof getter!=='function' || getter!==canonicalGetter || descriptor.set!==undefined || descriptor.enumerable!==true || descriptor.configurable!==true || apply(toSource,getter,[])!==getterSource)throw Error('runtime Event target getter unverified');
  const event=new RuntimeEvent('__runtime_brand_control__');
  let target;try {target=apply(getter,event,[]);}catch {throw Error('runtime Event valid receiver unverified');}
  if(target!==null)throw Error('runtime Event valid receiver unverified');
  let foreign;
  try {apply(getter,{},[]);}
  catch(error) {
    if(prototypeOf(error)!==runtimeTypeErrorPrototype || error.constructor!==RuntimeTypeError)throw Error('runtime Event error brand unverified');
    foreign=error;
  }
  if(!foreign)throw Error('runtime Event invalid receiver unverified');
  return foreign;
}
