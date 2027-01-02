(() => {
  const rows = [];
  const observe = (name, body) => {
    try { rows.push({ name, value: body() }); }
    catch (error) { rows.push({ name, error: error.name }); }
  };
  const contains = DOMTokenList.prototype.contains;
  const make = value => {
    const element = document.createElement('div');
    element.setAttribute('class', value);
    return element;
  };
  observe('method shape', () => [contains.name, contains.length,
    Object.hasOwn(contains, 'prototype'), Function.prototype.toString.call(contains)]);
  for (const [value, token] of [
    ['', ''], ['one two', 'one'], ['one two', 'two'], ['one two', 'three'],
    ['one two', 'one two'], ['one two', ''], ['one two', ' '],
    ['one\ttwo\nthree\ffour\rfive', 'five'], ['one\vtwo', 'two'],
    ['one\vtwo', 'one\vtwo'], ['é £ ÿ', 'é'], ['é £ ÿ', 'ÿ'],
    ['emoji😀', 'emoji😀'], ['\ud800', '\ud800'], ['\ud800', '�'],
    ['\udc00', '\udc00'], ['one one', 'one'], ['ONE', 'one'], ['ONE', 'ONE'],
    ['x'.repeat(80), 'x'.repeat(80)], ['x'.repeat(80), 'x'.repeat(79)],
  ]) observe('lookup ' + JSON.stringify([value, token]), () => contains.call(make(value).classList, token));
  observe('coercion reads current tokens', () => {
    const element = make('old'), list = element.classList;
    const value = list.contains({ toString() { element.className = 'new'; return 'new'; } });
    return [value, list.value];
  });
  observe('coercion can remove token', () => {
    const element = make('old'), list = element.classList;
    const value = list.contains({ toString() { element.removeAttribute('class'); return 'old'; } });
    return [value, list.value];
  });
  observe('coercion can adopt owner', () => {
    const element = make('old'), list = element.classList, doc = document.implementation.createHTMLDocument('');
    const value = list.contains({ toString() { doc.adoptNode(element); element.className = 'new'; return 'new'; } });
    return [value, element.ownerDocument === doc, list.value];
  });
  observe('symbol token', () => make('x').classList.contains(Symbol('x')));
  observe('missing token', () => make('undefined').classList.contains());
  observe('undefined token', () => make('undefined').classList.contains(undefined));
  observe('numeric token', () => make('42').classList.contains(42));
  observe('null token', () => make('null').classList.contains(null));
  observe('brand before coercion', () => {
    let calls = 0, error;
    try { contains.call({}, { toString() { calls++; return 'x'; } }); }
    catch (caught) { error = caught.name; }
    return [calls, error];
  });
  observe('forged list brand', () => contains.call(Object.create(DOMTokenList.prototype), 'x'));
  observe('not constructible', () => Reflect.construct(contains, ['x']));
  observe('unused argument not coerced', () => make('one').classList.contains('one', { toString() { throw Error('extra'); } }));
  observe('unrelated namespace class', () => {
    const element = make('one'); element.setAttributeNS('urn:tokens', 'p:class', 'two');
    return [element.classList.contains('one'), element.classList.contains('two')];
  });
  for (const [name, attribute] of [['part', 'part'], ['sandbox', 'sandbox'], ['relList', 'rel']]) {
    observe('borrowed ' + name, () => {
      const element = document.createElement(name === 'sandbox' ? 'iframe' : name === 'relList' ? 'a' : 'div');
      element.setAttribute(attribute, 'one two');
      return [contains.call(element[name], 'one'), contains.call(element[name], 'three')];
    });
  }
  return JSON.stringify(rows);
})()
