(() => {
  const rows=[];
  for(const detached of [false,true]) {
    const host=document.createElement('label');host.id='outer';
    host.innerHTML='<input id=x><label id=inner for=x></label>';
    if(!detached)document.body.append(host);
    rows.push({detached,labels:Array.from(host.querySelector('input').labels,l=>l.id)});
    host.remove();
  }
  return rows;
})()
