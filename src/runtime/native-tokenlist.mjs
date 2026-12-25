// Real V8 interceptors retain Chrome's quiet-versus-throw distinction.
const define=Object.defineProperty, NativeTokenListTypeError=TypeError;
function indices(source,read) {
  const tokens=read(source),keys=[];
  for(let i=0;i<tokens.length;i++)define(keys,keys.length,{__proto__:null,value:i,writable:true,configurable:true,enumerable:true});
  return keys;
}
export function createNativeTokenList(host,prototype,source,read,index,standard) {
  function descriptor(key,query=false) {
    const number=index(key);
    if(number<0)return undefined;
    const tokens=read(source);
    return number<tokens.length?{__proto__:null,value:tokens[number],writable:query&&!standard(source),enumerable:true,configurable:true}:undefined;
  }
  function mutate(operation,key) {
    const number=index(key);
    if(number<0)return undefined;
    if(operation==='set'||operation==='define')return !standard(source);
    if(operation==='delete')return number>=read(source).length;
    return undefined;
  }
  function dispatch(operation,key) {
    if(operation==='indices')return indices(source,read);
    if(operation==='names')return [];
    if(operation==='get')return descriptor(key)?.value;
    if(operation==='query')return descriptor(key,true);
    if(operation==='descriptor')return descriptor(key);
    return mutate(operation,key);
  }
  const wrapper=host.create(prototype,dispatch);
  if(!host.isNative(wrapper))throw new NativeTokenListTypeError('Expected native token-list wrapper');
  return wrapper;
}
