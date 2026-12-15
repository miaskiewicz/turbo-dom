export function probe(w) {
 const d=w.document;d.body.innerHTML='<main><i></i></main>';
 const main=d.querySelector('main');
 const lists=[['document-tag',d.getElementsByTagName('i')],['element-tag',main.getElementsByTagName('i')],['live-node',main.childNodes],['static-node',main.querySelectorAll('i')]];
 return lists.map(([kind,list])=>({kind,indices:['0','999','4294967295'].map(key=>{
  const before=list[key];let strict='ok',reflect;
  try {const write=function(target,key){'use strict';target[key]=9;};write(list,key)}catch(e){strict=e.name}
  try {reflect=Reflect.set(list,key,9)}catch(e){reflect=e.name}
  return {key,strict,reflect,unchanged:list[key]===before,own:Object.hasOwn(list,key)};
 })}));
}
