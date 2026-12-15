// Live collections. Each reads its backing array on every access, so they
// reflect mutations immediately — the exact place happy-dom bleeds liveness bugs.

function stringKeyMethod(key, getArray, extra, tag) {
  if (key === 'length') return getArray().length;
  if (key === 'item') return function item(i) {
    if (arguments.length === 0) throw new TypeError('item requires an index');
    const index = i >>> 0;
    return getArray()[index] ?? null;
  };
  if (key === 'toString') return () => `[object ${tag}]`;
  if (Object.hasOwn(extra, key)) return extra[key](getArray());
  return undefined;
}

let collectionAttribute, collectionIsHtml, collectionIsSpec;
export function installCollectionAccessors(attribute, isHtml, isSpec) {
  if (!collectionAttribute) { collectionAttribute = attribute; collectionIsHtml = isHtml; collectionIsSpec = isSpec; }
}
function attr(element, name) { return collectionAttribute(element, name); }
function htmlElement(element) { return collectionIsHtml(element); }
const collectionStringCharCode = String.prototype.charCodeAt;
function collectionIndex(key) {
  if (typeof key !== 'string' || !key.length || key.length > 10 || (key.length > 1 && key[0] === '0')) return null;
  let value=0;
  for(let i=0;i<key.length;i++) {const code=collectionApply(collectionStringCharCode,key,[i]);if(code<48||code>57)return null;value=value*10+code-48;}
  return value < 4294967295 ? value : null;
}
const CollectionSet = Set, collectionSetHas = Set.prototype.has, collectionSetAdd = Set.prototype.add;
const collectionDefine = Object.defineProperty;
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
function collectionNamedItem(elements, name) {
  if (!name) return null;
  if (elements.length && collectionIsSpec(elements[0])) {
    for (let i=0;i<elements.length;i++) if (attr(elements[i],'id')===name || (htmlElement(elements[i]) && attr(elements[i],'name')===name)) return elements[i];
    return null;
  }
  // DOM-DEVIATION:htmlcollection-id-priority: Chrome 158 prefers a matching ID; see npm-htmlcollection-names evidence.
  for(let i=0;i<elements.length;i++) if(attr(elements[i],'id')===name) return elements[i];
  for(let i=0;i<elements.length;i++) if(htmlElement(elements[i]) && attr(elements[i],'name')===name) return elements[i];
  return null;
}
function makeLive(getArray, extra = {}, tag = 'NodeList') {
  const target = {};
  return new Proxy(target, {
    get(_t, key, receiver) {
      if (typeof key === 'string') {
        const index = collectionIndex(key);
        if (index !== null) return getArray()[index];
        const value = stringKeyMethod(key, getArray, extra, tag);
        if (value !== undefined) return value;
        if (Reflect.has(_t, key)) return Reflect.get(_t, key, receiver);
        return undefined;
      }
      if (key === Symbol.iterator) return collectionArrayValues;
      return undefined;
    },
    has(_t, key) {
      if (typeof key === 'string') {
        const index = collectionIndex(key);
        if (index !== null) return index < getArray().length;
        return key === 'length' || key === 'item' || Object.hasOwn(extra, key) || Reflect.has(_t, key);
      }
      return key === Symbol.iterator;
    },
    ownKeys() {
      const arr = getArray();
      const indices = [...arr.keys()].map(String);
      return indices.concat('length');
    },
    getOwnPropertyDescriptor(_t, key) {
      const arr = getArray();
      if (key === 'length') return { configurable: true, enumerable: false, value: arr.length };
      if (typeof key === 'string') {
        const index = collectionIndex(key);
        if (index !== null) return index < arr.length ? { configurable: true, enumerable: true, value: arr[index] } : undefined;
      }
      return undefined;
    },
  });
}

export function liveNodeList(getArray) {
  return platformCollection(getArray, 'NodeList');
}

export function liveHTMLCollection(getArray) {
  return platformCollection(getArray, 'HTMLCollection');
}

// Live NamedNodeMap for Element.attributes. length/indexing read getArray() on
// every access, so React 19's `while (attrs.length) removeAttributeNode(attrs[0])`
// loop sees the map shrink and terminates (a snapshot array never would).
export function liveNamedNodeMap(el, getArray) {
  return makeLive(getArray, {
    getNamedItem: (arr) => (name) => arr.find((a) => a.name === name) ?? null,
    getNamedItemNS: (arr) => (ns, name) => arr.find((a) => a.namespaceURI === (ns == null || ns === '' ? null : String(ns)) && a.localName === String(name)) ?? null,
    setNamedItem: () => (attr) => el.setAttributeNode(attr),
    setNamedItemNS: () => (attr) => el.setAttributeNodeNS(attr),
    removeNamedItem: () => (name) => { const attr = el.getAttributeNode(name); if (!attr) throw new DOMException("Attribute not found", "NotFoundError"); return el.removeAttributeNode(attr); },
    removeNamedItemNS: () => (ns, name) => { const attr = el.getAttributeNodeNS(ns, name); if (!attr) throw new DOMException("Attribute not found", "NotFoundError"); return el.removeAttributeNode(attr); },
  }, 'NamedNodeMap');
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

function platformCollection(getArray,kind) {
  const watched=kind==='NodeList'?nodeListPrototype:htmlCollectionPrototype;
  const prototype=watched.prototype;
  const target=collectionCreate(prototype), named=kind==='HTMLCollection';
  let proxy, fastLength=true;
  const handler={__proto__:null,
    get(target,key,receiver) {
      if (typeof key==='string') {
        if (key==='length' && fastLength && !watched.state.dirty && receiver===proxy) return getArray().length;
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
      if(named) {const names=collectionNames(items);for(let i=0;i<names.length;i++){const name=names[i];if(!collectionReflectHas(target,name) && !collectionApply(collectionSetHas,seen,[name])) {collectionApply(collectionSetAdd,seen,[name]);collectionPush(result,name);}}}
      const own=collectionReflectOwnKeys(target);for(let i=0;i<own.length;i++)collectionPush(result,own[i]);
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
      if(typeof key==='string' && collectionIndex(key)!==null) return true;
      return collectionReflectSet(target,key,value,receiver);
    },
    defineProperty(target,key,descriptor) {
      if(key==='length') fastLength=false;
      if(typeof key==='string' && collectionIndex(key)!==null) return false;
      return collectionReflectDefine(target,key,descriptor);
    },
    deleteProperty(target,key) {
      if(typeof key==='string') {const index=collectionIndex(key);if(index!==null)return index>=getArray().length;}
      return collectionReflectDelete(target,key);
    },
    setPrototypeOf(target, prototype) {fastLength=false;return collectionReflectSetPrototypeOf(target,prototype);},
    preventExtensions() {return false;},
  };
  proxy=new collectionProxyCtor(target,handler);
  collectionApply(collectionSet,collectionStates,[proxy,{kind,getArray}]);
  return proxy;
}
