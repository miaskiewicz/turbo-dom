(window => {
  const {document, EventTarget, Event} = window;
  const out = {};
  const values = ['\ufffd','😀','\u{effff}','A‿','ʳA','֑A.B','िA','⃣A','AⅦ','豈','ª','Aª','º','Aº'];
  out.targets = values.map(target => { try { document.createProcessingInstruction(target, 'x'); return true; } catch (error) { if (error.name !== 'InvalidCharacterError') throw error; return false; } });
  const parent = document.createElement('div'); parent.innerHTML = '<i name=x></i><b id=x></b>';
  out.collection = [parent.children.namedItem('x').localName, parent.children.x.localName];
  const target = new EventTarget(), order = [];
  target.addEventListener('x', () => order.push('bubbling'));
  target.addEventListener('x', () => order.push('capturing'), true);
  target.dispatchEvent(new Event('x')); out.events = order;
  const xml = document.implementation.createDocument(null, 'root');
  const pi = xml.createProcessingInstruction('x', '');
  out.toggle = [String(pi.toggleAttribute('a')), String(pi.toggleAttribute('a', true)), String(pi.toggleAttribute('a', false)), String(pi.toggleAttribute('a', false))];
  out.range = ['set','remove'].map(op => {
    const p = xml.createProcessingInstruction('x', 'a="123456" b="789"'); xml.documentElement.append(p);
    const range = xml.createRange(); range.setStart(p, 12); range.setEnd(p, 17);
    if (op === 'set') p.setAttribute('a', ''); else p.removeAttribute('a');
    const result = [range.startOffset, range.endOffset]; p.remove(); return result;
  });
  out.trailing = ['a="1">junk','a="1" />junk','>','a="1"'].map(data => xml.createProcessingInstruction('x', data).getAttributeNames());
  const parsed = xml.createProcessingInstruction('x', 'a="1" x="2" c="3"');
  out.reparse = parsed.getAttributeNames(); parsed.data = parsed.data; out.reparseAgain = parsed.getAttributeNames();
  out.prefix = [false,true].map(first => {
    const e = document.createElement('div');
    if (first) e.setAttributeNS('urn:test', 'p:id', 'namespaced');
    e.setAttribute('id', 'plain');
    if (!first) e.setAttributeNS('urn:test', 'p:id', 'namespaced');
    const old = e.getAttributeNodeNS('urn:test','id'), attr = document.createAttributeNS('urn:test', 'id'); attr.value = 'replacement';
    const returned = e.setAttributeNodeNS(attr);
    return [e.getAttribute('p:id'), attr.name, old.name, old.ownerElement === null, returned === old];
  });
  out.priority = ['read','set','remove','node','has'].map(op => {
    const e = document.createElement('div'); e.setAttributeNS('urn:test', 'p:x', 'namespaced');
    const attr = document.createAttribute('p:x'); attr.value = 'plain'; e.setAttributeNode(attr);
    let result;
    if (op === 'read') result = e.getAttribute('p:x');
    if (op === 'node') result = e.getAttributeNode('p:x').namespaceURI;
    if (op === 'has') result = e.hasAttribute('p:x');
    if (op === 'set') { e.setAttribute('p:x','changed'); result = e.getAttributeNS('urn:test','x'); }
    if (op === 'remove') { e.removeAttribute('p:x'); result = e.getAttribute('p:x'); }
    return [op,result,e.attributes.length];
  });
  const svg = document.createElementNS('http://www.w3.org/2000/svg','svg'); svg.setAttribute('viewBox','x');
  parent.append(svg); out.foreign = [svg.matches('[viewbox]'),svg.matches('[viewBox]'),parent.querySelector('[viewbox]')===svg]; svg.remove();
  out.domError = 'DOMError' in window;
  return out;
})
