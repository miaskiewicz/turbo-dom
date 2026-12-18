(() => {
  const r = document.createElementNS('http://www.w3.org/2000/svg','rect');
  const a = r.width, x = a.baseVal, anim = a.animVal;
  const attempt = f => { try { return {value:f()}; } catch(e) { return {error:e.name}; } };
  const read = l => ({unitType:l.unitType, value:attempt(()=>l.value), inUnits:l.valueInSpecifiedUnits, string:l.valueAsString});
  const result = {same:a===r.width,baseSame:x===a.baseVal,animSame:anim===a.animVal,baseAnimSame:x===anim, own:Object.keys(x), initial:read(x), animInitial:read(anim), animWrite:attempt(()=>{anim.value=2;return anim.value;})};
  r.setAttribute('width','12px'); result.attrPx=read(x); result.animPx=read(anim);
  x.valueInSpecifiedUnits=3;result.setUnits=[r.getAttribute('width'),read(x)];
  x.value=96;result.setValue=[r.getAttribute('width'),read(x)];
  x.valueAsString='2.54cm';result.cm=[r.getAttribute('width'),read(x)];
  x.convertToSpecifiedUnits(SVGLength.SVG_LENGTHTYPE_IN);result.convert=[r.getAttribute('width'),read(x)];
  x.newValueSpecifiedUnits(SVGLength.SVG_LENGTHTYPE_PT,72);result.newUnits=[r.getAttribute('width'),read(x)];
  result.badString=attempt(()=>{x.valueAsString='garbage';return r.getAttribute('width');});
  result.badUnits=attempt(()=>x.newValueSpecifiedUnits(0,5));
  result.nonfinite=attempt(()=>{x.value=Infinity});
  result.brand=attempt(()=>Object.getOwnPropertyDescriptor(SVGLength.prototype,'value').get.call({}));
  r.setAttribute('width','25%');result.percent=read(x);
  return JSON.stringify(result);
})()
