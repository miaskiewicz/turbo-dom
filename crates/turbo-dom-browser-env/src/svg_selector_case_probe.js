(()=>{
const ns='http://www.w3.org/2000/svg';const svg=document.createElementNS(ns,'svg');
svg.setAttributeNS('urn:x','x:VIEWBOX','ns');svg.setAttribute('viewBox','Upper');svg.setAttribute('viewbox','lower');document.body.append(svg);
const sels=['[viewbox]','[|viewbox]','[*|viewbox]','[*|viewbox=ns]','[viewbox=Upper]','[viewbox=lower]','[*|viewbox=lower]','[VIEWBOX=upper i]'];
const only=document.createElementNS(ns,'svg');only.setAttribute('viewBox','x');
const results={single:[only.matches('[viewbox]'),only.matches('[viewBox]')],initial:sels.map(q=>svg.matches(q)),query:[document.querySelectorAll('svg[VIEWBOX=Upper]').length]};
svg.removeAttribute('viewBox');results.query.push(document.querySelectorAll('svg[VIEWBOX=Upper]').length);results.removed=sels.map(q=>svg.matches(q));svg.setAttribute('viewBOX','other');results.query.push(document.querySelectorAll('svg[VIEWBOX=Upper]').length);results.readded=sels.map(q=>svg.matches(q));
svg.setAttribute('OddName','\ud800');results.units=[svg.matches('[oddname="\ud800"]'),svg.matches('[oddname="�"]')];
results.names=[['\ud800','�'],['�','\ud800']].map(names=>{const e=document.createElementNS(ns,'svg');for(const n of names)e.setAttribute(n,n==='�'?'r':'s');return ['[�=r]','[�=s]','[*|�=r]','[*|�=s]','[\ud800=r]','[\ud800=s]','[*|\ud800=r]','[*|\ud800=s]'].map(q=>e.matches(q))});
let sheet=document.createElement('style');sheet.textContent='svg[VIEWBOX] { color: rgb(1, 2, 3) }';document.head.append(sheet);results.style=getComputedStyle(svg).color;
const xml=new DOMParser().parseFromString('<root/>','application/xml');xml.documentElement.append(xml.adoptNode(svg));results.xml=[svg.ownerDocument===xml,svg.matches('[VIEWBOX]'),svg.matches('[viewbox]'),svg.matches('[viewBox]')];
document.body.append(document.adoptNode(svg));results.back=[svg.ownerDocument===document,svg.matches('[VIEWBOX]'),svg.matches('[viewbox]'),svg.matches('[viewBox]')];return results;
})()
