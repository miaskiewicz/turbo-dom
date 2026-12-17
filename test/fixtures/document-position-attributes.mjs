export function probe(document) {
  const root=document.createElement('main'), a=document.createElement('div'), b=document.createElement('div'), child=document.createElement('span');
  document.body.append(root); root.append(document.createElement('i'),a,b); a.append(child);
  a.setAttribute('id','a');a.setAttribute('class','b');b.setAttribute('id','c');
  const first=a.getAttributeNode('id'), second=a.getAttributeNode('class'), foreign=b.getAttributeNode('id');
  const nodes=[document,root,a,first,second,child,b,foreign];
  const matrix=nodes.map(x=>nodes.map(y=>x.compareDocumentPosition(y)));
  const transitions=[];
  const pair=()=>[first.compareDocumentPosition(second),second.compareDocumentPosition(first)];
  transitions.push(pair());a.removeAttributeNode(first);
  const detached=first.compareDocumentPosition(second);
  transitions.push([detached&33,detached^second.compareDocumentPosition(first)]);
  a.setAttributeNode(first); transitions.push(pair());
  a.remove();transitions.push(pair());
  b.append(a);transitions.push([foreign.compareDocumentPosition(first),first.compareDocumentPosition(foreign)]);
  const invalid=[];const method=a.compareDocumentPosition;
  for(const [self,args] of [[{},[a]],[a,[]],[a,[{}]],[a,[null]],[null,[a]]]){
    try{Reflect.apply(method,self,args);invalid.push('success');}catch(e){invalid.push(e.name);}
  }
  const shadow=b.attachShadow({mode:'open'}), shadowChild=document.createElement('i');shadow.append(shadowChild);
  const shadowValue=foreign.compareDocumentPosition(shadowChild);
  const shadowDisconnected=[shadowValue&33,shadowValue^shadowChild.compareDocumentPosition(foreign)];
  const poison=[];
  for(const obj of [root,a,b,first,second,foreign,child])for(const key of ['contains','getRootNode','parentNode','ownerElement','nodeType','__children','attributes'])Object.defineProperty(obj,key,{configurable:true,get(){poison.push(key);throw Error(key);}});
  let privateRead;try{privateRead=[method.call(first,second),method.call(a,child),method.call(foreign,first),poison];}catch(e){privateRead=[e.name,e.message,poison];}
  const deepRoot=document.createElement('main'),x=document.createElement('i'),y=document.createElement('i');deepRoot.append(x,y);
  let deep=document.createElement('i');for(let i=0;i<10000;i++){const p=document.createElement('i');p.append(deep);deep=p;}deepRoot.append(deep);
  let deepResult;try{deepResult=method.call(x,y);}catch(e){deepResult=e.name;}
  return {matrix,transitions,invalid,shadowDisconnected,privateRead,deepResult};
}
