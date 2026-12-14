(()=>{
  const parse=(source,type)=>new DOMParser().parseFromString(source, type);
  const xml=parse('<div xmlns="http://www.w3.org/1999/xhtml"/>','application/xml'),x=xml.documentElement,h=document.createElement('div'),out={};
  out.html=[h.toggleAttribute('HIDDEN'),h.getAttributeNS(null,'hidden'),h.getAttributeNS(null,'HIDDEN')];
  out.xml=[x.toggleAttribute('HIDDEN'),x.getAttributeNS(null,'HIDDEN'),x.getAttributeNS(null,'hidden')];
  const xhtml=parse('<div xmlns="http://www.w3.org/1999/xhtml"/>','application/xhtml+xml').documentElement;
  out.xhtml=[xhtml.toggleAttribute('HIDDEN'),xhtml.getAttributeNS(null,'HIDDEN'),xhtml.getAttributeNS(null,'hidden')];
  document.adoptNode(x);out.adoptHtml=[x.toggleAttribute('UPPER'),x.getAttributeNS(null,'upper'),x.getAttributeNS(null,'UPPER')];
  xml.adoptNode(x);out.adoptXml=[x.toggleAttribute('MIXED'),x.getAttributeNS(null,'MIXED'),x.getAttributeNS(null,'mixed')];
  out.surrogate=[x.toggleAttribute('\ud800'),x.getAttributeNS(null,'\ud800'),x.getAttributeNames().at(-1).charCodeAt(0)];
  const xml2=parse('<div xmlns="http://www.w3.org/1999/xhtml"/>','application/xml'),x2=xml2.documentElement,h2=document.createElement('div');
  const htmlToXml={toString(){xml2.adoptNode(h2);return 'MIXED'}},xmlToHtml={toString(){document.adoptNode(x2);return 'UPPER'}};
  const a=h2.toggleAttribute(htmlToXml),b=x2.toggleAttribute(xmlToHtml);
  out.htmlToXml=[a,h2.getAttributeNS(null,'MIXED'),h2.getAttributeNS(null,'mixed'),h2.ownerDocument===xml2];
  out.xmlToHtml=[b,x2.getAttributeNS(null,'upper'),x2.getAttributeNS(null,'UPPER'),x2.ownerDocument===document];
  return out;
})()
