() => {
  const e=document.createElement('div'),ns='urn:a';
  e.setAttributeNS(ns,'p:flag','one');const first=e.getAttributeNodeNS(ns,'flag');
  e.setAttributeNS(ns,'q:flag','two');
  const update=[first===e.getAttributeNodeNS(ns,'flag'),first.name,first.prefix,first.value,e.getAttribute('p:flag'),e.getAttribute('q:flag')];
  const next=document.createAttributeNS(ns,'r:flag');next.value='three';const replaced=e.setAttributeNodeNS(next);
  const replacement=[replaced===first,first.ownerElement===null,next.ownerElement===e,next.name,e.getAttributeNS(ns,'flag')];
  const raw='urn:\ud800';e.setAttributeNS(raw,'p:x','\ud800A');const a=e.getAttributeNodeNS(raw,'x');e.setAttributeNS(raw,'q:x','\udc00B');
  return [update,replacement,[a===e.getAttributeNodeNS(raw,'x'),a.name,a.value.charCodeAt(0),a.value.charCodeAt(1)]];
}
