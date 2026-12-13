(() => {
 const svg='http://www.w3.org/2000/svg', r=document.createElementNS(svg,'rect'), l=r.width.baseVal, a=r.width.animVal;
 const attempt=f=>{try { return {value:f()}; }catch(e){return {error:e.name};}};
 const result={};
 for (const raw of ['nonsense','', ' 12 px ', 'NaN', '-3px', '1e50px','5%', '1em']) {
   r.setAttribute('width',raw); result[raw]={unit:l.unitType, string:l.valueAsString, value:attempt(()=>l.value), units:l.valueInSpecifiedUnits};
 }
 result.animBadString=attempt(()=>{a.valueAsString='bad';});
 result.animBadUnit=attempt(()=>a.newValueSpecifiedUnits(0,5));
 result.animBadFloat=attempt(()=>{a.value=Infinity});
 r.setAttribute('width','7');result.numberUnit=[l.unitType,l.valueAsString,l.value];
 r.setAttribute('width','5%');result.percentWrite=attempt(()=>{l.value=20});
 result.symbol=attempt(()=>{l.valueAsString=Symbol('x')});
 result.missingConvert=attempt(()=>l.convertToSpecifiedUnits());
 r.setAttribute('width','10px');result.convertPercent=attempt(()=>l.convertToSpecifiedUnits(2));
 result.foreignSVG=attempt(()=>Object.getOwnPropertyDescriptor(SVGRectElement.prototype,'width').get.call(document.createElementNS(svg,'circle')));
 result.defaultRectRx=(()=>{r.removeAttribute('rx');const x=r.rx.baseVal;return [x.unitType,x.valueAsString,x.value]})();
 return JSON.stringify(result);
})()
