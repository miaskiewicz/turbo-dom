(async function xmlDoctypeControl(document, XMLSerializer, DOMParser) {
  const rows = [], serializer = new XMLSerializer();
  const serialize = XMLSerializer.prototype.serializeToString;
  const errorRecord = error => ({ name: error.name, code: typeof error.code === 'number' ? error.code : null, message: error.message });
  function record(id, action) {
    try { rows.push({ id, value: action() }); }
    catch (error) { rows.push({ id, error: errorRecord(error) }); }
  }
  const pairs = [
    ['empty', '', ''], ['public', 'pub', ''], ['system', '', 'sys'], ['both', 'pub', 'sys'],
    ['public-apostrophe', "a'b", 'sys'], ['system-apostrophe', 'pub', "s'y"],
    ['public-quote', 'a"b', 'sys'], ['system-quote', 'pub', 's"y'],
    ['both-quotes', 'a"b\'c', 's\'y"z'], ['amp-angle', 'a&b<c>', 's&y<z>'],
    ['whitespace', 'a\tb\nc\rd', 's\ty\nz\rq'], ['nul', 'a\0b', 's\0y'],
    ['surrogates', '\ud800', '\udfff'], ['unicode', '𝄞', '✓'],
    ['public-only-quote', 'a"b', ''], ['system-only-quote', '', 's"y'],
  ];
  for (const [label, publicId, systemId] of pairs) {
    record('node/' + label, () => {
      const dt = document.implementation.createDocumentType('root', publicId, systemId);
      return { typed: [dt.name, dt.publicId, dt.systemId], output: serialize.call(serializer, dt) };
    });
    record('document/' + label, () => {
      const dt = document.implementation.createDocumentType('root', publicId, systemId);
      const doc = document.implementation.createDocument(null, 'root', dt);
      return { typed: [dt.name, dt.publicId, dt.systemId], output: serialize.call(serializer, doc) };
    });
  }
  for (const placement of ['own', 'prototype']) for (const key of ['name', 'publicId', 'systemId', 'nodeType']) {
    const dt = document.implementation.createDocumentType('root', 'pub', 'sys');
    const target = placement === 'own' ? dt : Object.getPrototypeOf(dt);
    const original = Object.getOwnPropertyDescriptor(target, key); let reads = 0;
    Object.defineProperty(target, key, { configurable: true, get() { reads++; throw new Error('guest-' + key); } });
    let value;
    try { value = { output: serialize.call(serializer, dt) }; }
    catch (error) { value = { error: errorRecord(error) }; }
    finally { if (original) Object.defineProperty(target, key, original); else delete target[key]; }
    rows.push({ id: placement + '/' + key, value, reads });
  }
  const dt = document.implementation.createDocumentType('root', 'pub', 'sys');
  for (const [label, value] of [['null', null], ['undefined', undefined], ['plain', {}], ['forged', Object.create(Object.getPrototypeOf(dt))]]) {
    record('argument/' + label, () => serialize.call(serializer, value));
  }
  let proxyReads = 0;
  const proxy = new Proxy(dt, { get(target, key, receiver) { proxyReads++; return Reflect.get(target, key, receiver); } });
  record('argument/proxy', () => serialize.call(serializer, proxy));
  rows.push({ id: 'argument/proxy-reads', value: proxyReads });
  let fakeReads = 0;
  const fake = {}; for (const key of ['nodeType', 'name', 'publicId', 'systemId']) Object.defineProperty(fake, key, { get() { fakeReads++; return key === 'nodeType' ? 10 : 'fake'; } });
  record('argument/fake-getters', () => serialize.call(serializer, fake));
  rows.push({ id: 'argument/fake-reads', value: fakeReads });
  record('argument/missing', () => serialize.call(serializer));
  record('receiver/plain', () => serialize.call({}, dt));
  record('receiver/forged', () => serialize.call(Object.create(XMLSerializer.prototype), dt));
  const order = [];
  record('coercion/creation', () => {
    const node = document.implementation.createDocumentType('root', { toString() { order.push('public'); return 'pub'; } }, { toString() { order.push('system'); return 'sys'; } });
    return serialize.call(serializer, node);
  });
  rows.push({ id: 'coercion/order', value: order });
  record('coercion/symbol-public', () => { const node = document.implementation.createDocumentType('root', Symbol(), 'sys'); return { accepted: true, publicIdType: typeof node.publicId }; });
  record('coercion/missing-create', () => { const node = document.implementation.createDocumentType('root'); return { accepted: true, nameType: typeof node.name }; });
  record('parsed/ids', () => {
    const doc = new DOMParser().parseFromString('<!DOCTYPE root PUBLIC "pub" "urn:sys"><root/>', 'application/xml');
    return { typed: [doc.doctype.name, doc.doctype.publicId, doc.doctype.systemId], output: serialize.call(serializer, doc) };
  });
  record('clone/ids', () => {
    const doc = document.implementation.createDocument(null, 'root', dt.cloneNode());
    return serialize.call(serializer, doc.cloneNode(true));
  });
  record('html/xml-serializer', () => {
    const doc = document.implementation.createHTMLDocument('');
    doc.replaceChild(document.implementation.createDocumentType('html', 'pub', 'sys'), doc.doctype);
    return { outer: doc.documentElement.outerHTML, xml: serialize.call(serializer, doc) };
  });
  const frame = document.createElement('iframe'); document.body.appendChild(frame);
  try {
    const foreign = frame.contentDocument, child = frame.contentWindow;
    const childDt = foreign.implementation.createDocumentType('child', 'pub', 'sys');
    record('foreign/node', () => serialize.call(serializer, childDt));
    record('foreign/serializer', () => child.XMLSerializer.prototype.serializeToString.call(new child.XMLSerializer(), dt));
  } catch (error) { rows.push({ id: 'foreign/setup', error: errorRecord(error) }); }
  finally { frame.remove(); }
  return JSON.stringify(rows);
})
