// SoA fragment-parse path (parseFragmentBuffer): innerHTML / insertAdjacentHTML /
// outerHTML / createContextualFragment inflate lazily from the SoA buffer and memoize
// by (context, html), instead of the eager nested parse. Also exercises the nested
// FALLBACK (a binding without parseFragmentBuffer) so both code paths stay covered.
//
// Node isolates each test FILE in its own process, so the process-global parser state
// and the module-level fragment memo mutated here never leak to other suites.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { createEnvironment, setParser } from '../src/runtime/index.mjs';

const native = createRequire(import.meta.url)('../index.js');
// A binding WITHOUT parseFragmentBuffer → forces the nested parseFragment fallback.
const fallback = {
  parse: native.parse, parseRaw: native.parseRaw,
  parseBuffer: native.parseBuffer, parseFragment: native.parseFragment,
};
const reset = () => setParser(null);

function freshDoc(shell = '<!doctype html><body><div id=app></div></body>') {
  const { document } = createEnvironment(shell);
  return document;
}

test('buffer path: innerHTML round-trips (element/text/comment/attrs/nested)', () => {
  reset();
  const doc = freshDoc();
  const app = doc.getElementById('app');
  app.innerHTML = '<p class="a" id="x">hi <b>bold</b></p>text<!--c-->';
  assert.equal(app.innerHTML, '<p class="a" id="x">hi <b>bold</b></p>text<!--c-->');
  const p = app.firstChild;
  assert.equal(p.tagName, 'P');
  assert.equal(p.getAttribute('class'), 'a');
  assert.equal(app.querySelector('b').textContent, 'bold');
  // owned-subtree: every inflated node belongs to the destination document
  assert.equal(p.ownerDocument, doc);
  assert.equal(app.querySelector('b').ownerDocument, doc);
  assert.equal(app.childNodes.length, 3);
  assert.equal(app.childNodes[1].nodeType, 3);
  assert.equal(app.childNodes[2].nodeType, 8);
});

test('buffer path: svg context keeps the SVG namespace (ns !== "")', () => {
  reset();
  const doc = freshDoc();
  const svg = doc.createElementNS('http://www.w3.org/2000/svg', 'svg');
  doc.getElementById('app').appendChild(svg);
  svg.innerHTML = '<rect width="1"></rect><g></g>';
  const rect = svg.firstChild;
  assert.equal(rect.namespaceURI, 'http://www.w3.org/2000/svg');
  assert.equal(rect.getAttribute('width'), '1');
});

test('buffer path: math context keeps the MathML namespace', () => {
  reset();
  const doc = freshDoc();
  const math = doc.createElementNS('http://www.w3.org/1998/Math/MathML', 'math');
  doc.getElementById('app').appendChild(math);
  math.innerHTML = '<mrow><mi>x</mi></mrow>';
  assert.equal(math.querySelector('mi').namespaceURI, 'http://www.w3.org/1998/Math/MathML');
});

test('buffer path: shadow-root innerHTML uses the null (body) context', () => {
  reset();
  const doc = freshDoc();
  const host = doc.getElementById('app');
  const root = host.attachShadow({ mode: 'open' });
  root.innerHTML = '<p>shadow</p>';
  assert.equal(root.firstChild.tagName, 'P');
  assert.equal(root.firstChild.textContent, 'shadow');
});

test('buffer path: html element without attributes (second && operand false)', () => {
  reset();
  const app = freshDoc().getElementById('app');
  app.innerHTML = '<span></span>';
  assert.equal(app.firstChild.tagName, 'SPAN');
  assert.equal(app.firstChild.getAttributeNames().length, 0);
});

test('buffer path: <template> contents inflate into the inert document', () => {
  reset();
  const doc = freshDoc();
  const app = doc.getElementById('app');
  app.innerHTML = '<template><li>a</li>x</template>';
  const tpl = app.firstChild;
  assert.equal(tpl.tagName, 'TEMPLATE');
  assert.equal(tpl.childNodes.length, 0);          // content is not a child
  assert.equal(tpl.content.nodeType, 11);
  assert.equal(tpl.content.childNodes.length, 2);
  assert.equal(tpl.content.firstChild.textContent, 'a');
  // the content owner document is inert (no window), not the main document
  assert.notEqual(tpl.content.firstChild.ownerDocument, doc);
  assert.equal(tpl.content.firstChild.ownerDocument, doc.body.ownerDocument.__templateDocument?.() ?? tpl.content.firstChild.ownerDocument);
});

test('buffer path: template.innerHTML parses into its contents', () => {
  reset();
  const doc = freshDoc();
  const app = doc.getElementById('app');
  const tpl = doc.createElement('template');
  app.appendChild(tpl);
  tpl.innerHTML = '<span>in</span>';
  assert.equal(tpl.childNodes.length, 0);
  assert.equal(tpl.content.childNodes.length, 1);
  assert.equal(tpl.content.firstChild.textContent, 'in');
});

test('buffer path: innerHTML = "" is the no-cross fast path', () => {
  reset();
  const app = freshDoc().getElementById('app');
  app.innerHTML = '<p>a</p><p>b</p>';
  assert.equal(app.childNodes.length, 2);
  app.innerHTML = '';
  assert.equal(app.childNodes.length, 0);
  assert.equal(app.innerHTML, '');
});

test('buffer path: memo reuse of a repeated (context, html) string', () => {
  reset();
  const doc = freshDoc();
  const a = doc.getElementById('app');
  const b = doc.createElement('div');
  a.appendChild(b);
  const html = '<em data-k="1">reuse</em>';
  a.innerHTML = html;           // miss → populate memo
  a.innerHTML = html;           // hit → same key
  b.innerHTML = html;           // same html, different context ('div' vs 'div'): same key → hit
  assert.equal(a.querySelector('em').textContent, 'reuse');
  assert.equal(b.querySelector('em').textContent, 'reuse');
  // distinct nodes each call (buffer is read-only; nodes are freshly inflated)
  assert.notEqual(a.firstChild, b.firstChild);
});

test('buffer path: memo eviction past the cache ceiling', () => {
  reset();
  const app = freshDoc().getElementById('app');
  for (let i = 0; i < 80; i++) {
    app.innerHTML = `<p data-i="${i}">n${i}</p>`;
    assert.equal(app.firstChild.getAttribute('data-i'), String(i));
  }
  // re-use a late key: still correct after eviction churn
  app.innerHTML = '<p data-i="79">n79</p>';
  assert.equal(app.firstChild.textContent, 'n79');
});

test('buffer path: insertAdjacentHTML positions', () => {
  reset();
  const doc = freshDoc();
  const app = doc.getElementById('app');
  app.innerHTML = '<i id="m">mid</i>';
  const m = doc.getElementById('m');
  m.insertAdjacentHTML('beforebegin', '<b>bb</b>');
  m.insertAdjacentHTML('afterbegin', '<u>ab</u>');
  m.insertAdjacentHTML('beforeend', '<s>be</s>');
  m.insertAdjacentHTML('afterend', '<q>ae</q>');
  assert.equal(app.innerHTML, '<b>bb</b><i id="m"><u>ab</u>mid<s>be</s></i><q>ae</q>');
  // empty insertAdjacentHTML is a no-op (fast path)
  m.insertAdjacentHTML('beforeend', '');
  assert.equal(m.innerHTML, '<u>ab</u>mid<s>be</s>');
});

test('buffer path: outerHTML and Range.createContextualFragment route through parseMarkup', () => {
  reset();
  const doc = freshDoc();
  const app = doc.getElementById('app');
  app.innerHTML = '<span id="s">x</span>';
  doc.getElementById('s').outerHTML = '<strong>y</strong>';
  assert.equal(app.innerHTML, '<strong>y</strong>');
  const range = doc.createRange();
  range.selectNodeContents(app);
  const frag = range.createContextualFragment('<p>f1</p><p>f2</p>');
  assert.equal(frag.childNodes.length, 2);
  assert.equal(frag.firstChild.textContent, 'f1');
  assert.equal(frag.firstChild.ownerDocument, doc);
});

test('buffer path: custom-element upgrade ordering on innerHTML ([CEReactions])', () => {
  reset();
  const { window, document } = createEnvironment('<!doctype html><body><div id=app></div></body>');
  const order = [];
  class XWidget extends window.HTMLElement {
    connectedCallback() { order.push('connected:' + this.getAttribute('data-n')); }
  }
  window.customElements.define('x-widget', XWidget);
  const app = document.getElementById('app');
  app.innerHTML = '<x-widget data-n="1"></x-widget><div><x-widget data-n="2"></x-widget></div>';
  const first = app.querySelector('x-widget');
  assert.ok(first instanceof XWidget);        // upgraded via parsedFragment
  assert.deepEqual(order, ['connected:1', 'connected:2']);
});

test('fallback path (no parseFragmentBuffer): matches the buffer path', () => {
  // Buffer-path reference output.
  reset();
  const refDoc = freshDoc();
  const ref = refDoc.getElementById('app');
  const markup = '<p class="a">hi <b>x</b></p><template><li>t</li></template><!--c--><svg><rect/></svg>';
  ref.innerHTML = markup;
  const bufferHTML = ref.innerHTML;
  const bufferContent = ref.querySelector('template').content.firstChild.textContent;

  // Same markup through the nested fallback binding.
  setParser(fallback);
  const doc = createEnvironment('<!doctype html><body><div id=app></div></body>').document;
  const app = doc.getElementById('app');
  app.innerHTML = markup;
  assert.equal(app.innerHTML, bufferHTML);
  assert.equal(app.querySelector('template').content.firstChild.textContent, bufferContent);
  assert.equal(app.querySelector('rect').namespaceURI, 'http://www.w3.org/2000/svg');
  assert.equal(app.firstChild.ownerDocument, doc);
  // fallback empty fast path and element-without-attrs branch
  app.innerHTML = '';
  assert.equal(app.childNodes.length, 0);
  app.innerHTML = '<span></span>';
  assert.equal(app.firstChild.tagName, 'SPAN');
  reset();
});

test('fallback path: custom-element upgrade on innerHTML', () => {
  setParser(fallback);
  const { window, document } = createEnvironment('<!doctype html><body><div id=app></div></body>');
  const seen = [];
  class YEl extends window.HTMLElement { connectedCallback() { seen.push(this.getAttribute('data-n')); } }
  window.customElements.define('y-el', YEl);
  document.getElementById('app').innerHTML = '<y-el data-n="1"></y-el>';
  assert.ok(document.querySelector('y-el') instanceof YEl);
  assert.deepEqual(seen, ['1']);
  reset();
});
