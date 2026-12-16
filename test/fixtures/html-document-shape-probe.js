(function probe(w) {
  const doc=w.document,ctor=w.HTMLDocument;
  const xml=new w.DOMParser().parseFromString('<root/>','application/xml');
  const template=doc.createElement('template');template.innerHTML='<i>text</i>';
  let illegal=false;try{new ctor()}catch(error){illegal=error.name==='TypeError'}
  return {
    rootName:doc.constructor.name,
    distinct:ctor!==w.Document,
    constructorName:ctor.name,
    plainDocumentName:new w.Document().constructor.name,
    rootPrototype:Object.getPrototypeOf(doc)===ctor.prototype,
    parentPrototype:Object.getPrototypeOf(ctor.prototype)===w.Document.prototype,
    constructorParent:Object.getPrototypeOf(ctor)===w.Document,
    prototypeKeys:Reflect.ownKeys(ctor.prototype).map(String),
    illegal,
    createdName:doc.implementation.createHTMLDocument().constructor.name,
    parsedName:new w.DOMParser().parseFromString('<p>x','text/html').constructor.name,
    cloneName:doc.cloneNode().constructor.name,
    templateName:template.content.ownerDocument.constructor.name,
    xmlName:xml.constructor.name,
    rootInstance:doc instanceof ctor,
    plainNotHtml:!(new w.Document() instanceof ctor),
    xmlNotHtml:!(xml instanceof ctor),
  };
})
