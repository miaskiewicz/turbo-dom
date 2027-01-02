// Node-only optional backend. Universal JS/WASM paths do not load this module.
function createHTMLCollection(create,getArray,owner,read) {
 // DOM-DEVIATION:htmlcollection-native-mutation-quirks: quiet Reflect results, indexed receivers and hidden definitions follow the recorded profile.
 const standard=()=>read.usesStandard(read.owner(owner),'htmlcollection-native-mutation-quirks');
 const prototype=read.prototype;
 let wrapper;
 function named(key) {
  const parent=read.prototypeOf(wrapper);
  return parent!==null&&read.has(parent,key)?null:read.namedItem(getArray(),key);
 }
 function descriptor(key,query=false) {
  const index=read.index(key);
  if(index!==null){const items=getArray();return index<items.length?{__proto__:null,value:items[index],writable:query&&!standard(),enumerable:true,configurable:true}:undefined;}
  const value=named(key);
  return value===null?undefined:{__proto__:null,value,writable:query&&read.isElementStandard(value,'htmlcollection-inherited-name-write'),enumerable:false,configurable:true};
 }
 // DOM-DEVIATION:htmlcollection-own-key-enumeration: Chrome enumerates even prototype-hidden names.
 function visibleNames() {const values=read.names(getArray()),keys=[];if(!read.usesStandard(read.owner(owner),'htmlcollection-own-key-enumeration'))return values;for(let i=0;i<values.length;i++)if(read.prototypeOf(wrapper)===null||!read.has(read.prototypeOf(wrapper),values[i]))read.push(keys,values[i]);return keys;}
 function writeResult(operation,key) {const strict=standard(),present=operation==='define'&&strict?read.namedItem(getArray(),key)!==null:named(key)!==null;return read.index(key)!==null||present?!strict:undefined;}
 function dispatchMutation(operation,key) {
  if(operation==='set'||operation==='define')return writeResult(operation,key);
  if(operation==='delete'){const index=read.index(key);return index!==null?index>=getArray().length:named(key)!==null?false:undefined;}
  if(operation==='indices'){const values=getArray(),keys=[];for(let i=0;i<values.length;i++)read.push(keys,i);return keys;}
  if(operation==='names')return visibleNames();
 }
 function dispatch(operation,key) {
  if(operation==='get')return descriptor(key)?.value;
  if(operation==='query')return descriptor(key,true);
  if(operation==='descriptor')return descriptor(key);
  return dispatchMutation(operation,key);
 }
 wrapper=create(prototype,dispatch);
 return wrapper;
}

Object.defineProperty(module.exports,'createHTMLCollection',{value:createHTMLCollection});
