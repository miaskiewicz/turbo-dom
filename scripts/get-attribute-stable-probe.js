// Independent Chrome control. Return only JSON-serializable observations.
() => {
  const units = value => value === null ? null : Array.from({length: value.length}, (_, i) => value.charCodeAt(i));
  const attempt = callback => { try { return {value: callback()}; } catch (error) { return {name: error.name, message: error.message}; } };
  const e = document.createElement('div');
  e.innerHTML = '<span DATA-X="parsed"></span>';
  const parsed = e.firstChild;
  const first = parsed.getAttribute('DATA-X');
  let calls = 0;
  const converted = parsed.getAttribute({toString() { calls++; parsed.setAttribute('data-x', 'during'); return 'DATA-X'; }});
  const throwing = attempt(() => parsed.getAttribute({toString() { throw new Error('conversion sentinel'); }}));
  const afterThrow = parsed.getAttribute('data-x');
  const u = String.fromCharCode(0xd800), name = 'data-' + u;
  const loneName = attempt(() => { parsed.setAttribute(name, u + 'a'); return units(parsed.getAttribute(name)); });
  parsed.setAttribute('data-u', u);
  const attr = parsed.getAttributeNode('data-u');
  const initial = units(parsed.getAttribute('data-u'));
  attr.value = 'changed';
  const afterAttrWrite = parsed.getAttribute('data-u');
  parsed.setAttribute('data-u', u + 'z');
  const attrRead = units(attr.value);
  const removed = parsed.removeAttributeNode(attr);
  const removedOwner = removed.ownerElement === null;
  const afterRemove = parsed.getAttribute('data-u');
  parsed.setAttributeNode(attr);
  const afterReattach = units(parsed.getAttribute('data-u'));
  parsed.setAttributeNS('urn:a', 'p:shared', 'first');
  parsed.setAttributeNS('urn:b', 'p:shared', 'second');
  const namespaceBefore = [parsed.getAttribute('p:shared'), parsed.getAttributeNS('urn:a', 'shared'), parsed.getAttributeNS('urn:b', 'shared')];
  parsed.removeAttributeNS('urn:a', 'shared');
  const namespaceAfter = [parsed.getAttribute('p:shared'), parsed.getAttributeNS('urn:a', 'shared'), parsed.getAttributeNS('urn:b', 'shared')];
  parsed.setAttributeNS('urn:a', 'p:shared', 'third');
  const namespaceReinsert = parsed.getAttribute('p:shared');
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', 'x');
  return { parsed: first, conversion: {result: converted, calls, throwing, afterThrow},
    utf16: {loneName, initial, afterAttrWrite, attrRead, removedOwner, afterRemove, afterReattach},
    namespace: {before: namespaceBefore, after: namespaceAfter, reinsert: namespaceReinsert},
    svg: [svg.getAttribute('viewBox'), svg.getAttribute('viewbox')],
    missing: parsed.getAttribute('missing') };
}
