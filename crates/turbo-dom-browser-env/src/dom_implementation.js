(function () {
  'use strict';
  const g=globalThis,native=g.__domImplementationNative;delete g.__domImplementationNative;
  const make=__tsNs.makeNativeFunction, define=Object.defineProperty,apply=Reflect.apply,setPrototype=Object.setPrototypeOf,getPrototype=Object.getPrototypeOf;
  const TypeErrorValue=TypeError,StringValue=String,Exception=__tsNs.DOMException,regexTest=RegExp.prototype.test,regexExec=RegExp.prototype.exec,stringSlice=String.prototype.slice;
  const string=value=>{if(typeof value==='symbol')throw new TypeErrorValue('Cannot convert a Symbol value to a string');return StringValue(value);};
  const type=Object.getOwnPropertyDescriptor(Node.prototype,'nodeType').get;
  const namespaceXML='http://www.w3.org/XML/1998/namespace',namespaceXMLNS='http://www.w3.org/2000/xmlns/';
  // Current DOM keeps the full remainder after the first colon.
  // The recorded Chrome path keeps its strict split (turbo-dom#57).
  // Both paths validate characters before namespace bindings.
  const stringIndexOf=String.prototype.indexOf,stringSplit=String.prototype.split,forbidden=/[\0\t\n\f\r />]/,asciiAlpha=/^[A-Za-z]$/,looseStart=/^(?:[_:]|[^\0-\x7f])$/,strictRest=/[\0-\x2c\x2f\x3b-\x40\x5b-\x5e\x60\x7b-\x7f]/;
  for(const pattern of [forbidden,asciiAlpha,looseStart,strictRest])define(pattern,'exec',{__proto__:null,value:regexExec});
  // The element-name character rules over the split prefix / local name.
  function invalidCharacters(prefix,local) {
    if(prefix!==null&&(prefix===''||apply(regexTest,forbidden,[prefix]))||local===''||apply(regexTest,forbidden,[local]))return true;
    const first=local[0],rest=apply(stringSlice,local,[1]);
    return !apply(regexTest,asciiAlpha,[first])&&(!apply(regexTest,looseStart,[first])||apply(regexTest,strictRest,[rest]));
  }
  function invalidNamespace(namespace,prefix,effective) {
    return prefix!==null&&!namespace||prefix==='xml'&&namespace!==namespaceXML||(effective==='xmlns'||prefix==='xmlns')&&namespace!==namespaceXMLNS||namespace===namespaceXMLNS&&effective!=='xmlns'&&prefix!=='xmlns';
  }
  function qualified(namespace,name,standard) {
    const parts=apply(stringSplit,name,[':']);
    const prefix=parts.length>1?parts[0]:null,local=parts.length>1?(standard?apply(stringSlice,name,[apply(stringIndexOf,name,[':'])+1]):parts[1]):name;
    if(invalidCharacters(prefix,local)){
      const reason=prefix===''?'an empty namespace prefix':local===''&&prefix!==null&&!apply(regexTest,forbidden,[prefix])?'an empty local name':null;
      if(reason!==null)throw new Exception("Failed to execute 'createDocument' on 'DOMImplementation': The qualified name provided ('"+name+"') has "+reason+'.','InvalidCharacterError');
      throw new Exception('Invalid qualified name','InvalidCharacterError');
    }
    const effective=!standard&&parts.length>2?prefix+':'+local:name;
    if(invalidNamespace(namespace,prefix,effective))throw new Exception("Failed to execute 'createDocument' on 'DOMImplementation': The namespace URI provided ('"+(namespace===null?'':namespace)+"') is not valid for the qualified name provided ('"+name+"').",'NamespaceError');
    return effective;
  }

  const DOMImplementation=make(function(){throw new TypeErrorValue('Illegal constructor');},'DOMImplementation',0,true,true);
  const prototype=DOMImplementation.prototype;
  define(prototype,Symbol.toStringTag,{__proto__:null,value:'DOMImplementation',configurable:true});
  function method(name,length,implementation){define(prototype,name,{__proto__:null,value:make(implementation,name,length),writable:true,enumerable:true,configurable:true});}
  method('createDocumentType',3,function(name,publicId,systemId){
    native('check',this);if(arguments.length<3)throw new TypeErrorValue('createDocumentType requires 3 arguments');
    name=string(name);publicId=string(publicId);systemId=string(systemId);
    for(let index=0;index<name.length;index++){
      const character=name[index];
      if(character==='\0'||character==='>'||character==='\t'||character==='\n'||character==='\f'||character==='\r'||character===' ')throw new Exception('Invalid doctype name','InvalidCharacterError');
    }
    return native('doctype',this,name,publicId,systemId);
  });
  method('createDocument',2,function(namespace,name,doctype){
    native('check',this);if(arguments.length<2)throw new TypeErrorValue('createDocument requires 2 arguments');
    namespace=namespace==null?null:string(namespace);if(namespace==='')namespace=null;
    name=name===null?'':string(name);
    if(doctype!=null&&apply(type,doctype,[])!==10)throw new TypeErrorValue('The value is not a DocumentType');
    // DOM-DEVIATION:create-document-qualified-name: Chrome truncates after the second name part.
    if(name)name=qualified(namespace,name,native('standardQualifiedName',this));
    const document=native('xml',this,namespace,name,doctype==null?null:doctype);
    return document;
  });
  method('createHTMLDocument',0,function(title){
    native('check',this);const supplied=title!==undefined;
    return native('html',this,supplied,supplied?string(title):'');
  });
  method('hasFeature',0,function(){native('check',this);return true;});
  delete prototype.constructor;
  define(prototype,'constructor',{__proto__:null,value:DOMImplementation,writable:true,configurable:true});
  define(DOMImplementation,'prototype',{__proto__:null,writable:false});
  define(g,'DOMImplementation',{__proto__:null,value:DOMImplementation,writable:true,configurable:true});
  define(Document.prototype,'implementation',{__proto__:null,get:make(function(){return native('implementation',this,prototype);},'get implementation',0),enumerable:true,configurable:true});
  if(Object.hasOwn(g.document,'implementation'))delete g.document.implementation;
  for(const [name,operation] of [['contentType','contentType'],['URL','url'],['documentURI','url'],['defaultView','view'],['characterSet','encoding'],['charset','encoding'],['inputEncoding','encoding']]) {
    define(Document.prototype,name,{__proto__:null,get:make(function(){return native(operation,this);},'get '+name,0),enumerable:true,configurable:true});
    if(Object.hasOwn(g.document,name))delete g.document[name];
  }
  __tsNs.setNamedMapDocumentTypeReader(document=>native('contentType',document));
  delete __tsNs.setNamedMapDocumentTypeReader;
  define(Node.prototype,'baseURI',{__proto__:null,get:make(function(){return native('baseURI',this);},'get baseURI',0),enumerable:true,configurable:true});
  const viewGetter=Object.getOwnPropertyDescriptor(Document.prototype,'defaultView').get;
  const locationGet=make(function(){const view=apply(viewGetter,this,[]);return view===null?null:view.location;},'get location',0);
  const locationSet=make(function(value){const location=apply(locationGet,this,[]);if(location===null)throw new TypeErrorValue('The attribute value is not an object');location.href=value;},'set location',1);
  define(__tsNs,'installInertDocumentLocation',{__proto__:null,value:function(document){define(document,'location',{__proto__:null,get:locationGet,set:locationSet,enumerable:true,configurable:false});},configurable:true});
  const contextDocument=g.document,documentPrototype=Document.prototype;
  const DocumentConstructor=make(function(){
    if(!new.target)throw new TypeErrorValue("Please use the new operator");
    const implementation=native('implementation',contextDocument,prototype);
    const document=native('xml',implementation,null,'',null),target=new.target.prototype;
    setPrototype(document,target!==null&&(typeof target==='object'||typeof target==='function')?target:documentPrototype);
    native('clonePrototype',document,documentPrototype);
    return document;
  },'Document',0,true,true);
  DocumentConstructor.prototype=documentPrototype;setPrototype(DocumentConstructor,Node);
  define(documentPrototype,'constructor',{__proto__:null,value:DocumentConstructor,writable:true,configurable:true});
  define(DocumentConstructor,'prototype',{__proto__:null,writable:false});
  define(g,'Document',{__proto__:null,value:DocumentConstructor,writable:true,configurable:true});
  setPrototype(HTMLDocument,DocumentConstructor);
  const createComment=Document.prototype.createComment,createText=Document.prototype.createTextNode,createFragment=Document.prototype.createDocumentFragment;
  function nodeConstructor(name,parent,factory){
    const instancePrototype=g[name].prototype;
    const Constructor=make(function(data){
      if(!new.target)throw new TypeErrorValue("Please use the new operator");
      const node=apply(factory,contextDocument,name==='Text'||name==='Comment'?[data===undefined?'':string(data)]:[]),target=new.target.prototype;
      setPrototype(node,target!==null&&(typeof target==='object'||typeof target==='function')?target:instancePrototype);
      return node;
    },name,0,true,true);
    Constructor.prototype=instancePrototype;setPrototype(Constructor,parent);
    define(instancePrototype,'constructor',{__proto__:null,value:Constructor,writable:true,configurable:true});
    define(Constructor,'prototype',{__proto__:null,writable:false});
    define(g,name,{__proto__:null,value:Constructor,writable:true,configurable:true,enumerable:false});
    return Constructor;
  }
  const OldText=Text,TextConstructor=nodeConstructor('Text',CharacterData,createText);
  if(getPrototype(CDATASection)===OldText)setPrototype(CDATASection,TextConstructor);
  nodeConstructor('Comment',CharacterData,createComment);
  const OldFragment=DocumentFragment,Fragment=nodeConstructor('DocumentFragment',Node,createFragment);
  if(getPrototype(ShadowRoot)===OldFragment)setPrototype(ShadowRoot,Fragment);

  const XMLDocument=make(function(){throw new TypeErrorValue('Illegal constructor');},'XMLDocument',0,true,true);
  setPrototype(XMLDocument,Document);setPrototype(XMLDocument.prototype,Document.prototype);
  define(XMLDocument.prototype,Symbol.toStringTag,{__proto__:null,value:'XMLDocument',configurable:true});
  define(XMLDocument,'prototype',{__proto__:null,writable:false});
  define(g,'XMLDocument',{__proto__:null,value:XMLDocument,writable:true,configurable:true});
  const xmlPrototype=XMLDocument.prototype;
  native('register',g,which=>which===0?prototype:xmlPrototype);
  for(const [prototype,name] of [[Node.prototype,'nodeName'],[Element.prototype,'tagName']]) {
    const descriptor=Object.getOwnPropertyDescriptor(prototype,name),original=descriptor.get;
    descriptor.get=make(function(){const qualified=native('qualifiedName',this);return qualified===undefined?apply(original,this,[]):qualified;},'get '+name,0);
    define(prototype,name,descriptor);
  }
})();
