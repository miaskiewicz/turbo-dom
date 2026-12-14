import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Document, CDATASection, Text, XMLSerializer } from '../src/runtime/dom.mjs';
import { createEnvironment } from '../src/runtime/index.mjs';

test('CDATASection matches Chrome 158 construction and data checks', () => {
  const doc = new Document();
  const cdata = doc.createCDATASection('abcd');
  assert.ok(cdata instanceof CDATASection);
  assert.ok(cdata instanceof Text);
  assert.equal(cdata.ownerDocument, doc);
  assert.equal(cdata.nodeName, '#cdata-section');
  assert.equal(cdata.nodeType, 4);
  assert.throws(() => new CDATASection(), TypeError);
  assert.throws(() => doc.createCDATASection(), TypeError);
  assert.throws(() => doc.createCDATASection(Symbol()), TypeError);
  assert.throws(() => doc.createCDATASection(']]>'), { name: 'InvalidCharacterError' });
  assert.throws(() => Document.prototype.createCDATASection.call({}, 'x'), TypeError);
  const html = createEnvironment('<html><body></body></html>');
  assert.equal(html.window.CDATASection, CDATASection);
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
  const htmlElement = doc.createElement('x');
  htmlElement.appendChild(doc.createCDATASection('<&'));
  assert.equal(htmlElement.innerHTML, '&lt;&amp;');
  const walker = doc.createTreeWalker(root, 8);
  assert.equal(walker.nextNode(), cdata);
  assert.equal(cdata.splitText(2).nodeName, '#cdata-section');
  assert.equal(root.textContent, 'aabcdz');
});
