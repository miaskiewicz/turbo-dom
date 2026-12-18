function probe(document){
 const xml=document.implementation.createDocument(null,null);const out=[];
 const names=['','a','A','a:b','a:b:c',':','\\',"'",'"','0','0:a','~','^','a^b',' ','a b','\t','a\tb','\n','\u0000','a\u0000b','/','a/b','>','a>b','<','a<b','=','a=b','\u0001','\u000b','\u007f','\u00a0','\u00e9','\u00c9','\u0130','\u03a3','\ud800','\ufffd'];
 for(const name of names)for(const [kind,doc] of [['html',document],['xml',xml]]){try{const a=doc.createAttribute(name);out.push([kind,name,'ok',a.name,a.localName,a.namespaceURI,a.prefix]);}catch(e){out.push([kind,name,e.name]);}}
 for(const [kind,doc] of [['html',document],['xml',xml]])for(const value of [undefined,null,12,Symbol('x')]){try{const a=doc.createAttribute(value);out.push([kind,typeof value,'value',a.name]);}catch(e){out.push([kind,typeof value,'value',e.name]);}}
 const long='A'.repeat(100000)+'É';for(const [kind,doc] of [['html',document],['xml',xml]]){const a=doc.createAttribute(long);out.push(['long',kind,a.name.length,a.name.slice(0,2),a.name.slice(-2)]);}
 let calls=0;try{Document.prototype.createAttribute.call({}, {toString(){calls++;return 'x'}});}catch(e){out.push(['brand',e.name,calls]);}
 try{document.createAttribute();}catch(e){out.push(['missing',e.name]);}
 return out;
}
