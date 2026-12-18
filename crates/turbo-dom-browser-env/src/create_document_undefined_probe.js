JSON.stringify((()=>{
  const impl=document.implementation;
  const cases=[[null,undefined,null],[undefined,undefined,null],[undefined,undefined,undefined],[null,null,null],[null,'',null]];
  return cases.map(args=>{const doc=impl.createDocument(...args);return [doc.documentElement?.localName??null,doc.documentElement?.namespaceURI??null,doc.childNodes.length]});
})())
