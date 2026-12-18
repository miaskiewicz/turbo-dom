(function(document) {
 const html=document,xml=html.implementation.createDocument(null,'root',null),host=html.createElement('div');
 host.appendChild(html.createElementNS('http://www.w3.org/1999/xhtml','abÇ'));
 const live=host.getElementsByTagName('ABÇ'),htmlFirst=[live.length];xml.adoptNode(host);htmlFirst.push(live.length);html.adoptNode(host);htmlFirst.push(live.length);
 const xmlHost=xml.createElement('div');xmlHost.appendChild(xml.createElementNS('http://www.w3.org/1999/xhtml','abÇ'));
 const xmlLive=xmlHost.getElementsByTagName('ABÇ'),xmlFirst=[xmlLive.length];html.adoptNode(xmlHost);xmlFirst.push(xmlLive.length);
 return {htmlFirst,xmlFirst};
})
