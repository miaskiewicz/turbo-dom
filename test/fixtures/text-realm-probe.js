(function ({a,b}) {
  const out = {}, fail = fn => {try{fn();return null}catch(e){return e.name}};
  const mark = (node, owner) => [node.ownerDocument === owner, Object.getPrototypeOf(node) === a.Text.prototype, Object.getPrototypeOf(node) === b.Text.prototype, node.constructor === a.Text, node.constructor === b.Text, node instanceof a.Text, node instanceof b.Text];
  out.constructors = [a.Text !== b.Text, a.Text.prototype.constructor === a.Text, b.Text.prototype.constructor === b.Text, Object.getPrototypeOf(a.Text.prototype) === a.CharacterData.prototype, Object.getPrototypeOf(a.CDATASection.prototype) === a.Text.prototype, Object.getPrototypeOf(a.Text) === a.CharacterData];
  out.conversion = [new a.Text().data,new a.Text(undefined).data,new a.Text(null).data,new a.Text(4).data,fail(()=>new a.Text(Symbol())),fail(()=>a.Text('x'))];
  const text = new a.Text('firstlast'); out.constructed = mark(text,a.document);
  class Sub extends a.Text {} const sub = new Sub('sub'); out.subclass = [sub instanceof Sub,sub instanceof a.Text,sub instanceof b.Text,sub.ownerDocument === a.document,sub.data];
  const cross = Reflect.construct(a.Text,['cross'],b.Text); out.reflect = mark(cross,a.document);
  const xml = a.document.implementation.createDocument(null,'root');
  const cdata = xml.createCDATASection('cdata'); out.cdata = [cdata.constructor === a.CDATASection,Object.getPrototypeOf(cdata) === a.CDATASection.prototype,cdata instanceof a.Text,cdata instanceof b.Text,fail(()=>new a.CDATASection())];
  const makers = [()=>a.document.createTextNode('factory'),()=>new a.Document().createTextNode('document'),()=>a.document.cloneNode().createTextNode('cloneDocument'),()=>xml.createTextNode('xmlDocument'),()=>a.document.implementation.createHTMLDocument().createTextNode('htmlDocument'),()=>new a.DOMParser().parseFromString('<root>parsed</root>','application/xml').documentElement.firstChild,()=>new a.DOMParser().parseFromString('<p>parsed</p>','text/html').body.firstChild.firstChild,()=>{const t=a.document.createElement('template');t.innerHTML='template';return t.content.firstChild},()=>{const e=a.document.createElement('i');e.append('append');return e.firstChild}];
  out.factories = makers.map(fn=>{const n=fn();return [n.constructor===a.Text,Object.getPrototypeOf(n)===a.Text.prototype,n instanceof b.Text]});
  out.factoryDocuments = [new a.Document().constructor===a.Document,xml.constructor===a.XMLDocument,xml instanceof a.Document,new a.DOMParser().constructor===a.DOMParser];
  const oldPrototype=Object.getPrototypeOf(text); b.document.adoptNode(text); out.adopt = [mark(text,b.document),Object.getPrototypeOf(text)===oldPrototype];
  out.clone = mark(text.cloneNode(),b.document);
  out.import = mark(b.document.importNode(text),b.document);
  out.split = mark(text.splitText(5),b.document);
  const cdataPrototype=Object.getPrototypeOf(cdata);b.document.adoptNode(cdata);const cdClone=cdata.cloneNode();out.cdataAdopt = [Object.getPrototypeOf(cdata)===cdataPrototype,cdata.constructor===a.CDATASection,cdClone.constructor===a.CDATASection,cdClone.constructor===b.CDATASection,cdClone instanceof b.Text];
  const construct = Reflect.construct; try{Reflect.construct=()=>{throw Error('guest')};out.constructOverride=fail(()=>new a.Text('x'));}finally{Reflect.construct=construct}
  return out;
});
