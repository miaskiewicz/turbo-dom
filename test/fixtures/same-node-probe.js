function probe(document,other){
 const node=document.createElement('i'),text=document.createTextNode('x'),attr=document.createAttribute('x'),frag=document.createDocumentFragment(),out=[];
 for(const a of [node,text,attr,frag,document])for(const b of [node,text,attr,frag,document,null,undefined])out.push(a.isSameNode(b));
 let traps=0;const proxy=new Proxy(node,{get(){traps++;throw Error('guest')},getPrototypeOf(){traps++;throw Error('guest')}});
 for(const action of [()=>node.isSameNode(),()=>node.isSameNode(1),()=>node.isSameNode(proxy),()=>document.defaultView.Node.prototype.isSameNode.call({},node),()=>document.defaultView.Node.prototype.isSameNode.call(proxy,node)]){try{action();out.push(['error','none']);}catch(e){out.push(['error',e.name]);}}
 out.push(['traps',traps]);const foreign=other.createElement('i');out.push(['realm',foreign.isSameNode(foreign),node.isSameNode(foreign),other.defaultView.Node.prototype.isSameNode.call(node,node)]);
 const d=Object.getOwnPropertyDescriptor(document.defaultView.Node.prototype,'isSameNode');out.push(['shape',d.enumerable,d.configurable,d.writable,document.defaultView.Node.prototype.isSameNode.length]);return out;
}
