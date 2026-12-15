import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Document, Node, CDATASection, Text, XMLSerializer } from '../src/runtime/dom.mjs';
import { createEnvironment } from '../src/runtime/index.mjs';

test('CDATASection matches Chrome 158 construction and data checks', () => {
  const doc = new Document();
  const cdata = doc.createCDATASection('abcd');
  assert.ok(cdata instanceof CDATASection);
  assert.ok(cdata instanceof Text);
  assert.equal(cdata.ownerDocument, doc);
  assert.equal(cdata.nodeName, '#cdata-section');
  assert.equal(cdata.nodeType, 4);
  assert.equal(Node.CDATA_SECTION_NODE, 4);
  assert.throws(() => new CDATASection(), TypeError);
  assert.throws(() => doc.createCDATASection(), TypeError);
  assert.throws(() => doc.createCDATASection(Symbol()), TypeError);
  assert.throws(() => doc.createCDATASection(']]>'), { name: 'InvalidCharacterError' });
  assert.throws(() => Document.prototype.createCDATASection.call({}, 'x'), TypeError);
  const html = createEnvironment('<html><body></body></html>');
  assert.notEqual(html.window.CDATASection, CDATASection);
  assert.equal(html.window.CDATASection.prototype.constructor, html.window.CDATASection);
  assert.equal(Object.getPrototypeOf(html.window.CDATASection.prototype), html.window.Text.prototype);
  assert.throws(() => html.document.createCDATASection('x'), { name: 'NotSupportedError' });
  assert.throws(() => html.document.cloneNode().createCDATASection('x'), { name: 'NotSupportedError' });
});

test('CDATA text participates in ranges, cloning, splitting and traversal', () => {
  const doc = new Document();
  const root = doc.createElement('x');
  const cdata = doc.createCDATASection('abcd');
  root.appendChild(doc.createTextNode('a'));
  root.appendChild(cdata);
  root.appendChild(doc.createTextNode('z'));
  assert.equal(root.textContent, 'aabcdz');
  assert.equal(cdata.wholeText, 'aabcdz');
  const range = doc.createRange();
  range.setStart(cdata, 1);
  range.setEnd(cdata, 3);
  assert.equal(range.toString(), 'bc');
  assert.equal(cdata.cloneNode().nodeName, '#cdata-section');
  assert.equal(new XMLSerializer().serializeToString(cdata), '<![CDATA[abcd]]>');
  const xmlElement = doc.createElement('x');
  xmlElement.appendChild(doc.createCDATASection('<&'));
  assert.equal(xmlElement.innerHTML, '<![CDATA[<&]]>');
  const html = createEnvironment('<html><body></body></html>');
  const htmlElement = html.document.createElement('x');
  htmlElement.appendChild(doc.createCDATASection('<&'));
  assert.equal(htmlElement.innerHTML, '&lt;&amp;');
  const walker = doc.createTreeWalker(root, 8);
  assert.equal(walker.nextNode(), cdata);
  assert.equal(cdata.splitText(2).nodeName, '#cdata-section');
  assert.equal(root.textContent, 'aabcdz');
});

test('CDATASection participates in default slots like Text', () => {
  const xml = new Document();
  const html = createEnvironment('<html><body></body></html>');
  for (const mode of ['open', 'closed']) {
    const host = html.document.createElement('div');
    const shadow = host.attachShadow({ mode });
    const slot = html.document.createElement('slot');
    shadow.appendChild(slot);
    const cdata = xml.createCDATASection('x');
    host.appendChild(cdata);
    assert.deepEqual(slot.assignedNodes(), [cdata]);
    assert.equal(cdata.assignedSlot, mode === 'open' ? slot : null);
    host.removeChild(cdata);
    slot.appendChild(cdata);
    assert.deepEqual(slot.assignedNodes({ flatten: true }), [cdata]);
    assert.equal(cdata.assignedSlot, null);
  }
});
