// Document.createAttribute case depends on the receiver document's type.
(async () => JSON.stringify((() => {
  const docs=[['html',document],['html-created',document.implementation.createHTMLDocument('')],['xml-created',document.implementation.createDocument(null,null)],['xml-created-null',document.implementation.createDocument(null,null,null)],['xml-parsed',new DOMParser().parseFromString('<root/>','application/xml')],['xhtml-parsed',new DOMParser().parseFromString('<html xmlns="http://www.w3.org/1999/xhtml"/>','application/xhtml+xml')]];
  docs.push(['xml-clone',docs[2][1].cloneNode(true)]);
  const rows=[];
  for(const [kind,doc] of docs) for(const name of ['X','TITLE','invalid^Name','ÅBC','x:Y',null,undefined,'','a b','a/b']) {
    try {const attr=doc.createAttribute(name);const value=attr.value,nodeValue=attr.nodeValue,textContent=attr.textContent;rows.push([kind,String(name),attr.name,attr.localName,attr.namespaceURI,attr.prefix,attr.ownerElement===null,attr.ownerDocument===doc,value,nodeValue,textContent]);}
    catch(e){rows.push([kind,String(name),e.name]);}
  }
  const borrowed=document.createAttribute;
  for(const [kind,doc] of docs) {
    Object.defineProperty(doc,'contentType',{configurable:true,get(){throw new Error('guest contentType read')}});
    for(const mode of ['direct','borrowed']) {
      try {const attr=mode==='direct'?doc.createAttribute('UPPER'):borrowed.call(doc,'UPPER');rows.push([kind,mode,attr.name,attr.ownerDocument===doc]);}
      catch(e){rows.push([kind,mode,e.name]);}
    }
  }
  for(const [kind,doc] of docs) {
    const name={toString(){Object.defineProperty(doc,'contentType',{configurable:true,value:kind.startsWith('html')?'application/xml':'text/html'});return 'MiXeD';}};
    try {const attr=borrowed.call(doc,name);rows.push([kind,'coercion-mutation',attr.name,attr.ownerDocument===doc]);}catch(e){rows.push([kind,'coercion-mutation',e.name]);}
  }
  return rows;
})()))()
