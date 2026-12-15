import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { createEnvironment, setParser } from '../src/runtime/index.mjs';
const require = createRequire(import.meta.url);
const nativePath = process.env.TURBO_DOM_XML_NATIVE_BINDING;
const wasmPath = process.env.TURBO_DOM_XML_WASM_BINDING;
const webPath = process.env.TURBO_DOM_XML_WEB_BINDING;
const webBytesPath = process.env.TURBO_DOM_XML_WEB_BYTES;
const chromeBytes = readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-xml-shared/npm-xml-chrome.json', import.meta.url));
const chrome = JSON.parse(chromeBytes);

test('native and WASM XML bindings match the pinned Chrome control', {skip: !nativePath || !wasmPath}, async () => {
  assert.equal(chrome.version, '158.0.8127.88');
  assert.equal(createHash('sha256').update(chromeBytes).digest('hex'), '178859d0f99e0a16f412eb8fe4de730b8a766014b157cb6e3a421b72ea6b961f');
  assert.equal(Boolean(webPath), Boolean(webBytesPath), 'web glue and bytes must be supplied together');
  const bindings = [require(nativePath), require(wasmPath)];
  if (webPath && webBytesPath) {
    const web = await import(pathToFileURL(webPath));
    web.initSync({module:readFileSync(webBytesPath)});
    bindings.push(web);
  }
  const sample = '<root xmlns="urn:x"><?pi a="b"?><a><![CDATA[x]]></a></root>';
  for (const binding of bindings.slice(1)) assert.deepEqual(JSON.parse(JSON.stringify(bindings[0].parseXml(sample))), JSON.parse(JSON.stringify(binding.parseXml(sample))));
  for (const binding of bindings) {
    setParser(binding);
    const { window } = createEnvironment('<html><body></body></html>');
    const parser = new window.DOMParser();
    for (const type of ['application/xml', 'text/xml', 'application/xhtml+xml', 'image/svg+xml']) {
      const doc = parser.parseFromString(sample, type), pi = doc.documentElement.firstChild;
      assert.deepEqual([doc.contentType, doc.documentElement.localName, doc.documentElement.namespaceURI, pi.nodeType, pi.nodeName, pi.data, doc.documentElement.lastChild.firstChild.nodeType], chrome.observed[type]);
    }
    const doc = parser.parseFromString('<html xmlns="http://www.w3.org/1999/xhtml"><template><b/></template></html>', 'application/xhtml+xml');
    const template = doc.documentElement.firstChild;
    assert.deepEqual([template.childNodes.length, template.content.childNodes.length, template.content.firstChild.ownerDocument === template.content.ownerDocument], chrome.observed.template);
    for (const [name, source] of Object.entries({bad:'<a><b></a>', entity:'<a>&nope;</a>', doctype:'<!DOCTYPE a SYSTEM "x"><a/>'})) {
      const parsed = parser.parseFromString(source, 'application/xml');
      assert.deepEqual([parsed.documentElement.localName, parsed.documentElement.namespaceURI, parsed.doctype?.name ?? null], chrome.observed[name]);
    }
    const savedIterator = Object.getOwnPropertyDescriptor(Array.prototype, Symbol.iterator);
    let poisonedCalls = 0, safeDoc;
    try {
      Object.defineProperty(Array.prototype, Symbol.iterator, {configurable:true, value() { poisonedCalls++; throw new Error('iterator'); }});
      safeDoc = parser.parseFromString('<r><?p a="b"?><x><![CDATA[t]]></x></r>', 'application/xml');
    } finally { Object.defineProperty(Array.prototype, Symbol.iterator, savedIterator); }
    assert.equal(poisonedCalls, 0);
    assert.equal(safeDoc.documentElement.firstChild.nodeType, 7);
    assert.equal(safeDoc.documentElement.lastChild.firstChild.nodeType, 4);
    const xml = parser.parseFromString('<?xml version="1.0"?><r/>', 'application/xml');
    const serializer = new window.XMLSerializer();
    assert.equal(serializer.serializeToString(xml), '<?xml version="1.0"?><r/>');
    assert.equal(serializer.serializeToString(xml.cloneNode(true)), '<r/>');
  }
  setParser(null);
});
