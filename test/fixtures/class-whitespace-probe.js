function probe(document) {
 const root=document.createElement('div'),a=document.createElement('i'),b=document.createElement('b'),out=[];a.className='a\u00a0b\u000bc';b.className='a\tb';root.append(a,b);document.body.append(root);
 for(const q of ['',' ','a','b','a\u00a0b\u000bc','a\u00a0b','a\tb','\u000b','a\u000b'])out.push([q,Array.from(root.getElementsByClassName(q)).map(n=>n.localName)]);
 const collection=root.getElementsByClassName('a');out.push(['live0',collection.length]);a.className='a';out.push(['live1',collection.length]);b.className='z';out.push(['live2',collection.length]);
 for(const value of [undefined,null,42,Symbol('x')]){try{out.push(['convert',typeof value,root.getElementsByClassName(value).length]);}catch(e){out.push(['convert',typeof value,e.name]);}}
 let calls=0;const dynamic={toString(){calls++;return calls===1?'a':'z';}};out.push(['objects',document.getElementsByClassName(dynamic).length,document.getElementsByClassName(dynamic).length,calls]);
 try{root.getElementsByClassName();out.push(['missing','ok']);}catch(e){out.push(['missing',e.name]);}
 root.remove();return out;
}
