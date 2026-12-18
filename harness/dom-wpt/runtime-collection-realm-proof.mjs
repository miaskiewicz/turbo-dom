import {NodeList,HTMLCollection} from '../../src/runtime/collections.mjs';
import {runtimeEventBrandError} from './runtime-event-error-proof.mjs';
const own=Object.getOwnPropertyDescriptor,prototypeOf=Object.getPrototypeOf,apply=Reflect.apply,toSource=Function.prototype.toString;
const listPrototype=NodeList.prototype,collectionPrototype=HTMLCollection.prototype;
const listLength=own(listPrototype,'length')?.get,collectionLength=own(collectionPrototype,'length')?.get;
const methods=['keys','values','entries','forEach'];
const canonicalMethods=Object.fromEntries(methods.map(name=>[name,own(listPrototype,name)?.value]));
const listIterator=own(listPrototype,Symbol.iterator)?.value;
function check(condition,message) {if(!condition)throw Error(message);}
// Check the actual live providers. No guest constructor or error aliases.
export function verifyRuntimeCollectionRealm(env) {
  const error=runtimeEventBrandError(env.window),errorPrototype=prototypeOf(error);
  check(env.window.NodeList===NodeList && env.window.HTMLCollection===HTMLCollection && globalThis.NodeList===NodeList && globalThis.HTMLCollection===HTMLCollection,'collection constructors changed');
  check(globalThis.document===env.document && globalThis.window===env.window && globalThis!==env.window,'collection host topology changed');
  check(NodeList.prototype===listPrototype && HTMLCollection.prototype===collectionPrototype,'collection prototypes changed');
  for(const [prototype,getter,kind] of [[listPrototype,listLength,'NodeList'],[collectionPrototype,collectionLength,'HTMLCollection']]) {
    const descriptor=own(prototype,'length');
    check(descriptor?.get===getter && descriptor.set===undefined && descriptor.configurable===true &&
      apply(toSource,getter,[])===`get length() { return collectionState(this,'${kind}').getArray().length; }`,'collection length getter changed');
    for(const receiver of [{},Object.create(prototype)]) {
      let thrown;try {apply(getter,receiver,[]);}catch(cause){thrown=cause;}
      check(!!thrown && prototypeOf(thrown)===errorPrototype,'collection private receiver error changed');
    }
  }
  for(const name of methods)check(own(listPrototype,name)?.value===canonicalMethods[name] && canonicalMethods[name]===Array.prototype[name],'NodeList intrinsic method changed');
  check(own(listPrototype,Symbol.iterator)?.value===listIterator && listIterator===Array.prototype[Symbol.iterator],'NodeList intrinsic iterator changed');
  const parent=env.document.createElement('div'),child=env.document.createElement('p');
  const list=parent.childNodes,collection=parent.getElementsByTagName('*');
  check(prototypeOf(list)===listPrototype && prototypeOf(collection)===collectionPrototype,'collection provider prototype changed');
  check(apply(listLength,list,[])===0 && apply(collectionLength,collection,[])===0,'collection empty private state changed');
  parent.appendChild(child);
  check(parent.childNodes===list && apply(listLength,list,[])===1 && apply(collectionLength,collection,[])===1 && list[0]===child && collection[0]===child,'collection live private state changed');
  parent.removeChild(child);
  check(apply(listLength,list,[])===0 && apply(collectionLength,collection,[])===0,'collection removal private state changed');
}
