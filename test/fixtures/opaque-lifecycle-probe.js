function probe(document) {
  const out = [], bounds = r => [r.startOffset, r.endOffset, r.collapsed];
  for (const tag of ['input', 'textarea']) {
    const form = document.createElement('form'), el = document.createElement(tag);
    el.defaultValue = 'abcdef'; form.append(el); document.body.append(form);
    const a = el.createValueRange(1, 4), b = el.createValueRange(3, 6);
    el.setRangeText('XY', 2, 4); out.push([tag, 'overlap', el.value, bounds(a), bounds(b)]);
    el.defaultValue = 'new default'; out.push([tag, 'dirty default', bounds(a), bounds(b)]);
    form.reset(); out.push([tag, 'reset', el.value, bounds(a), bounds(b)]);
    const c = el.createValueRange(1, 4); el.defaultValue = 'revised'; out.push([tag, 'clean default', el.value, bounds(c)]);
    const d = el.createValueRange(1, 3); form.textContent = ''; out.push([tag, 'parent textContent', bounds(d)]);
    const e = el.createValueRange(0, 3); document.implementation.createHTMLDocument().adoptNode(el); out.push([tag, 'detached adoption', bounds(e)]);
    form.remove();
  }
  const input = document.createElement('input'); input.value = 'abcd';
  const a = input.createValueRange(1, 3); input.setAttributeNS('urn:test', 'type', 'color'); out.push(['namespaced type', bounds(a)]);
  input.type = 'TEXT'; out.push(['same normalized type', bounds(a)]);
  input.type = 'search'; out.push(['new type', bounds(a)]);
  const b = input.createValueRange(1, 3); input.removeAttributeNS(null, 'type'); out.push(['removed type', bounds(b)]);
  const c = input.createValueRange(1, 3); c.__startOffset = 100; c.__endOffset = 100; input.__opaqueRanges = [];
  input.setRangeText('X', 0, 1); out.push(['own state poison', bounds(c)]);
  const reentered = input.createValueRange({valueOf(){input.value = 'abcdefgh'; return 4;}}, {valueOf(){return 7;}});
  out.push(['reentered conversion', bounds(reentered)]);
  const rects = reentered.getClientRects(); out.push(['detached geometry', Object.prototype.toString.call(rects), rects.length, rects.item(0), [...rects].length, reentered.getBoundingClientRect().toJSON()]);
  const listPrototype = Object.getPrototypeOf(rects);
  const listLength = Object.getOwnPropertyDescriptor(listPrototype, 'length').get;
  const invalidListCalls = [() => rects.item(), () => listLength.call({}), () => listPrototype.item.call({}, 0), () => listPrototype[Symbol.iterator].call({})];
  out.push(['rect-list receiver and required index', invalidListCalls.map(call => {try {call(); return 'accepted';} catch (error) {return error.name;}})]);
  const borrowed = listPrototype[Symbol.iterator].call({0:'first', 2:'third', length:3});
  out.push(['rect-list generic traversal', listPrototype[Symbol.iterator].name, Object.getOwnPropertyDescriptor(listPrototype, Symbol.iterator).enumerable, Array.from(borrowed, value => value === undefined ? 'missing' : value)]);
  document.body.append(input); reentered.disconnect(); out.push(['disconnected geometry', reentered.getClientRects().length, reentered.getBoundingClientRect().toJSON()]);
  input.remove();
  return out;
}
