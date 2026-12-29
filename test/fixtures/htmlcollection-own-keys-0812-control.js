(document) => {
 const rows=[];
 function fixture(){
  const root=document.createElement('main');root.innerHTML='<i id="named" name="alias"></i><b id="second"></b>';
  const list=root.getElementsByTagName('*'),first=Symbol('same'),second=Symbol('same');
  const labels=new Map([[first,'first'],[second,'second'],[Symbol.iterator,'iterator'],[Symbol.toStringTag,'tag']]);
  const label=key=>typeof key==='symbol'?'symbol:'+labels.get(key):key;
  const define=(key,value=5)=>Object.defineProperty(list,key,{value,writable:true,enumerable:true,configurable:true});
  const snap=id=>rows.push({id,keys:Reflect.ownKeys(list).map(label),names:Object.getOwnPropertyNames(list),symbols:Object.getOwnPropertySymbols(list).map(label),length:list.length});
  const append=(id,name)=>{const node=document.createElement('span');node.id=id;if(name!==undefined)node.setAttribute('name',name);root.appendChild(node);return node;};
  return{root,list,first,second,define,snap,append};
 }
 function run(id,body){try{body(fixture(),id);}catch(error){rows.push({id,error:error.name,message:error.message});}}
 run('base',(x,id)=>x.snap(id));
 run('string',(x,id)=>{x.define('fresh');x.snap(id);});
 run('symbol',(x,id)=>{x.define(x.first);x.snap(id);});
 run('symbol-then-string',(x,id)=>{x.define(x.first);x.define('fresh');x.snap(id);});
 run('string-then-symbol',(x,id)=>{x.define('fresh');x.define(x.first);x.snap(id);});
 run('two-strings-two-symbols',(x,id)=>{x.define(x.first);x.define('z');x.define(x.second);x.define('a');x.snap(id);});
 run('ordinary-number-like-strings',(x,id)=>{for(const key of ['4294967295','01','-1','1.0','9007199254740991','Infinity'])x.define(key);x.snap(id);});
 run('canonical-index-rejection',(x,id)=>{for(const key of ['0','2','99']){let error=null;try{x.define(key);}catch(e){error=e.name;}rows.push({id:id+'/'+key,error,keys:Reflect.ownKeys(x.list).map(String)});}x.snap(id+'/final');});
 run('delete-reinsert-string',(x,id)=>{x.define('z');x.define('a');delete x.list.z;x.define('z');x.snap(id);});
 run('delete-reinsert-symbol',(x,id)=>{x.define(x.first);x.define(x.second);delete x.list[x.first];x.define(x.first);x.snap(id);});
 run('well-known-symbols',(x,id)=>{x.define(Symbol.iterator);x.define('fresh');x.define(Symbol.toStringTag);x.snap(id);});
 run('late-supported-id',(x,id)=>{x.define('future');x.define(x.first);x.append('future');x.snap(id);});
 run('late-supported-name',(x,id)=>{x.define('future');x.append('third','future');x.snap(id);});
 run('late-supported-remove-expando',(x,id)=>{x.define('future');x.append('future');x.snap(id+'/hidden');delete x.list.future;x.snap(id+'/revealed');});
 run('live-tree-order',(x,id)=>{x.define('fresh');const node=x.append('third','extra');x.root.insertBefore(node,x.root.firstChild);x.snap(id+'/moved');node.remove();x.snap(id+'/removed');});
 run('live-rename',(x,id)=>{x.define('fresh');x.root.firstChild.id='renamed';x.snap(id+'/renamed');x.root.firstChild.id='fresh';x.snap(id+'/collision');});
 run('prototype-supported-name',(x,id)=>{const proto=Object.create(Object.getPrototypeOf(x.list));Object.defineProperty(proto,'named',{value:'proto',configurable:true});Object.setPrototypeOf(x.list,proto);x.define('fresh');x.snap(id);});
 run('prototype-expando-name',(x,id)=>{const proto=Object.create(Object.getPrototypeOf(x.list));Object.defineProperty(proto,'fresh',{value:'proto',configurable:true});Object.setPrototypeOf(x.list,proto);x.define('fresh');x.define(x.first);x.snap(id);});
 run('prototype-method-collision',(x,id)=>{x.append('item','length');x.define('fresh');x.snap(id);});
 run('nonenumerable-expando',(x,id)=>{Object.defineProperty(x.list,'fresh',{value:5,configurable:true});x.define(x.first);x.snap(id);});
 run('nonconfigurable-expando',(x,id)=>{Object.defineProperty(x.list,'fresh',{value:5});x.append('fresh');x.define(x.first);x.snap(id);});
 return JSON.stringify(rows);
}
