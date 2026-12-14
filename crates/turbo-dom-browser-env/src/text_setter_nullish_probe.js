// DOM text setters: nullable DOMString and LegacyNullToEmptyString.
(async () => JSON.stringify((() => {
  const rows=[];
  for(const kind of ['text','comment','pi','attr','element','fragment','script']) {
    for(const property of ['data','nodeValue','textContent']) {
      if(property==='data' && !['text','comment','pi'].includes(kind)) continue;
      for(const value of [null,undefined]) {
        const node=kind==='text'?document.createTextNode('x'):kind==='comment'?document.createComment('x'):kind==='pi'?document.createProcessingInstruction('x','x'):kind==='attr'?document.createAttribute('x'):kind==='element'?document.createElement('div'):kind==='fragment'?document.createDocumentFragment():document.createElement('script');
        if(kind==='attr')node.value='x';
        if(kind==='element'||kind==='fragment'||kind==='script')node.appendChild(document.createTextNode('x'));
        node[property]=value;
        rows.push([kind,property,value===null?'null':'undefined',node[property],node.textContent]);
      }
    }
  }
  return rows;
})()))()
