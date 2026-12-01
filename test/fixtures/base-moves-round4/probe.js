(() => {
 const rows=[];
 const cases = [
  ['replaceChildren lone base', (head,b)=>head.replaceChildren(b)],
  ['replaceChild self', (head,b)=>head.replaceChild(b,b)],
  ['insertBefore self', (head,b)=>head.insertBefore(b,b)],
  ['appendChild lone base', (head,b)=>head.appendChild(b)],
  ['moveBefore self', (head,b)=>head.moveBefore(b,b)],
  ['moveBefore null lone base', (head,b)=>head.moveBefore(b,null)],
  ['ancestor insertBefore self', (head,b)=>{const a=b.parentNode;head.insertBefore(a,a);},true],
  ['ancestor moveBefore self', (head,b)=>{const a=b.parentNode;head.moveBefore(a,a);},true],
  ['ancestor moveBefore null', (head,b)=>head.moveBefore(b.parentNode,null),true],
  ['two bases replaceChildren same order', (head,b,s)=>head.replaceChildren(b,s),false,true],
  ['two bases replaceChildren reverse order', (head,b,s)=>head.replaceChildren(s,b),false,true],
  ['two bases insertBefore same order', (head,b,s)=>head.insertBefore(b,s),false,true],
  ['two bases moveBefore same order', (head,b,s)=>head.moveBefore(b,s),false,true],
  ['two bases moveBefore reverse order', (head,b,s)=>head.moveBefore(s,b),false,true],
 ];
 for(const[name,run,ancestor,two]of cases){
  history.replaceState(null,'','https://example.com/shop/list');document.head.innerHTML='';document.body.innerHTML='<a href="item"></a>';
  const b=document.createElement('base');b.href='assets/';
  const s=document.createElement('base');s.href='other/';
  if(ancestor){const a=document.createElement('div');a.append(b);document.head.append(a);}else document.head.append(b);
  if(two)document.head.append(s);
  const before=document.baseURI;history.replaceState(null,'','/new/list');
  let error=null;try{run(document.head,b,s);}catch(e){error=e.name;}
  rows.push({name,before,after:document.baseURI,anchor:document.querySelector('a').href,error,order:Array.from(document.querySelectorAll('base')).map(n=>n.getAttribute('href'))});
 }
 return rows;
})()
