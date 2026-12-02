import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

const fresh = () => createEnvironment('<!doctype html><a id=root href=/orders/7></a><a id=relative href=edit></a><img src=photo.png><form action=save></form>', { url: 'https://example.com/shop/list?old=1#old' });

test('URL reflections resolve against the document while preserving authored attributes (#590)', () => {
  const { document: d } = fresh();
  const a = d.getElementById('root');
  assert.equal(a.href, 'https://example.com/orders/7');
  assert.equal(d.getElementById('relative').href, 'https://example.com/shop/edit');
  assert.equal(d.querySelector('img').src, 'https://example.com/shop/photo.png');
  assert.equal(d.querySelector('form').action, 'https://example.com/shop/save');
  assert.equal(a.getAttribute('href'), '/orders/7');
  assert.equal(new URL(a.href).pathname, '/orders/7');
});

test('base URLs remain live through changes, invalid first bases, removal and adoption', () => {
  const { document: d, window } = fresh();
  const base = d.createElement('base'); base.href = '/assets/'; d.head.append(base);
  const a = d.getElementById('relative');
  assert.equal(d.baseURI, 'https://example.com/assets/');
  assert.equal(a.baseURI, d.baseURI);
  assert.equal(d.createTextNode('x').baseURI, d.baseURI);
  assert.equal(d.URL, 'https://example.com/shop/list?old=1#old');
  assert.equal(d.documentURI, d.URL);
  assert.equal(base.href, 'https://example.com/assets/');
  const { document: other } = createEnvironment('', { url: 'https://other.example/root/' });
  other.body.append(other.adoptNode(a));
  assert.equal(a.href, 'https://other.example/root/edit');
  assert.equal(a.baseURI, other.URL);
  window.history.replaceState(null, '', '/new/location');
  base.remove();
  assert.equal(d.getElementById('root').href, 'https://example.com/orders/7');
  assert.equal(d.querySelector('img').src, 'https://example.com/new/photo.png');
  const inert = d.implementation.createHTMLDocument('');
  assert.equal(inert.URL, 'about:blank');
  assert.equal(inert.baseURI, 'about:blank');
  const link = inert.createElement('a'); link.href = 'relative';
  assert.equal(link.href, 'relative');
});

test('URL reflections and decomposed setters match current Chrome 158 control', async () => {
  const { readFile } = await import('node:fs/promises');
  const { createHash } = await import('node:crypto');
  const { runInNewContext } = await import('node:vm');
  const probe = await readFile(new URL('./fixtures/url-properties/probe.js', import.meta.url), 'utf8');
  const control = JSON.parse(await readFile(new URL('./fixtures/url-properties/chrome158.json', import.meta.url), 'utf8'));
  assert.equal(createHash('sha256').update(probe).digest('hex'), control.probeSha256);
  assert.equal(control.browser, '158.0.8127.88');
  const { document } = fresh();
  const actual = JSON.parse(JSON.stringify(runInNewContext(probe, { document })));
  assert.deepEqual(actual, control.result);
});

test('invalid form action serialization retains Chromium special-URL host handling', () => {
  const { document } = fresh();
  const form = document.querySelector('form');
  for (const [raw, expected] of [
    ['https://', 'https:'], ['http://bad host', 'http://bad%20host/'],
    ['HTTP://BAD%zz?x', 'http://bad%25zz/?x'], ['https://%41%2f[x]/path', 'https://a%2F[x]/path'],
    ['http://[INVALID]/x', 'http://[invalid]/x'], ['http://%zz', 'http://%25zz/'],
    ['nosuch:abc', 'nosuch:abc'],
  ]) { form.action = raw; assert.equal(form.action, expected); }
});

test('hyperlink setter conversion precedes URL reads and preserves exceptions (Chrome 158)', async () => {
  const { readFile } = await import('node:fs/promises');
  const { createHash } = await import('node:crypto');
  const { runInNewContext } = await import('node:vm');
  const probe = await readFile(new URL('./fixtures/url-properties/setter-conversion-probe.js', import.meta.url), 'utf8');
  const control = JSON.parse(await readFile(new URL('./fixtures/url-properties/setter-conversion-chrome158.json', import.meta.url), 'utf8'));
  assert.equal(createHash('sha256').update(probe).digest('hex'), control.probeSha256);
  const { document } = fresh();
  assert.deepEqual(JSON.parse(JSON.stringify(runInNewContext(probe, { document }))), control.result);
});

test('document bases freeze before the first read and refresh only at base lifecycle boundaries (#593)', () => {
  const env = createEnvironment('<base href="assets/"><a href="edit"></a>', { url: 'https://example.com/shop/list' });
  const { document: d, window: w } = env;
  w.history.replaceState(null, '', '/new/list');
  const base = d.querySelector('base'), link = d.querySelector('a');
  assert.equal(base.href, 'https://example.com/new/assets/');
  assert.equal(d.baseURI, 'https://example.com/shop/assets/');
  assert.equal(link.href, 'https://example.com/shop/assets/edit');
  d.body.append(d.createElement('span'));
  d.body.setAttribute('data-unrelated', 'yes');
  base.setAttribute('data-unrelated', 'yes');
  assert.equal(d.baseURI, 'https://example.com/shop/assets/');
  base.setAttribute('href', 'assets/');
  assert.equal(d.baseURI, 'https://example.com/new/assets/');
  w.history.replaceState(null, '', '/third/list');
  base.remove();
  assert.equal(d.baseURI, 'https://example.com/third/list');
  d.head.append(base);
  assert.equal(d.baseURI, 'https://example.com/third/assets/');
  w.history.replaceState(null, '', '/fourth/list');
  base.removeAttribute('href');
  assert.equal(d.baseURI, 'https://example.com/fourth/list');
  base.href = 'assets/';
  assert.equal(d.baseURI, 'https://example.com/fourth/assets/');
  env.reset();
  w.history.replaceState(null, '', '/after-reset/list');
  assert.equal(d.baseURI, 'https://example.com/shop/assets/');
});

test('first-base reorder, subtree replacement, adoption and inert bases use their own freeze boundaries', () => {
  const { document: d, window: w } = createEnvironment('<base id=a href="one/"><base id=b href="two/">', { url: 'https://example.com/start/list' });
  const a = d.getElementById('a'), b = d.getElementById('b');
  w.history.replaceState(null, '', '/changed/list');
  b.href = 'later/';
  assert.equal(d.baseURI, 'https://example.com/changed/one/');
  a.before(b);
  assert.equal(d.baseURI, 'https://example.com/changed/later/');
  w.history.replaceState(null, '', '/again/list');
  b.remove();
  assert.equal(d.baseURI, 'https://example.com/again/one/');
  const other = createEnvironment('', { url: 'https://other.example/path/list' });
  other.document.head.append(a);
  other.window.history.replaceState(null, '', '/different/list');
  assert.equal(other.document.baseURI, 'https://other.example/path/one/');
  assert.equal(a.href, 'https://other.example/different/one/');
  d.head.innerHTML = '<base href="fresh/">';
  w.history.replaceState(null, '', '/last/list');
  assert.equal(d.baseURI, 'https://example.com/again/fresh/');
  d.head.textContent = '';
  assert.equal(d.baseURI, 'https://example.com/last/list');
  d.head.replaceChildren(d.createElementNS('http://www.w3.org/2000/svg', 'base'));
  d.head.firstChild.setAttribute('href', '/ignored/');
  const template = d.createElement('template'); template.innerHTML = '<base href="/inert/">'; d.body.append(template);
  const shadow = d.body.attachShadow({mode: 'open'}); shadow.innerHTML = '<base href="/shadow/">';
  assert.equal(d.baseURI, 'https://example.com/last/list');
});

test('base href conversion completes before freezing in its resulting owner document', () => {
  const {document, window} = createEnvironment('<base href="old/">', {url:'https://example.com/start/list'});
  const base = document.querySelector('base');
  base.setAttribute('href', {toString() { window.history.replaceState(null, '', '/converted/list'); return 'new/'; }});
  window.history.replaceState(null, '', '/later/list');
  assert.equal(document.baseURI, 'https://example.com/converted/new/');
  assert.throws(() => base.setAttribute('href', {toString() { throw new Error('conversion'); }}), /conversion/);
  assert.equal(document.baseURI, 'https://example.com/converted/new/');
});

test('frozen document base lifecycle matches all 31 fresh Chrome 158 observations (#593)', async () => {
  const {readFile} = await import('node:fs/promises');
  const {createHash} = await import('node:crypto');
  const probe = await readFile(new URL('../crates/turbo-dom-browser-env/tests/oracles/frozen-base-593/probe.js', import.meta.url), 'utf8');
  const control = JSON.parse(await readFile(new URL('../crates/turbo-dom-browser-env/tests/oracles/frozen-base-593/chrome158-final.json', import.meta.url), 'utf8'));
  assert.equal(createHash('sha256').update(probe).digest('hex'), control.probeSha256);
  assert.equal(control.browser, '158.0.8127.88');
  const {document, window} = createEnvironment('', {url: 'https://example.com/shop/list'});
  const actual = Function('document', 'history', `return ${probe}`)(document, window.history);
  assert.deepEqual(actual, control.rows);
});

test('connected base notifications and conversion ordering match the extra fresh Chrome 158 control', async () => {
  const {readFile} = await import('node:fs/promises');
  const {createHash} = await import('node:crypto');
  const probe = await readFile(new URL('../crates/turbo-dom-browser-env/tests/oracles/frozen-base-593/probe-extra.js', import.meta.url), 'utf8');
  const control = JSON.parse(await readFile(new URL('../crates/turbo-dom-browser-env/tests/oracles/frozen-base-593/chrome158-boundaries-final.json', import.meta.url), 'utf8'));
  assert.equal(createHash('sha256').update(probe).digest('hex'), control.probeSha256);
  const {document, window} = createEnvironment('', {url: 'https://example.com/shop/list'});
  assert.deepEqual(Function('document', 'history', `return ${probe}`)(document, window.history), control.rows);
});

test('all NamedNodeMap access routes share base attribute write notifications', () => {
  const {document, window} = createEnvironment('<base href="assets/">', {url:'https://example.com/start/list'});
  const base = document.querySelector('base');
  const routes = [attrs => attrs.getNamedItem('href'), attrs => attrs.getNamedItemNS(null, 'href'), attrs => attrs.item(0), attrs => attrs[0], attrs => [...attrs][0]];
  for (let i = 0; i < routes.length; i++) {
    window.history.replaceState(null, '', `/route${i}/list`);
    routes[i](base.attributes).value = 'assets/';
    assert.equal(document.baseURI, `https://example.com/route${i}/assets/`);
  }
});

test('wholesale removal of an inactive base refreshes while ordinary replacement does not', () => {
  const {document, window} = createEnvironment('<base href="assets/"><body><section><base></section><div>ordinary</div>', {url:'https://example.com/start/list'});
  window.history.replaceState(null, '', '/changed/list');
  document.querySelector('div').textContent = '';
  assert.equal(document.baseURI, 'https://example.com/start/assets/');
  document.querySelector('section').textContent = '';
  assert.equal(document.baseURI, 'https://example.com/changed/assets/');
});

test('captured attribute writes and whitespace bases match fresh Chrome 158 boundaries', async () => {
  const {readFile} = await import('node:fs/promises');
  const {createHash} = await import('node:crypto');
  const probe = await readFile(new URL('../crates/turbo-dom-browser-env/tests/oracles/frozen-base-593/probe-attrs.js', import.meta.url), 'utf8');
  const control = JSON.parse(await readFile(new URL('../crates/turbo-dom-browser-env/tests/oracles/frozen-base-593/chrome158-attrs.json', import.meta.url), 'utf8'));
  assert.equal(createHash('sha256').update(probe).digest('hex'), control.probeSha256);
  const {document, window} = createEnvironment('', {url: 'https://example.com/start/list'});
  assert.deepEqual(Function('document', 'history', `return ${probe}`)(document, window.history), control.rows);
});

test('base bookkeeping bypasses overridden public DOM methods like fresh Chrome', async () => {
  const {readFile} = await import('node:fs/promises');
  const {createHash} = await import('node:crypto');
  const probe = await readFile(new URL('../crates/turbo-dom-browser-env/tests/oracles/frozen-base-593/probe-trusted.js', import.meta.url), 'utf8');
  const control = JSON.parse(await readFile(new URL('../crates/turbo-dom-browser-env/tests/oracles/frozen-base-593/chrome158-trusted.json', import.meta.url), 'utf8'));
  assert.equal(createHash('sha256').update(probe).digest('hex'), control.probeSha256);
  const {document, window} = createEnvironment('', {url: 'https://example.com/start/list'});
  assert.deepEqual(Function('document', 'history', `return ${probe}`)(document, window.history), control.rows);
});

test('attached and detached Attr snapshots reject Symbols without mutating base state', () => {
  const {document, window} = createEnvironment('<base href="assets/">', {url:'https://example.com/start/list'});
  const base = document.querySelector('base'), attached = base.getAttributeNode('href');
  window.history.replaceState(null, '', '/new/list');
  assert.throws(() => { attached.value = Symbol('href'); }, TypeError);
  assert.equal(base.getAttribute('href'), 'assets/');
  assert.equal(attached.value, 'assets/');
  assert.equal(document.baseURI, 'https://example.com/start/assets/');
  base.removeAttribute('href');
  base.href = 'replacement/';
  window.history.replaceState(null, '', '/last/list');
  assert.throws(() => { attached.value = Symbol('detached'); }, TypeError);
  assert.equal(attached.value, 'assets/');
  assert.equal(base.getAttribute('href'), 'replacement/');
  assert.equal(document.baseURI, 'https://example.com/new/replacement/');
  const sentinel = {};
  for (const attr of [attached, base.attributes.getNamedItem('href')]) {
    let conversions = 0;
    assert.throws(() => { attr.value = {toString() { conversions++; throw sentinel; }}; }, error => error === sentinel);
    assert.equal(conversions, 1);
    assert.equal(base.getAttribute('href'), 'replacement/');
    assert.equal(document.baseURI, 'https://example.com/new/replacement/');
  }
  let conversions = 0;
  assert.throws(() => { attached.value = {[Symbol.toPrimitive]() { conversions++; return Symbol('converted'); }}; }, TypeError);
  assert.equal(conversions, 1);
  assert.equal(attached.value, 'assets/');
});

test('invalid special form action canonicalizes its suffix like Chrome 158', async () => {
  const { readFileSync } = await import('node:fs');
  const { runInNewContext } = await import('node:vm');
  const { createHash } = await import('node:crypto');
  const root = new URL('./fixtures/url-invalid-round4/', import.meta.url);
  const source = readFileSync(new URL('probe.js', root), 'utf8');
  const control = JSON.parse(readFileSync(new URL('chrome158.json', root), 'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'), control.probeSha256);
  const { document } = fresh();
  assert.deepEqual(JSON.parse(JSON.stringify(runInNewContext(source, { document }))), control.rows);
  const form = document.createElement('form');
  for (const [raw] of control.rows) { form.action = raw; assert.equal(form.getAttribute('action'), raw); }
});
