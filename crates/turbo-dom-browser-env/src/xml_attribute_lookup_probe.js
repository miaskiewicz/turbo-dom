(()=>{
  const parse=(source,type)=>new DOMParser().parseFromString(source, type);
  const source='<div xmlns="http://www.w3.org/1999/xhtml"/>',xml=parse(source,'application/xml'),x=xml.documentElement,h=document.createElement('div'),svg=document.createElementNS('http://www.w3.org/2000/svg','svg');
  x.setAttributeNS(null,'NAME','upper');x.setAttributeNS(null,'name','lower');h.setAttributeNS(null,'name','html');svg.setAttributeNS(null,'NAME','svg');
  const read=(node,name)=>[node.getAttribute(name),node.hasAttribute(name),node.getAttributeNode(name)?.value??null];
  const out={html:read(h,'NAME'),xmlUpper:read(x,'NAME'),xmlLower:read(x,'name'),xmlMixed:read(x,'Name'),svg:read(svg,'NAME'),svgMixed:read(svg,'Name')};
  const xhtml=parse(source,'application/xhtml+xml').documentElement;xhtml.setAttributeNS(null,'NAME','xhtml');out.xhtml=read(xhtml,'NAME');out.xhtmlMixed=read(xhtml,'Name');
  x.toggleAttribute('\ud800');out.surrogate=read(x,'\ud800');
  out.htmlToXml=[];out.xmlToHtml=[];
  for(const method of ['getAttribute','hasAttribute','getAttributeNode']){
    const d=parse(source,'application/xml'),html=document.createElement('div'),foreign=d.documentElement;
    html.setAttributeNS(null,'UPPER','v');foreign.setAttributeNS(null,'lower','v');
    const toXml={toString(){d.adoptNode(html);return 'UPPER'}},toHtml={toString(){document.adoptNode(foreign);return 'LOWER'}};
    const a=html[method](toXml),b=foreign[method](toHtml);
    out.htmlToXml.push(method==='getAttributeNode'?a?.value??null:a);
    out.xmlToHtml.push(method==='getAttributeNode'?b?.value??null:b);
  }
  return out;
})()
