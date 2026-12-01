(() => {
 const rows=[];
 for(const [tag,property] of [['div','localName'],['div','namespaceURI'],['base','localName'],['base','namespaceURI']]) {
  history.replaceState(null,'','https://example.com/shop/list');
  document.head.innerHTML=''; document.body.innerHTML='<a href="item"></a>';
  const node=document.createElement(tag); if(tag==='base')node.setAttribute('href','assets/');
  let hooks=0; Object.defineProperty(node,property,{get(){hooks++;throw Error('author name getter');}, configurable:true});
  let error=null;try{document.head.appendChild(node);}catch(e){error=e.message;}
  rows.push({tag,property,hooks,error,connected:node.isConnected,base:document.baseURI});
 }
 document.head.innerHTML=''; document.body.innerHTML='';
 const svg=document.createElementNS('http://www.w3.org/2000/svg','base'); svg.setAttribute('href','svg/'); document.head.append(svg);
 const fake=document.createElement('div');Object.defineProperty(fake,'localName',{value:'base'});fake.setAttribute('href','fake/');document.head.append(fake);
 rows.push({label:'nonHTML and forged base ignored',base:document.baseURI});
 return rows;
})()
