(() => {
 const rows=[];
 for(const field of ['getRootNode','hasAttribute','getAttribute']) {
  history.replaceState(null,'','https://example.com/start/list');
  document.head.innerHTML='<base href="assets/">';document.body.innerHTML='';
  history.replaceState(null,'','https://example.com/new/list');
  const base=document.querySelector('base'), body=document.body;
  const original=base[field], bodyOriginal=body[field];
  let calls=0,error=null;
  base[field]=body[field]=()=>{calls++;throw Error('public method intercepted');};
  try {body.appendChild(document.createElement('div'));base.setAttribute('target','x');} catch(e){error=e.message;}
  base[field]=original;body[field]=bodyOriginal;
  rows.push({field,calls,error,base:document.baseURI});
 }
 history.replaceState(null,'','https://example.com/start/list');
 document.head.innerHTML='<base href="assets/">';
 const base=document.querySelector('base'),attr=base.getAttributeNode('href');
 let calls=0,error=null;
 const original=base.setAttribute;
 base.setAttribute=()=>{calls++;throw Error('public setter intercepted');};
 history.replaceState(null,'','https://example.com/new/list');
 try {attr.value='changed/';}catch(e){error=e.message;}
 base.setAttribute=original;
 rows.push({field:'Attr bypasses public setAttribute',calls,error,base:document.baseURI});
 return rows;
})()
