// Embedders own script evaluation; ordinary DOM environments remain inert.
const hosts=new WeakMap(),apply=Reflect.apply,get=WeakMap.prototype.get,set=WeakMap.prototype.set,del=WeakMap.prototype.delete;
export function registerDocumentExecutionHost(document,host){
 if(!document||typeof document!=='object'||!host||typeof host!=='object')throw new TypeError('Invalid document execution host');
 const prior=apply(get,hosts,[document]);apply(set,hosts,[document,host]);
 return ()=>{if(apply(get,hosts,[document])===host){if(prior)apply(set,hosts,[document,prior]);else apply(del,hosts,[document]);}};
}
function call(document,name,args){const host=apply(get,hosts,[document]);if(typeof host?.[name]==='function')apply(host[name],host,args);}
export function documentExecutionInserted(document,nodes){call(document,'inserted',[nodes]);}
export function documentExecutionParsed(document,nodes){call(document,'parsed',[nodes]);}
export function documentExecutionCloned(document,source,clone){call(document,'cloned',[source,clone]);}
export function documentExecutionAttribute(document,node,name,namespace){call(document,'attribute',[node,name,namespace]);}
