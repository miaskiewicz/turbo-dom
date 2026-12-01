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
