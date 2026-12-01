(() => {
  const rows=[];
  for(const kind of ['element','fragment','shadow','document']) {
    const host=document.createElement('div');let root=host;
    if(kind==='fragment')root=document.createDocumentFragment();
    if(kind==='shadow'){document.body.append(host);root=host.attachShadow({mode:'closed'});}
    if(kind==='document')document.body.append(host);
    const label=document.createElement('label'), input=document.createElement('input'); input.id='x';label.id='l'; label.append(input); root.append(label);
    rows.push({kind,control:label.control?.id??null,labels:Array.from(input.labels,l=>l.id)});
    host.remove();
  }
  return rows;
})()
