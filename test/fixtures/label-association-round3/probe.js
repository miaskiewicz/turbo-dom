(() => {
  const rows=[];
  let seed=0x594cc;
  const random=n=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed%n;};
  const names=['label','input','span','button','label','input','select','output','progress','meter','svg:label','svg:input'];
  const marker=node=>node===null?null:node.getAttribute('data-token');
  for(let trial=0;trial<30;trial++) {
    const host=document.createElement('div'), mode=trial%5;
    let root=host;
    if(mode===1) root=document.createDocumentFragment();
    if(mode===2||mode===3) root=host.attachShadow({mode:'closed'});
    if(mode===0||mode===2) document.body.append(host);
    const nodes=[];
    for(let i=0;i<names.length;i++) {
      const name=names[i], node=name.startsWith('svg:')?document.createElementNS('http://www.w3.org/2000/svg',name.slice(4)):document.createElement(name);
      node.setAttribute('data-token',String(i));
      if(random(3)!==0) node.setAttribute('id',['','a','b','a'][random(4)]);
      if(name==='label'&&random(3)!==0) node.setAttribute('for',['','a','b','missing'][random(4)]);
      if(name==='input') node.setAttribute('type',['text','hidden','HIDDEN','checkbox'][random(4)]);
      const parent=i===0||random(3)===0?root:nodes[random(nodes.length)];
      parent.append(node);nodes.push(node);
    }
    const take=phase=>rows.push({trial,phase,items:nodes.filter(node=>node.namespaceURI==='http://www.w3.org/1999/xhtml'&&node.localName!=='span').map(node=>({token:marker(node),control:node.localName==='label'?marker(node.control):undefined,labels:node.localName==='label'?undefined:node.labels===null?null:Array.from(node.labels,marker)}))});
    take('initial');
    nodes[0].removeAttribute('for');nodes[1].type='checkbox';nodes[5].type='hidden';nodes[1].id='a';nodes[5].id='a';take('type-id');
    root.append(nodes[5]);root.insertBefore(nodes[1],root.firstChild);take('reorder');
    const foreign=document.implementation.createHTMLDocument('labels');
    foreign.body.append(foreign.adoptNode(host));
    take('adopt-host');
    host.remove();
  }
  return rows;
})()
