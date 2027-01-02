(() => {
  function units(value) {
    let hash = 2166136261, lone = 0;
    for (let i = 0; i < value.length; i++) {
      const code = value.charCodeAt(i);
      hash = Math.imul(hash ^ code, 16777619) >>> 0;
      if (code >= 0xd800 && code <= 0xdfff) lone++;
    }
    return {length:value.length,hash,lone,first:Array.from(value.slice(0,8),x=>x.charCodeAt(0)),last:Array.from(value.slice(-8),x=>x.charCodeAt(0))};
  }
  function describe(root) {
    const rows=[];
    const pending=[root];
    while(pending.length) {
      const node=pending.shift();
      const row={type:node.nodeType,name:node.nodeName};
      if(node.nodeValue!==null)row.value=units(node.nodeValue);
      if(node.nodeType===1)row.attributes=Array.from(node.attributes,a=>[a.name,units(a.value)]);
      rows.push(row);
      pending.push(...node.childNodes);
      if(node.localName==='template')pending.push(node.content);
    }
    return rows;
  }
  const rows=[];
  for(const length of [1048575,1048576,1048577,2097152]) {
    const prefix='<!--',suffix='--><?p L\ud800R?><div a="x\udc00y">x\ud800y</div>';
    const source=prefix+'a'.repeat(length-prefix.length-suffix.length)+suffix;
    const doc=new DOMParser().parseFromString(source,'text/html');
    rows.push({length,route:'document',tree:describe(doc)});
    for(const name of ['div','table','template','textarea']) {
      const element=document.createElement(name);element.innerHTML=source;
      rows.push({length,route:name,tree:describe(element)});
    }
  }
  return JSON.stringify(rows);
})()
