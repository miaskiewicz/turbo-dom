function probe(document, Range) {
 const host=document.createElement('div'), target=document.createElement('span'), text=document.createTextNode('abc');target.append(text);host.append(target);document.body.append(host);
 const range=document.createRange();range.setStart(text,1);range.setEnd(text,2);const getters={};for(const key of ['startContainer','endContainer','startOffset','endOffset']) {let proto=Range.prototype,desc;while(proto && !(desc=Object.getOwnPropertyDescriptor(proto,key)))proto=Object.getPrototypeOf(proto);getters[key]=desc.get;}
 let calls=0;for(const key of Object.keys(getters)) Object.defineProperty(range,key,{configurable:true,get(){calls++;throw Error('guest range')}});
 let result='ok';try{host.removeChild(target)}catch(e){result=e.name}
 const value=[getters.startContainer.call(range)===host,getters.startOffset.call(range),getters.endContainer.call(range)===host,getters.endOffset.call(range)];
 host.remove();return {result,calls,value};
}
