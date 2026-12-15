export function probe(w){
 const d=w.document,out={},htmlns='http://www.w3.org/1999/xhtml';
 d.body.innerHTML='<div id="root"><i class="a A"></i><i class="a"></i></div>';
 const root=d.getElementById('root'),snapshot=root.querySelectorAll(':scope > i');out.snapshot={item:typeof snapshot.item,isList:snapshot instanceof w.NodeList,array:Array.isArray(snapshot),same:snapshot===root.querySelectorAll(':scope > i')};
 const detached=d.createElement('i');root.append(detached);out.snapshot.old=snapshot.length;out.snapshot.new=root.querySelectorAll(':scope > i').length;
 const xml=new w.DOMParser().parseFromString('<root><Test><kid/></Test><test/><aB/></root>','application/xml');out.xml=['Test','test','aB','ab','root > Test','root > test','Test > kid','test > kid'].map(s=>[s,xml.querySelectorAll(s).length]);
 const svg=d.createElementNS('http://www.w3.org/2000/svg','linearGradient');root.append(svg);out.svg=['linearGradient','lineargradient','LINEARGRADIENT'].map(s=>[s,root.querySelectorAll(s).length]);
 const odd=d.createElementNS(htmlns,'DiV');root.append(odd);out.htmlNs=['DiV','div','DIV'].map(s=>[s,root.querySelectorAll(s).length]);
 const host=d.createElement('section'),sr=host.attachShadow({mode:'open'});sr.innerHTML='<article><b></b></article>';d.body.append(host);
 out.host=[':host',':host > article',':host(section) > article',':host(div) > article',':scope > article',':host b','section > article'].map(s=>{try{return[s,sr.querySelectorAll(s).length]}catch(e){return[s,e.name]}});
 const q=new w.DOMParser().parseFromString('<html class="A a"><body class="a"><p class="\u212a k"></p></body></html>','text/html');out.quirks={mode:q.compatMode,classes:['A a','a','A','K','\u212a'].map(s=>[s,q.getElementsByClassName(s).length])};
 return out;
}
