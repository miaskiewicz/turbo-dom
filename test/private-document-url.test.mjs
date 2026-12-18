import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';
import { privateDocumentURL } from '../src/runtime/url-reflection.mjs';

test('private document URL follows navigation and ignores public shadows', () => {
  const env = createEnvironment('<!doctype html><body></body>', {url: 'https://example.test/a'});
  const foreign = createEnvironment('<!doctype html><body></body>', {url: 'https://other.test/x'});
  const {window, document} = env;
  try {
    assert.equal(privateDocumentURL(document), 'https://example.test/a');
    const location = window.location, history = window.history;
    history.pushState({}, '', '/b');
    assert.equal(privateDocumentURL(document), 'https://example.test/b');
    history.replaceState({}, '', '/c');
    location.hash = '#part';
    assert.equal(privateDocumentURL(document), 'https://example.test/c#part');
    let calls = 0;
    const view = Object.getOwnPropertyDescriptor(document, 'defaultView');
    Object.defineProperty(document, 'defaultView', {configurable: true, get() { calls++; throw Error('guest view'); }});
    Object.defineProperty(location, 'href', {configurable: true, get() { calls++; throw Error('guest href'); }});
    const href = Object.getOwnPropertyDescriptor(URL.prototype, 'href');
    const weakGet = WeakMap.prototype.get;
    try {
      Object.defineProperty(URL.prototype, 'href', {configurable: true, get() { calls++; throw Error('guest URL'); }});
      WeakMap.prototype.get = function () { calls++; throw Error('guest WeakMap'); };
      assert.equal(privateDocumentURL(document), 'https://example.test/c#part');
      assert.equal(privateDocumentURL(foreign.document), 'https://other.test/x');
    } finally { Object.defineProperty(URL.prototype, 'href', href); WeakMap.prototype.get = weakGet; Object.defineProperty(document, 'defaultView', view); }
    assert.equal(calls, 0);
    const detached = document.implementation.createHTMLDocument('x');
    Object.defineProperty(detached, 'defaultView', {get() { throw Error('guest detached view'); }});
    assert.equal(privateDocumentURL(detached), 'about:blank');
    env.reset();
    assert.equal(privateDocumentURL(document), 'https://example.test/a');
  } finally { env.reset(); foreign.reset(); }
});

test('private URL state stays genuine when the global constructor is replaced', () => {
  const env = createEnvironment('<!doctype html><body></body>', {url: 'https://example.test/initial'});
  const original = globalThis.URL;
  let calls = 0;
  try {
    globalThis.URL = function () { calls++; throw Error('guest URL'); };
    void env.window.location;
    assert.equal(privateDocumentURL(env.document), 'https://example.test/initial');
  } finally { globalThis.URL = original; env.reset(); }
  assert.equal(calls, 0);
});

test('object URL options remain lazy and private moves cannot read them early', () => {
  let calls = 0;
  const url = {toString() { calls++; return 'https://example.test/lazy'; }};
  const env = createEnvironment('<!doctype html><body></body>', {url});
  try {
    assert.equal(calls, 0);
    assert.equal(privateDocumentURL(env.document), undefined);
    assert.equal(calls, 0);
    void env.window.location;
    assert.equal(calls, 1);
    assert.equal(privateDocumentURL(env.document), 'https://example.test/lazy');
  } finally { env.reset(); }
});
