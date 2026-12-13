(() => {
 const iframe = document.createElement('iframe'); document.body.appendChild(iframe);
 const child = iframe.contentWindow, svg = 'http://www.w3.org/2000/svg';
 const rect = child.document.createElementNS(svg,'rect'); rect.setAttribute('width','24px');
 const parentGet = Object.getOwnPropertyDescriptor(SVGRectElement.prototype,'width').get;
 const childGet = Object.getOwnPropertyDescriptor(child.SVGRectElement.prototype,'width').get;
 const parentValue = Object.getOwnPropertyDescriptor(SVGLength.prototype,'value').get;
 const parentBase = Object.getOwnPropertyDescriptor(SVGAnimatedLength.prototype,'baseVal').get;
 const first=parentGet.call(rect), second=childGet.call(rect), length=parentBase.call(first);
 const attempt = fn => {try{return {value:fn()}}catch(e){return {error:e.name}}};
 const result={same:first===second, childAnimated:first instanceof child.SVGAnimatedLength,
  parentAnimated:first instanceof SVGAnimatedLength, childLength:length instanceof child.SVGLength,
  parentLength:length instanceof SVGLength, borrowed:attempt(()=>parentValue.call(length)),
  borrowedBaseSame:parentBase.call(second)===length};
 const late=child.document.createElementNS(svg,'rect'); late.setAttribute('width','9px');
 document.adoptNode(late); const lateValue=parentGet.call(late);
 result.adoptBeforeFirst=[lateValue instanceof child.SVGAnimatedLength,lateValue===childGet.call(late),parentValue.call(lateValue.baseVal)];
 const own=document.createElementNS(svg,'rect'); own.setAttribute('width','8px'); const reversed=childGet.call(own);
 const childValue=Object.getOwnPropertyDescriptor(child.SVGLength.prototype,'value').get;
 result.reverse=[reversed instanceof SVGAnimatedLength,reversed===parentGet.call(own),childValue.call(reversed.baseVal)];
 document.adoptNode(rect); result.adopt=[parentGet.call(rect)===first,parentValue.call(length),rect.ownerDocument===document];
 iframe.remove(); result.removed=[parentValue.call(length),parentGet.call(rect)===first];
 result.fake=attempt(()=>parentValue.call(Object.create(child.SVGLength.prototype)));
 return JSON.stringify(result);
})()
