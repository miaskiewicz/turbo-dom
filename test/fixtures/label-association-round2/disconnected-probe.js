(() => {
  const rows=[];
  for(const kind of ['element','fragment','shadow']) for(const explicit of [false,true]) {
    const host=document.createElement('div');let root=kind==='fragment'?document.createDocumentFragment():kind==='shadow'?host.attachShadow({mode:'closed'}):host;
    const label=document.createElement('label'), input=document.createElement('input'); input.id='x';label.id='l';
    if(explicit){label.htmlFor='x';root.append(label,input);}else{label.append(input);root.append(label);}
    rows.push({kind,explicit,control:label.control?.id??null,labels:Array.from(input.labels,l=>l.id)});
  }
  return rows;
})()
