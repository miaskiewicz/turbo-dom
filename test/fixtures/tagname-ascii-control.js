(function(document) {
 const NS='http://www.w3.org/1999/xhtml', host=document.createElement('div');
 const a=document.createElementNS(NS,'aÇ'),b=document.createElementNS(NS,'P:aÇ'),c=document.createElementNS(NS,'p:aÇ');host.append(a,b,c);
 const html=['aÇ','AÇ','aç','P:AÇ','p:aÇ','*'].map(name=>[name,Array.from(host.getElementsByTagName(name),e=>e===a?'a':e===b?'b':'c')]);
 const xml=document.implementation.createDocument(null,'root',null),x=xml.createElementNS(NS,'AbÇ');xml.documentElement.appendChild(x);
 const xmlResult=['AbÇ','ABÇ','abÇ','*'].map(name=>[name,xml.getElementsByTagName(name).length]);
 const docHost=document.createElement('div');document.body.appendChild(docHost);docHost.append(a,b,c);
 const documentResult=['aÇ','AÇ','aç','P:AÇ','p:aÇ'].map(name=>[name,Array.from(document.getElementsByTagName(name),e=>e===a?'a':e===b?'b':e===c?'c':'other')]);
 return {html,xml:xmlResult,document:documentResult};
})
