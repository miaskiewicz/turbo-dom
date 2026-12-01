(() => {
 const rows=[];
 for(const [tag,property,value]of[['a','href','edit'],['base','href','assets/'],['base','href',null],['img','src','image.png'],['form','action','save']]) {
  document.head.innerHTML='';document.body.innerHTML='';
  const node=document.createElement(tag); if(value!==null)node.setAttribute(property,value);
  document.body.append(node);
  let hooks=0;Object.defineProperty(node,'localName',{get(){hooks++;throw Error('author localName getter');},configurable:true});
  let result=null,error=null;try{result=node[property];}catch(e){error=e.message;}
  rows.push({tag,property,value,hooks,result,error});
 }
 return rows;
})()
