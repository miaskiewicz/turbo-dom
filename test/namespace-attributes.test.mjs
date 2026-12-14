import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Attr, Document, MutationObserver } from '../src/runtime/dom.mjs';
import { createEnvironment } from '../src/runtime/index.mjs';

test('namespaced attribute identity, clone, mutation and prefix match Chrome 158', () => {
  const doc = new Document(), el = doc.createElement('x');
  const mo = new MutationObserver(() => {}); mo.observe(el, { attributes: true, attributeOldValue: true });
  el.setAttributeNS('urn:a', 'p:x', '1');
  const attr = el.getAttributeNodeNS('urn:a', 'x');
  el.setAttributeNS('urn:a', 'q:x', '2');
  assert.equal(attr, el.getAttributeNodeNS('urn:a', 'x'));
  assert.deepEqual([attr.name, attr.localName, attr.prefix, attr.namespaceURI, attr.value], ['p:x', 'x', 'p', 'urn:a', '2']);
  assert.equal(el.getAttribute('p:x'), '2');
  assert.equal(el.getAttributeNS('urn:a', 'x'), '2');
  assert.equal(el.attributes.getNamedItemNS('urn:a', 'x'), attr);
  assert.deepEqual(mo.takeRecords().map(r => [r.attributeName, r.attributeNamespace, r.oldValue]), [['x', 'urn:a', null], ['x', 'urn:a', '1']]);
  const clone = el.cloneNode();
  assert.equal(clone.getAttributeNS('urn:a', 'x'), '2');
  assert.equal(clone.outerHTML, '<x p:x="2"></x>');
  el.removeAttributeNS('urn:a', 'x');
  assert.equal(attr.ownerElement, null); assert.equal(attr.value, '2');
});

test('namespace validation and attribute filtering match Chrome 158', () => {
  const doc = new Document(), el = doc.createElement('x');
  assert.throws(() => el.setAttributeNS(null, 'p:x', 'v'), { name: 'NamespaceError' });
  assert.throws(() => el.setAttributeNS('urn:a', 'xmlns', 'v'), { name: 'NamespaceError' });
  const mo = new MutationObserver(() => {}); mo.observe(el, { attributes:true, attributeFilter:['x'] });
  el.setAttributeNS('urn:a', 'p:x', 'a'); el.setAttribute('x', 'b');
  assert.deepEqual(mo.takeRecords().map(r => [r.attributeName, r.attributeNamespace]), [['x', null]]);
});

test('Attr ownership follows adoption and names fold in HTML', () => {
  const {document, reset} = createEnvironment('<!doctype html><body><template><div id="x"></div></template><i id="y"></i></body>');
  const element = document.getElementById('y'), attr = element.getAttributeNode('ID');
  assert.ok(attr instanceof Attr); assert.equal(attr.name, 'id');
  const other = new Document(); other.adoptNode(element);
  assert.equal(attr.ownerDocument, other); assert.equal(attr.ownerElement, element);
  const template = document.querySelector('template'), child = template.content.firstChild;
  const sharedAttr = child.getAttributeNode('id'); document.adoptNode(child);
  assert.equal(sharedAttr.ownerDocument, document); assert.equal(sharedAttr.ownerElement, child);
  other.adoptNode(sharedAttr); assert.equal(sharedAttr.ownerElement, null); assert.equal(sharedAttr.ownerDocument, other);
  reset();
});
test('Attr nodes attach and replace by namespace', () => {
  const a = new Document(), b = new Document(), el = a.createElement('x'), other = a.createElement('y');
  const attr = b.createAttributeNS('urn:a', 'p:x'); attr.value = 'first';
  assert.equal(el.setAttributeNodeNS(attr), null); assert.equal(attr.ownerDocument, a);
  assert.throws(() => other.setAttributeNodeNS(attr), {name:'InUseAttributeError'});
  const replacement = a.createAttributeNS('urn:a', 'q:x'); replacement.value = 'second';
  assert.equal(el.setAttributeNodeNS(replacement), attr); assert.equal(attr.ownerElement, null);
  assert.equal(el.attributes.getNamedItemNS('urn:a', 'x'), replacement);
  assert.equal(el.attributes.removeNamedItemNS('urn:a', 'x'), replacement);
  assert.throws(() => el.removeAttributeNode(replacement), {name:'NotFoundError'});
});

test('plain class selectors ignore namespaced attributes', () => {
  const doc = new Document(), root = doc.createElement('x'); doc.appendChild(root);
  assert.equal(doc.querySelector('.a'), null); assert.equal(root.matches('.a'), false);
  root.setAttributeNS('urn:a', 'class', 'a');
  assert.equal(doc.querySelector('.a'), null);
  assert.equal(doc.getElementsByClassName('a').length, 0);
  assert.equal(root.matches('.a'), false); assert.equal(root.matches('[class]'), false);
  assert.equal(root.matches('[*|class]'), true);
  root.setAttributeNS(null, 'class', 'b');
  assert.equal(root.matches('.b'), true); assert.equal(doc.querySelector('.b'), root);
});
test('Attr value accessors and cloning', () => {
  const doc = new Document(), attr = doc.createAttributeNS('urn:a', 'p:x');
  attr.nodeValue = 'a'; assert.equal(attr.textContent, 'a');
  assert.equal(attr.nodeName, 'p:x'); assert.equal(attr.specified, true);
  attr.textContent = null; assert.equal(attr.nodeValue, '');
  const copy = attr.cloneNode(); assert.equal(copy.name, 'p:x'); assert.equal(copy.namespaceURI, 'urn:a');
  assert.throws(() => new Attr(), TypeError);
});
