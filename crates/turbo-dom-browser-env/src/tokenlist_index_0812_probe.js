(() => {
  const rows=[];
  const snap=list=>({value:list.value,items:Array.from(list),keys:Reflect.ownKeys(list).map(String),descriptor:Object.getOwnPropertyDescriptor(list,'0'),extensible:Object.isExtensible(list)});
  const descriptors=[{value:'x'},{value:'a'},{value:'x',configurable:true},{value:'x',configurable:false},{value:'x',writable:true},{value:'x',writable:false},{value:'x',enumerable:true},{value:'x',enumerable:false},{get(){return 'getter'}},{configurable:true},{configurable:false},{}];
  for(const data of ['','a','a b'])for(const key of ['0','1','2','4294967295','01'])for(let i=0;i<descriptors.length;i++){
    const element=document.createElement('div');element.className=data;const list=element.classList;
    let result,error;
    try{result=Reflect.defineProperty(list,key,descriptors[i]);}catch(e){error=e.name;}
    let before,after;
    try{before=snap(list);element.className='new next third';after=snap(list);}catch(e){error=e.name;}
    rows.push({data,key,descriptor:i,result,error,before,after});
  }
  const element=document.createElement('div');element.className='a b';const list=element.classList;
  rows.push({route:'prototype',arrayParent:Object.getPrototypeOf(DOMTokenList.prototype)===Array.prototype,isArray:Array.isArray(list),arrayInstance:list instanceof Array,ownPrototype:Object.getPrototypeOf(list)===DOMTokenList.prototype,iterator:list[Symbol.iterator]===Array.prototype.values});
  for(const key of ['0','2'])for(let i=0;i<descriptors.length;i++){
    const element=document.createElement('div');element.className='a';const list=element.classList;let result,error;
    try{result=Object.defineProperty(list,key,descriptors[i])===list;}catch(e){error=e.name;}
    rows.push({route:'object-define',key,descriptor:i,result,error,state:snap(list)});
  }
  {const element=document.createElement('div');element.className='a';const list=element.classList;let result,error;try{result=Function('list','"use strict";list[0]="x";return true;')(list);}catch(e){error=e.name;}rows.push({route:'strict-set',result,error,state:snap(list)});}
  for(const op of ['set','deleteProperty','preventExtensions','seal','freeze']){
    const element=document.createElement('div');element.className='a b';const list=element.classList;let result,error;
    try{result=op==='set'?Reflect.set(list,'0','x'):op==='deleteProperty'?Reflect.deleteProperty(list,'0'):op==='preventExtensions'?Reflect.preventExtensions(list):!!Object[op](list);}catch(e){error=e.name;}
    rows.push({route:op,result,error,state:snap(list)});
  }
  return JSON.stringify(rows);
})()
