import assert from 'node:assert/strict';
import test from 'node:test';
import {createEnvironment, Document, Element} from '../src/runtime/index.mjs';

const HTML = 'http://www.w3.org/1999/xhtml';
test('HTML anchor interface follows namespace through factories and cloning', () => {
  const env = createEnvironment('<body><a href="/x"></a>');
  try {
    const {window, document} = env;
    const xml = new Document();
    const anchors = [document.querySelector('a'), document.createElement('a'), document.createElementNS(HTML, 'a'), xml.createElementNS(HTML, 'a')];
    for (const anchor of anchors) {
      assert.equal(Object.getPrototypeOf(anchor), window.HTMLAnchorElement.prototype);
      assert.equal(anchor.constructor, window.HTMLAnchorElement);
      assert.ok(anchor instanceof Element);
      assert.equal(anchor.cloneNode().constructor, window.HTMLAnchorElement);
      anchor.href = 'http://example.org/?ä';
      assert.equal(anchor.href, 'http://example.org/?%C3%A4');
    }
    assert.equal(xml.createElement('a').constructor, Element);
    assert.equal(xml.createElementNS('urn:a', 'a').constructor, Element);
    assert.throws(() => new window.HTMLAnchorElement(), TypeError);
    class CustomAnchor extends window.HTMLAnchorElement {}
    window.customElements.define('custom-anchor', CustomAnchor, {extends:'a'});
    assert.ok(document.createElement('a', {is:'custom-anchor'}) instanceof CustomAnchor);
  } finally { env.reset(); }
});

test('createDocument converts undefined names while null omits the root', () => {
  const env = createEnvironment();
  try {
    const impl = env.document.implementation;
    for (const namespace of [null, undefined, 'urn:test']) {
      assert.equal(impl.createDocument(namespace, undefined).documentElement.localName, 'undefined');
      assert.equal(impl.createDocument(namespace, null).documentElement, null);
    }
    assert.throws(() => impl.createDocument(), TypeError);
    assert.throws(() => impl.createDocument(null, null, false), TypeError);
  } finally { env.reset(); }
});
