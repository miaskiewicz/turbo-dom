import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

test('moveBefore validates before mutation and moves CharacterData', () => {
  const { document } = createEnvironment('<div><span></span></div><section></section>');
  const div = document.querySelector('div'), span = div.firstChild;
  const detached = document.createElement('p');
  assert.throws(() => detached.moveBefore(span, null), { name: 'HierarchyRequestError' });
  assert.equal(span.parentNode, div);
  assert.throws(() => div.moveBefore(span, document.body), { name: 'NotFoundError' });
  const comment = document.createComment('x');
  div.append(comment);
  document.querySelector('section').moveBefore(comment, null);
  assert.equal(comment.parentNode.localName, 'section');
  assert.equal(comment.ownerDocument, document);
  const other = document.createElement('aside');
  detached.append(other);
  detached.moveBefore(other, null);
  assert.equal(other.parentNode, detached);
  const elsewhere = document.createElement('section');
  assert.throws(() => elsewhere.moveBefore(other, null), { name: 'HierarchyRequestError' });
});

test('moveBefore preserves focus and uses move reactions', () => {
  const { document, window } = createEnvironment('<div></div><section></section>');
  const events = [];
  class Moving extends window.HTMLElement {
    connectedCallback() { events.push('connected'); }
    disconnectedCallback() { events.push('disconnected'); }
    connectedMoveCallback() { events.push('moved'); }
  }
  window.customElements.define('x-moving', Moving);
  const node = document.createElement('x-moving'), input = document.createElement('input');
  node.append(input);
  document.querySelector('div').append(node);
  input.focus();
  events.length = 0;
  document.querySelector('section').moveBefore(node, null);
  assert.equal(document.activeElement, input);
  assert.deepEqual(events, ['moved']);
});

test('radio checked writes exclude only members of the same tree and form group', () => {
  const { document } = createEnvironment('<div></div><input type=radio name=g><input type=radio name=g>');
  const [a, b] = document.querySelectorAll('input');
  const root = document.querySelector('div').attachShadow({ mode: 'open' });
  b.checked = true;
  a.checked = true;
  assert.equal(b.checked, false);
  root.moveBefore(a, null);
  b.checked = true;
  assert.equal(a.checked, true);
  assert.equal(b.checked, true);
});

test('form owners and form.elements track first ID matches in each tree', () => {
  const { document } = createEnvironment('<div><span id=f></span><form id=f></form><input form=f><section></section></div>');
  const container = document.querySelector('div'), blocker = container.firstChild;
  const form = document.querySelector('form'), input = document.querySelector('input');
  assert.equal(input.form, null);
  container.moveBefore(blocker, null);
  assert.equal(input.form, form);
  assert.deepEqual([...form.elements], [input]);
  const root = document.querySelector('section').attachShadow({ mode: 'open' });
  root.moveBefore(input, undefined);
  assert.equal(input.form, null);
  assert.equal(form.elements.length, 0);
  container.moveBefore(input, form);
  assert.equal(input.form, form);
});

test('moveBefore ParentNode methods reject invalid arguments before tree changes', () => {
  const { document } = createEnvironment('<!doctype html><div><span></span></div>');
  const div = document.querySelector('div'), span = div.firstChild;
  const comment = document.createComment('x');
  div.append(comment);
  document.moveBefore(comment, null);
  assert.equal(comment.parentNode, document);
  assert.throws(() => div.moveBefore(null, null), TypeError);
  assert.throws(() => div.moveBefore(span), TypeError);
  assert.throws(() => div.moveBefore(span, {}), TypeError);
  assert.throws(() => span.moveBefore(div, null), { name: 'HierarchyRequestError' });
  assert.throws(() => div.moveBefore(document.doctype, null), { name: 'HierarchyRequestError' });
  const root = div.attachShadow({ mode: 'open' });
  assert.throws(() => root.moveBefore(span), TypeError);
  assert.throws(() => document.moveBefore(comment), TypeError);
  div.moveBefore(span, span);
  assert.equal(div.firstChild, span);
});

test('checkbox and radio value use the default/on reflection mode', () => {
  const { document } = createEnvironment('<input type=checkbox><input type=radio>');
  for (const input of document.querySelectorAll('input')) {
    assert.equal(input.value, 'on');
    input.value = 'chosen';
    assert.equal(input.getAttribute('value'), 'chosen');
    input.setAttribute('value', 'new');
    assert.equal(input.value, 'new');
    input.value = null;
    assert.equal(input.getAttribute('value'), '');
    input.removeAttribute('value');
    assert.equal(input.value, 'on');
  }
});


test('disconnected moves run no custom element connection callbacks', () => {
  const {document, window} = createEnvironment();
  const events = [];
  class Moving extends window.HTMLElement {
    connectedCallback() { events.push('connected'); }
    disconnectedCallback() { events.push('disconnected'); }
    connectedMoveCallback() { events.push('moved'); }
  }
  class Fallback extends window.HTMLElement {
    connectedCallback() { events.push('fallback-connected'); }
    disconnectedCallback() { events.push('fallback-disconnected'); }
  }
  window.customElements.define('x-disconnected-moving', Moving);
  window.customElements.define('x-disconnected-fallback', Fallback);
  const root = document.createElement('div'), first = document.createElement('section'), last = document.createElement('section');
  const moving = document.createElement('x-disconnected-moving'), fallback = document.createElement('x-disconnected-fallback');
  root.append(first, last); first.append(moving, fallback);
  last.moveBefore(moving, null); last.moveBefore(fallback, null);
  assert.deepEqual(events, []);
  assert.equal(moving.parentNode, last);
  assert.equal(fallback.parentNode, last);
  document.body.append(root);
  assert.deepEqual(events, ['connected', 'fallback-connected']);
});

test('form owners include a detached root and elements omit image buttons', () => {
  const {document} = createEnvironment();
  const form = document.createElement('form'); form.id = 'root-form';
  form.innerHTML = '<input form="root-form" name="text"><input type="image" name="image">';
  const [text, image] = form.querySelectorAll('input'), elements = form.elements;
  assert.equal(text.form, form);
  assert.equal(image.form, form);
  assert.deepEqual([...elements], [text]);
  image.type = 'text';
  assert.deepEqual([...elements], [text, image]);
  image.type = 'image';
  document.body.append(form);
  assert.deepEqual([...elements], [text]);
});


test('option and label form owners match pinned Chrome across moves', async () => {
  const {readFileSync} = await import('node:fs');
  const {createHash} = await import('node:crypto');
  const {runInNewContext} = await import('node:vm');
  const source = readFileSync(new URL('./fixtures/move-form-owners-probe.js', import.meta.url), 'utf8');
  const chrome = JSON.parse(readFileSync(new URL('./fixtures/move-form-owners-chrome158.json', import.meta.url), 'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'), chrome.probeSha256);
  const env = createEnvironment();
  try { assert.deepEqual(JSON.parse(JSON.stringify(runInNewContext(source, {document:env.document}))), chrome.result); }
  finally { env.reset(); }
});
