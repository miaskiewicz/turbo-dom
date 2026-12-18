function probe(document) {
  const out = [], bounds = range => [range.startOffset, range.endOffset, range.collapsed];
  const run = fn => { try { return fn(); } catch (error) { return error.name; } };
  for (const tag of ['input', 'textarea']) {
    const sample = document.createElement(tag), method = sample.createValueRange;
    const spoof = document.createElement('div');
    Object.defineProperties(spoof, {localName:{value:tag}, __ns:{value:''}});
    const foreign = document.createElementNS('http://www.w3.org/2000/svg', tag);
    Object.defineProperties(foreign, {localName:{value:tag}, __ns:{value:''}});
    const wrong = document.createElement(tag === 'input' ? 'textarea' : 'input');
    for (const [name, receiver] of [['div',spoof], ['foreign',foreign], ['prototype',Object.create(Object.getPrototypeOf(sample))], ['proxy',new Proxy(sample,{})], ['other control',wrong]]) {
      out.push([tag, name, run(() => method.call(receiver, 0, 0).startOffset)]);
    }
    for (const poison of ['name', 'getters']) {
      const control = document.createElement(tag); control.value = 'abcdef';
      const first = control.createValueRange(1, 4); let calls = 0;
      if (poison === 'name') Object.defineProperties(control, {localName:{value:'div'}, __ns:{value:'svg'}});
      else Object.defineProperties(control, {localName:{get(){calls++;throw Error('guest tag');}}, __ns:{get(){calls++;throw Error('guest namespace');}}});
      out.push([tag, poison, run(() => {
        const second = method.call(control, 2, 5);
        control.setRangeText('X', 2, 3);
        const span = document.createElement('span'); span.setAttribute('x', 'y');
        document.body.append(span); span.remove();
        const result = [control.value, bounds(first), bounds(second), calls];
        first.disconnect(); second.disconnect(); return result;
      })]);
    }
    const outer = document.createElement('div'), inner = document.createElement('div'), control = document.createElement(tag);
    control.value = 'abcdef'; inner.append(control); outer.append(inner); document.body.append(outer);
    const range = control.createValueRange(1, 4); let calls = 0;
    Object.defineProperties(control, {parentNode:{get(){calls++;throw Error('guest parent');}}, __isShadowRoot:{get(){calls++;throw Error('guest shadow');}}, host:{get(){calls++;throw Error('guest host');}}});
    out.push([tag, 'ancestor replacement', run(() => { outer.textContent = ''; return [bounds(range), calls]; })]);
    range.disconnect(); outer.remove();
  }
  const host = document.createElement('div'), shadow = host.attachShadow({mode:'closed'}), control = document.createElement('input');
  control.value = 'abcd'; shadow.append(control); document.body.append(host);
  const range = control.createValueRange(1, 3); let calls = 0;
  Object.defineProperties(shadow, {host:{get(){calls++;throw Error('guest host');}}, __isShadowRoot:{get(){calls++;throw Error('guest shadow');}}});
  out.push(['private shadow edge', run(() => { host.remove(); return [bounds(range), calls]; })]);
  range.disconnect(); return out;
}
