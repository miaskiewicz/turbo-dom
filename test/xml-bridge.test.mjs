import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment, getParser, setParser } from '../src/runtime/index.mjs';

const X = 'http://www.w3.org/1999/xhtml';
const row = (parent, nodeType, name = '', namespace = null, value = '', attributes = []) => ({parent, nodeType, name, namespace, value, publicId: '', systemId: '', attributes});

test('XML binding records materialize namespaces, PIs and inert template contents', () => {
  const { window } = createEnvironment('<html><body></body></html>');
  const original = getParser();
  const source = '<html xmlns="http://www.w3.org/1999/xhtml"><template><b/></template><?x a="b"?></html>';
  try {
    setParser({...original, parseXml(input) {
      assert.equal(input, source);
      return {wellFormed:true, declaration:null, nodes:[
        row(-1, 9), row(0, 1, 'html', X, '', [{name:'xmlns', namespace:'http://www.w3.org/2000/xmlns/', value:X}]),
        row(1, 1, 'template', X), row(2, 1, 'b', X), row(1, 7, 'x', null, 'a="b"'),
      ]};
    }});
    const doc = new window.DOMParser().parseFromString(source, 'application/xhtml+xml');
    assert.equal(doc.contentType, 'application/xhtml+xml');
    assert.equal(doc.documentElement.namespaceURI, X);
    assert.equal(doc.documentElement.getAttributeNS('http://www.w3.org/2000/xmlns/', 'xmlns'), X);
    const template = doc.documentElement.firstChild;
    assert.equal(template.childNodes.length, 0);
    assert.equal(template.content.firstChild.localName, 'b');
    assert.equal(template.content.firstChild.ownerDocument, template.content.ownerDocument);
    assert.equal(doc.documentElement.lastChild.nodeType, 7);
    assert.equal(doc.documentElement.lastChild.getAttribute('a'), 'b');
  } finally { setParser(original); }
});

test('XML parser requires a capable binding and enforces MIME conversion', () => {
  const { window } = createEnvironment('<html><body></body></html>');
  const original = getParser();
  try {
    setParser({...original, parseXml: undefined});
    const parser = new window.DOMParser();
    assert.throws(() => parser.parseFromString('<x/>'), TypeError);
    assert.throws(() => parser.parseFromString('<x/>', 'invalid'), TypeError);
    const order = [];
    assert.throws(() => parser.parseFromString({toString() { order.push('source'); return '<x/>'; }}, {toString() { order.push('type'); return 'invalid'; }}), TypeError);
    assert.deepEqual(order, ['source', 'type']);
    assert.throws(() => parser.parseFromString(Symbol(), 'application/xml'), TypeError);
    assert.throws(() => parser.parseFromString('<x/>', 'application/xml'), {name:'NotSupportedError'});
    assert.throws(() => parser.parseFromString.call({}, '<x/>', 'text/html'), TypeError);
  } finally { setParser(original); }
});

test('XML declarations and empty nodes serialize like the pinned Chrome control', () => {
  const { window } = createEnvironment('<html><body></body></html>');
  const original = getParser();
  try {
    setParser({...original, parseXml() { return {wellFormed:true, declaration:'<?xml version="1.0"?>', nodes:[row(-1, 9), row(0, 1, 'r')]}; }});
    const doc = new window.DOMParser().parseFromString('<?xml version="1.0"?><r/>', 'application/xml');
    const serializer = new window.XMLSerializer();
    assert.equal(serializer.serializeToString(doc), '<?xml version="1.0"?><r/>');
    assert.equal(serializer.serializeToString(doc.cloneNode(true)), '<r/>');
    assert.equal(serializer.serializeToString(doc.cloneNode(false)), '');
    assert.equal(serializer.serializeToString(doc.documentElement), '<r/>');
    const input = window.document.createElement('input');
    assert.ok(serializer.serializeToString(input).endsWith(' />'));
    input.appendChild(window.document.createTextNode('abc'));
    assert.ok(serializer.serializeToString(input).endsWith('>abc</input>'));
    assert.ok(serializer.serializeToString(window.document.createElement('div')).endsWith('></div>'));
    assert.ok(serializer.serializeToString(window.document.createElementNS('http://www.w3.org/2000/svg', 'svg')).endsWith('/>'));
  } finally { setParser(original); }
});

test('XML materialization does not call poisoned prototype setters or optional getters', () => {
  const { window } = createEnvironment('<html><body></body></html>');
  const original = getParser();
  const keys = ['ownerDocument', 'parentNode', '__kids', '__listeners', 'localName', '__prefix'];
  const saved = keys.map(key => Object.getOwnPropertyDescriptor(window.Node.prototype, key));
  const savedNamespace = Object.getOwnPropertyDescriptor(Object.prototype, 'namespace');
  const savedVersion = Object.getOwnPropertyDescriptor(window.Document.prototype, '__version');
  let calls = 0, doc;
  try {
    setParser({...original, parseXml() { return {wellFormed:true, nodes:[
      row(-1, 9), row(0, 1, 'p:root', 'urn:x', '', [{name:'p:a', value:'v'}]),
      row(1, 1, 'template', X), row(2, 1, 'b', X), row(1, 7, 'pi', null, 'x="1"'),
    ]}; }});
    for (const key of keys) Object.defineProperty(window.Node.prototype, key, {configurable:true, set() { calls++; throw new Error('setter'); }});
    Object.defineProperty(Object.prototype, 'namespace', {configurable:true, get() { calls++; throw new Error('getter'); }});
    Object.defineProperty(window.Document.prototype, '__version', {configurable:true, set() { calls++; throw new Error('version setter'); }});
    doc = new window.DOMParser().parseFromString('<x/>', 'application/xml');
  } finally {
    for (let i = 0; i < keys.length; i++) {
      if (saved[i]) Object.defineProperty(window.Node.prototype, keys[i], saved[i]); else delete window.Node.prototype[keys[i]];
    }
    if (savedNamespace) Object.defineProperty(Object.prototype, 'namespace', savedNamespace); else delete Object.prototype.namespace;
    if (savedVersion) Object.defineProperty(window.Document.prototype, '__version', savedVersion); else delete window.Document.prototype.__version;
    setParser(original);
  }
  assert.equal(calls, 0);
  assert.equal(doc.documentElement.prefix, 'p');
  assert.equal(doc.documentElement.firstChild.content.firstChild.localName, 'b');
});

test('XML binding materializes doctype and rejects unsupported node records', () => {
  const { window } = createEnvironment('<html><body></body></html>');
  const original = getParser();
  try {
    setParser({...original, parseXml() { return {wellFormed:true, nodes:[
      row(-1, 9), {...row(0, 10, 'r'), publicId:'id', systemId:'sys'}, row(0, 1, 'r'),
    ]}; }});
    const doc = new window.DOMParser().parseFromString('<!DOCTYPE r><r/>', 'application/xml');
    assert.deepEqual([doc.doctype.name, doc.doctype.publicId, doc.doctype.systemId], ['r', 'id', 'sys']);
    setParser({...original, parseXml() { return {nodes:[row(-1, 9), row(0, 42)]}; }});
    assert.throws(() => new window.DOMParser().parseFromString('<r/>', 'application/xml'), TypeError);
  } finally { setParser(original); }
});

test('XML serialization escapes script text and preserves NBSP', () => {
  const { window } = createEnvironment('<html><body></body></html>');
  const original = getParser();
  try {
    setParser({...original, parseXml() { return {wellFormed:true, nodes:[
      row(-1, 9), row(0, 1, 'script', X, '', [
        {name:'xmlns', namespace:'http://www.w3.org/2000/xmlns/', value:X},
        {name:'x', namespace:null, value:'a<&>"\u00a0\t\n\r'},
      ]), row(1, 3, '', null, 'a<&>\u00a0'),
    ]}; }});
    const doc = new window.DOMParser().parseFromString('<script/>', 'application/xhtml+xml');
    const script = doc.documentElement;
    assert.equal(script.innerHTML, 'a&lt;&amp;&gt;\u00a0');
    assert.equal(new window.XMLSerializer().serializeToString(script), '<script xmlns="http://www.w3.org/1999/xhtml" x="a&lt;&amp;&gt;&quot;\u00a0&#9;&#10;&#13;">a&lt;&amp;&gt;\u00a0</script>');
    const htmlScript = window.document.createElement('script');
    htmlScript.textContent = 'a<&>\u00a0';
    assert.equal(htmlScript.innerHTML, 'a<&>\u00a0');
  } finally { setParser(original); }
});
