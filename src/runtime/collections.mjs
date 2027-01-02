import {documentUsesStandard} from './conformance.mjs';
import {getCollectionHostSupport,collectionHost} from './collection-host.mjs';
// Live collections. Each reads its backing array on every access, so they
// reflect mutations immediately — the exact place happy-dom bleeds liveness bugs.

let collectionAttribute, collectionIsHtml, collectionIsSpec, collectionOwner;
const collectionBackends=new WeakMap();
function requireCollectionBackend(backend) {
 if(backend!=='auto'&&backend!=='js'&&backend!=='native')throw new TypeError('collectionBackend must be "auto", "js" or "native"');
}
export function setDocumentCollectionBackend(document,backend,allowNative=true) {
 requireCollectionBackend(backend);
 if(backend==='auto')backend=allowNative&&getCollectionHostSupport().available?'native':'js';
 if(backend==='native'&&!getCollectionHostSupport().available)throw new Error('Native collection backend unavailable');
 collectionApply(collectionSet,collectionBackends,[document,backend]);
}
export function installCollectionAccessors(attribute, isHtml, isSpec, owner) {
  if (!collectionAttribute) { collectionAttribute = attribute; collectionIsHtml = isHtml; collectionIsSpec = isSpec; collectionOwner=owner; }
}
function attr(element, name) { return collectionAttribute(element, name); }
function htmlElement(element) { return collectionIsHtml(element); }
const collectionStringCharCode = String.prototype.charCodeAt;
function leadingIndexZero(key) { return key.length>1&&key[0]==='0'; }
function collectionIndex(key) {
  if (typeof key !== 'string' || !key.length || key.length > 10 || leadingIndexZero(key)) return null;
  let value=0;
  for(let i=0;i<key.length;i++) {const code=collectionApply(collectionStringCharCode,key,[i]);if(code<48||code>57)return null;value=value*10+code-48;}
  return value < 4294967295 ? value : null;
}
const CollectionSet = Set, collectionSetHas = Set.prototype.has, collectionSetAdd = Set.prototype.add;
const collectionDefine = Object.defineProperty, collectionHasOwn = Object.hasOwn;
function collectionPush(list,value) { collectionDefine(list,list.length,{__proto__:null,value,writable:true,enumerable:true,configurable:true}); }
function collectionNames(elements) {
  const names=[], seen=new CollectionSet();
  for(let i=0;i<elements.length;i++) {
    const element=elements[i], id=attr(element,'id'), name=htmlElement(element)?attr(element,'name'):null;
    if(id && !collectionApply(collectionSetHas,seen,[id])) {collectionApply(collectionSetAdd,seen,[id]);collectionPush(names,id);}
    if(name && !collectionApply(collectionSetHas,seen,[name])) {collectionApply(collectionSetAdd,seen,[name]);collectionPush(names,name);}
  }
  return names;
}
function firstNamedElement(elements,name) {
  for (let i=0;i<elements.length;i++) if (attr(elements[i],'id')===name || (htmlElement(elements[i]) && attr(elements[i],'name')===name)) return elements[i];
  return null;
}
function collectionNamedItem(elements, name) {
  if (!name) return null;
  if (elements.length && collectionIsSpec(elements[0])) {
    return firstNamedElement(elements,name);
  }
  // DOM-DEVIATION:htmlcollection-id-priority: Chrome 158 prefers a matching ID; see npm-htmlcollection-names evidence.
  for(let i=0;i<elements.length;i++) if(attr(elements[i],'id')===name) return elements[i];
  for(let i=0;i<elements.length;i++) if(htmlElement(elements[i]) && attr(elements[i],'name')===name) return elements[i];
  return null;
}
export function staticNodeList(items) {return platformCollection(()=>items,'NodeList');}
export function liveNodeList(getArray) {
  return platformCollection(getArray, 'NodeList');
}

export function liveHTMLCollection(getArray, owner) {
  const native=collectionApply(collectionGet,collectionBackends,[owner===undefined?undefined:collectionOwner?.(owner)])==='native';
  return platformCollection(getArray, 'HTMLCollection', native, owner);
}
export function nativeTokenListHost(document) {
  return collectionApply(collectionGet,collectionBackends,[document])==='native'?collectionHost():null;
}

// NamedNodeMap read facade. Native write/exotic gaps stay explicit.
const namedMapStates = new WeakMap();
const namedMapPrototypeOf = Reflect.getPrototypeOf;
function namedMapState(receiver) {
  const state = collectionApply(collectionGet, namedMapStates, [receiver]);
  if (!state) throw new TypeError('Illegal invocation');
  return state;
}
function namedMapCall(receiver, method, args, count) {
  const state = namedMapState(receiver);
  if (args.length < count) throw new TypeError('Missing NamedNodeMap argument');
  return collectionApply(state[method], undefined, args);
}
export class NamedNodeMap {
  constructor() { throw new TypeError('Illegal constructor'); }
  get length() { return namedMapState(this).length(); }
  item(index) { const state=namedMapState(this); if (!arguments.length) throw new TypeError('item requires an index'); return state.item(index >>> 0) ?? null; }
  getNamedItem(name) { return namedMapCall(this, 'getNamedItem', arguments, 1); }
  getNamedItemNS(namespace, name) { return namedMapCall(this, 'getNamedItemNS', arguments, 2); }
  setNamedItem(attr) { return namedMapCall(this, 'setNamedItem', arguments, 1); }
  setNamedItemNS(attr) { return namedMapCall(this, 'setNamedItemNS', arguments, 1); }
  removeNamedItem(name) { return namedMapCall(this, 'removeNamedItem', arguments, 1); }
  removeNamedItemNS(namespace, name) { return namedMapCall(this, 'removeNamedItemNS', arguments, 2); }
}
const namedMapDescriptors = Object.getOwnPropertyDescriptors(NamedNodeMap.prototype);
const namedMapMembers = ['length','getNamedItem','getNamedItemNS','item','removeNamedItem','removeNamedItemNS','setNamedItem','setNamedItemNS','constructor'];
for(let i=0;i<namedMapMembers.length;i++) delete NamedNodeMap.prototype[namedMapMembers[i]];
for(let i=0;i<namedMapMembers.length;i++) {const name=namedMapMembers[i];collectionDefine(NamedNodeMap.prototype,name,{...namedMapDescriptors[name],enumerable:name!=='constructor'});}
Object.defineProperty(NamedNodeMap.prototype, Symbol.toStringTag, {value:'NamedNodeMap',configurable:true});
// Like native indexed platform objects, this is a generic values iterator.
Object.defineProperty(NamedNodeMap.prototype, Symbol.iterator, {value:Array.prototype.values,writable:true,configurable:true});
function namedMapNames(state) {
  const source=state.names(), names=[], seen=new CollectionSet();
  for(let i=0;i<source.length;i++) if(!collectionApply(collectionSetHas,seen,[source[i]])) {collectionApply(collectionSetAdd,seen,[source[i]]);collectionPush(names,source[i]);}
  return names;
}
function namedMapSupported(state, key) {
  const names=namedMapNames(state);
  for(let i=0;i<names.length;i++) if(names[i]===key) return true;
  return false;
}
function namedMapVisible(target,state,key,proxy) {
  if(!namedMapSupported(state,key) || collectionReflectDescriptor(target,key)) return false;
  for(let proto=namedMapPrototypeOf(target);proto!==null;proto=namedMapPrototypeOf(proto)) {if(proto===proxy)throw new TypeError('Cyclic NamedNodeMap prototype');if(collectionReflectDescriptor(proto,key)) return false;}
  return true;
}
export function liveNamedNodeMap(accessors) {
  const target=collectionCreate(NamedNodeMap.prototype);
  let proxy;
  const handler={__proto__:null,
    get(target,key,receiver) {
      if(collectionReflectDescriptor(target,key)) return collectionReflectGet(target,key,receiver);
      if(typeof key==='string') {
        const index=collectionIndex(key);
        if(index!==null) return index<accessors.length()?accessors.item(index):collectionReflectGet(target,key,receiver);
        if(namedMapVisible(target,accessors,key,proxy)) return accessors.getNamedItem(key);
      }
      return collectionReflectGet(target,key,receiver);
    },
    has(target,key) {
      if(typeof key==='string') {
        const index=collectionIndex(key);
        if(index!==null) return index<accessors.length() || collectionReflectHas(target,key);
        if(namedMapVisible(target,accessors,key,proxy)) return true;
      }
      return collectionReflectHas(target,key);
    },
    ownKeys(target) {
      const keys=[],seen=new CollectionSet();
      for(let i=0;i<accessors.length();i++) {const key=`${i}`;collectionPush(keys,key);collectionApply(collectionSetAdd,seen,[key]);}
      const own=collectionReflectOwnKeys(target);for(let i=0;i<own.length;i++) if(!collectionApply(collectionSetHas,seen,[own[i]])) {collectionPush(keys,own[i]);collectionApply(collectionSetAdd,seen,[own[i]]);}
      const names=namedMapNames(accessors);
      for(let i=0;i<names.length;i++) {const key=names[i];if(!collectionApply(collectionSetHas,seen,[key]) ) {collectionPush(keys,key);collectionApply(collectionSetAdd,seen,[key]);}}
      return keys;
    },
    getOwnPropertyDescriptor(target,key) {
      const own=collectionReflectDescriptor(target,key);if(own)return own;
      if(typeof key==='string') {
        const index=collectionIndex(key);
        if(index!==null) return index<accessors.length()?{__proto__:null,value:accessors.item(index),writable:false,enumerable:true,configurable:true}:collectionReflectDescriptor(target,key);
        if(namedMapVisible(target,accessors,key,proxy)) return {__proto__:null,value:accessors.getNamedItem(key),writable:false,enumerable:false,configurable:true};
      }
      return collectionReflectDescriptor(target,key);
    },
    set(target,key,value,receiver) {
      if(receiver===proxy && typeof key==='string') {
        if(collectionIndex(key)!==null && !collectionReflectDescriptor(target,key)) return true;
        if(!collectionReflectDescriptor(target,key) && namedMapSupported(accessors,key)) return true;
      }
      return collectionReflectSet(target,key,value,receiver);
    },
    // Ordinary definitions remain real target properties. Never claim a
    // nonconfigurable definition succeeded without storing its descriptor.
    defineProperty(target,key,descriptor) {return collectionReflectDefine(target,key,descriptor);},
    deleteProperty(target,key) {
      if(collectionReflectDescriptor(target,key)) return collectionReflectDelete(target,key);
      if(typeof key==='string') {
        const index=collectionIndex(key);if(index!==null)return index>=accessors.length();
        if(namedMapVisible(target,accessors,key,proxy))return false;
      }
      return collectionReflectDelete(target,key);
    },
    setPrototypeOf(target,prototype) {return prototype!==proxy && collectionReflectSetPrototypeOf(target,prototype);},
    preventExtensions() {return false;},
  };
  proxy=new collectionProxyCtor(target,handler);
  collectionApply(collectionSet,namedMapStates,[proxy,accessors]);
  return proxy;
}

// Platform collection brands. Backing functions stay private; getters and
// methods accept only wrappers created by this module. Static selector results
// still use the existing array representation.
const collectionApply = Reflect.apply, collectionGet = WeakMap.prototype.get, collectionSet = WeakMap.prototype.set;
const collectionCreate = Object.create;
const collectionStates = new WeakMap(), collectionProxyCtor = Proxy;
const collectionReflectGet = Reflect.get, collectionReflectHas = Reflect.has, collectionReflectOwnKeys = Reflect.ownKeys;
const collectionReflectDescriptor = Reflect.getOwnPropertyDescriptor, collectionReflectSet = Reflect.set;
const collectionReflectDefine = Reflect.defineProperty, collectionReflectDelete = Reflect.deleteProperty;
const collectionReflectSetPrototypeOf = Reflect.setPrototypeOf;
const collectionArrayValues = Array.prototype.values, collectionArrayKeys = Array.prototype.keys;
const collectionArrayEntries = Array.prototype.entries, collectionArrayForEach = Array.prototype.forEach;
function collectionState(value, kind) {
  const state = collectionApply(collectionGet, collectionStates, [value]);
  if (!state || state.kind !== kind) throw new TypeError('Illegal invocation');
  return state;
}
function collectionItem(receiver, kind, args) {
  const state=collectionState(receiver,kind);
  if (!args.length) throw new TypeError('item requires an index');
  const index=args[0] >>> 0, items=state.getArray();
  return index < items.length ? items[index] : null;
}
export function NodeList() { throw new TypeError('Illegal constructor'); }
export function HTMLCollection() { throw new TypeError('Illegal constructor'); }
const nodeListPrototypeTarget = {
  get length() { return collectionState(this,'NodeList').getArray().length; },
  item(index) { return collectionItem(this,'NodeList',arguments); },
};
const htmlCollectionPrototypeTarget = {
  get length() { return collectionState(this,'HTMLCollection').getArray().length; },
  item(index) { return collectionItem(this,'HTMLCollection',arguments); },
  namedItem(name) {
    const state=collectionState(this,'HTMLCollection');
    if (!arguments.length) throw new TypeError('namedItem requires a string');
    const key=`${name}`;
    return collectionNamedItem(state.getArray(), key);
  },
};
for (const [target,ctor,kind] of [[nodeListPrototypeTarget,NodeList,'NodeList'],[htmlCollectionPrototypeTarget,HTMLCollection,'HTMLCollection']]) {
  const descriptors=Object.getOwnPropertyDescriptors(target);
  for(const name of Object.keys(descriptors)) delete target[name];
  if(kind==='NodeList') for(const [name,value] of [['entries',collectionArrayEntries],['keys',collectionArrayKeys],['values',collectionArrayValues],['forEach',collectionArrayForEach]])
    collectionDefine(target,name,{__proto__:null,value,writable:true,enumerable:true,configurable:true});
  for(const name of kind==='NodeList'?['length','item']:['length','item','namedItem']) collectionDefine(target,name,descriptors[name]);
  collectionDefine(target,'constructor',{__proto__:null,value:ctor,writable:true,configurable:true});
  collectionDefine(target,Symbol.toStringTag,{__proto__:null,value:kind,configurable:true});
  collectionDefine(target,Symbol.iterator,{__proto__:null,value:collectionArrayValues,writable:true,configurable:true});
}
function watchedCollectionPrototype(target) {
  const state={dirty:false};
  const handler={__proto__:null,
    defineProperty(target,key,descriptor) {state.dirty=true;return collectionReflectDefine(target,key,{__proto__:null,...descriptor});},
    deleteProperty(target,key) {state.dirty=true;return collectionReflectDelete(target,key);},
    set(target,key,value,receiver) {state.dirty=true;return collectionReflectSet(target,key,value,receiver);},
    setPrototypeOf(target,prototype) {state.dirty=true;return collectionReflectSetPrototypeOf(target,prototype);},
  };
  return {state,prototype:new collectionProxyCtor(target,handler)};
}
const nodeListPrototype=watchedCollectionPrototype(nodeListPrototypeTarget);
const htmlCollectionPrototype=watchedCollectionPrototype(htmlCollectionPrototypeTarget);
collectionDefine(NodeList,'prototype',{__proto__:null,value:nodeListPrototype.prototype,writable:false});
collectionDefine(HTMLCollection,'prototype',{__proto__:null,value:htmlCollectionPrototype.prototype,writable:false});

function visibleCollectionElement(target,key,getArray,named) {
  if (!named || collectionReflectHas(target,key)) return null;
  return collectionNamedItem(getArray(),key);
}

function appendCollectionOwnKeys(result,keys) {
  for(let i=0;i<keys.length;i++)collectionPush(result,keys[i]);
}
function appendCollectionNames(result,seen,target,items,chrome) {
  const names=collectionNames(items);
  for(let i=0;i<names.length;i++) {
    const name=names[i],hidden=chrome?collectionHasOwn(target,name):collectionReflectHas(target,name);
    if(!hidden&&!collectionApply(collectionSetHas,seen,[name])) {collectionApply(collectionSetAdd,seen,[name]);collectionPush(result,name);}
  }
}

function platformCollection(getArray,kind,native=false,owner) {
  const watched=kind==='NodeList'?nodeListPrototype:htmlCollectionPrototype;
  const prototype=watched.prototype;
  const target=collectionCreate(prototype), named=kind==='HTMLCollection';
  let proxy, fastLength=true;
  // DOM-DEVIATION:htmlcollection-native-mutation-quirks: JS can reject standard readonly writes; Chrome quiet/throwing divergence needs the native backend.
  const standard=()=>named&&owner!==undefined&&documentUsesStandard(collectionOwner(owner),'htmlcollection-native-mutation-quirks');
  function fastCollectionLength(key,receiver) {return key==='length' && fastLength && !watched.state.dirty && receiver===proxy;}
  function inheritedCollectionWrite(target,key,value,receiver) {
    const inherited=receiver!==proxy && typeof key==='string' ? visibleCollectionElement(target,key,getArray,named) : null;
    // DOM-DEVIATION:htmlcollection-inherited-name-write: Chrome blocks a derived receiver's named write; Web IDL ignores named properties here.
    if(inherited && !collectionIsSpec(inherited,'htmlcollection-inherited-name-write')) return false;
    return collectionReflectSet(target,key,value,receiver);
  }
  const handler={__proto__:null,
    get(target,key,receiver) {
      if (typeof key==='string') {
        if (fastCollectionLength(key,receiver)) return getArray().length;
        const index=collectionIndex(key);
        if (index!==null) {const items=getArray();return index<items.length?items[index]:undefined;}
        if (collectionReflectHas(target,key)) return collectionReflectGet(target,key,receiver);
        if (named) return collectionNamedItem(getArray(),key) ?? undefined;
      }
      return collectionReflectGet(target,key,receiver);
    },
    has(target,key) {
      if (typeof key==='string') {
        const index=collectionIndex(key);
        if (index!==null) return index<getArray().length;
        if (collectionReflectHas(target,key)) return true;
        if (named) return collectionNamedItem(getArray(),key)!==null;
      }
      return collectionReflectHas(target,key);
    },
    ownKeys(target) {
      const items=getArray(), result=[], seen=new CollectionSet();
      for(let i=0;i<items.length;i++) {const key=`${i}`;collectionApply(collectionSetAdd,seen,[key]);collectionPush(result,key);}
      // DOM-DEVIATION:htmlcollection-own-key-enumeration: Chrome puts ordinary keys before all supported names.
      const chrome=named&&(owner===undefined||!documentUsesStandard(collectionOwner(owner),'htmlcollection-own-key-enumeration'));
      const own=collectionReflectOwnKeys(target);
      if(chrome)appendCollectionOwnKeys(result,own);
      if(named)appendCollectionNames(result,seen,target,items,chrome);
      if(!chrome)appendCollectionOwnKeys(result,own);
      return result;
    },
    getOwnPropertyDescriptor(target,key) {
      if(typeof key==='string') {
        const index=collectionIndex(key);
        if(index!==null) {const items=getArray();return index<items.length?{__proto__:null,value:items[index],writable:false,enumerable:true,configurable:true}:undefined;}
        if(named && !collectionReflectHas(target,key)) {const value=collectionNamedItem(getArray(),key);if(value!==null)return {__proto__:null,value,writable:false,enumerable:false,configurable:true};}
      }
      const desc=collectionReflectDescriptor(target,key);return desc?{__proto__:null,...desc}:undefined;
    },
    set(target,key,value,receiver) {
      if(key==='length') fastLength=false;
      if(typeof key==='string') {
        const index=collectionIndex(key);
        if(index!==null) {
          if(!standard())return true;
          return receiver!==proxy&&index>=getArray().length?collectionReflectSet(target,key,value,receiver):false;
        }
      }
      return inheritedCollectionWrite(target,key,value,receiver);
    },
    defineProperty(target,key,descriptor) {
      if(key==='length') fastLength=false;
      if(typeof key==='string' && collectionIndex(key)!==null) return false;
      // Real own descriptors keep ordinary rules.
      if(typeof key==='string'&&standard()&&!collectionReflectDescriptor(target,key)&&collectionNamedItem(getArray(),key)!==null)return false;
      return collectionReflectDefine(target,key,descriptor);
    },
    deleteProperty(target,key) {
      if(typeof key==='string') {const index=collectionIndex(key);if(index!==null)return index>=getArray().length;if(visibleCollectionElement(target,key,getArray,named))return false;}
      return collectionReflectDelete(target,key);
    },
    setPrototypeOf(target, prototype) {fastLength=false;return collectionReflectSetPrototypeOf(target,prototype);},
    preventExtensions() {return false;},
  };
  const readers={__proto__:null,prototype,prototypeOf:collectionPrototypeOf,has:collectionReflectHas,index:collectionIndex,namedItem:collectionNamedItem,names:collectionNames,push:collectionPush,owner:collectionOwner,usesStandard:documentUsesStandard,isElementStandard:collectionIsSpec};
  proxy=native?collectionHost().wrapHTMLCollection(collectionHost().create,getArray,owner,readers):new collectionProxyCtor(target,handler);
  if(native&&!collectionHost().isNative(proxy))throw new TypeError('Native collection factory returned a non-native wrapper');
  collectionApply(collectionSet,collectionStates,[proxy,{kind,getArray,native}]);
  return proxy;
}

const collectionPrototypeOf=Object.getPrototypeOf;

export function isNativeHTMLCollection(value) {const state=collectionApply(collectionGet,collectionStates,[value]);return state?.native===true&&collectionHost().isNative(value);}
