(() => {
  const svgNS = 'http://www.w3.org/2000/svg';
  const rect = document.createElementNS(svgNS, 'rect');
  const value = rect.width.baseVal;
  const attempt = fn => { try { return {value:fn()}; } catch(e) { return {error:e.name}; } };
  const attrs = Object.getOwnPropertyDescriptor(SVGRectElement.prototype, 'width');
  const r = {
    ownAnimated: Object.keys(rect.width),
    ownLength: Object.keys(value),
    badOwner: attempt(() => attrs.get.call(document.createElement('div'))),
    badAnimated: attempt(() => Object.getOwnPropertyDescriptor(SVGAnimatedLength.prototype,'baseVal').get.call({})),
    badLength: attempt(() => Object.getOwnPropertyDescriptor(SVGLength.prototype,'valueAsString').get.call({})),
    missing: attempt(() => value.newValueSpecifiedUnits(1)),
  };
  rect.setAttribute('width','12px');
  const doc = document.implementation.createHTMLDocument('x');
  doc.adoptNode(rect);
  r.adopt = [value.value, value.valueAsString, value === rect.width.baseVal];
  value.valueInSpecifiedUnits = 13;
  r.afterAdopt = [rect.getAttribute('width'), value.value];
  rect.removeAttribute('width');
  r.removed = [value.value, value.valueAsString];
  const bad = () => { throw new Error('poison'); };
  const saved = [String.prototype.toLowerCase, RegExp.prototype.exec, WeakMap.prototype.get, WeakMap.prototype.set, Number.prototype.toPrecision];
  try {
    String.prototype.toLowerCase = bad; RegExp.prototype.exec = bad; WeakMap.prototype.get = bad;
    WeakMap.prototype.set = bad; Number.prototype.toPrecision = bad;
    r.poison = attempt(() => { value.valueAsString = '2CM'; return [value.unitType,value.value,value.valueAsString]; });
  } finally {
    String.prototype.toLowerCase = saved[0]; RegExp.prototype.exec = saved[1]; WeakMap.prototype.get = saved[2];
    WeakMap.prototype.set = saved[3]; Number.prototype.toPrecision = saved[4];
  }
  return JSON.stringify(r);
})()
