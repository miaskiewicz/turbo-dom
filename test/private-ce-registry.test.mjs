import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import vm from 'node:vm';
import { createEnvironment, DOMParser } from '../src/runtime/index.mjs';

test('custom-element lifecycle ignores a hostile document registry expando', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  const {document, window} = env;
  const log = [];
  try {
    class XTest extends window.HTMLElement {
      connectedCallback() { log.push('connected'); }
      disconnectedCallback() { log.push('disconnected'); }
      adoptedCallback() { log.push('adopted'); }
    }
    Object.defineProperty(document, '__ceRegistry', {configurable:true, get() { throw new Error('registry getter'); }, set() { throw new Error('registry setter'); }});
    window.customElements.define('x-private-test', XTest);
    const el = document.createElement('x-private-test');
    document.body.appendChild(el);
    el.remove();
    const other = new DOMParser().parseFromString('<!doctype html><body></body>', 'text/html');
    Object.defineProperty(other, '__ceRegistry', {configurable:true, get() { throw new Error('other getter'); }, set() { throw new Error('other setter'); }});
    other.adoptNode(el);
    other.body.appendChild(el);
    assert.deepEqual(log, ['connected', 'disconnected', 'adopted', 'connected']);
  } finally { env.reset(); }
});

test('reset drops the old registry even with a hostile expando', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  const {document, window} = env;
  try {
    class OldElement extends window.HTMLElement {}
    window.customElements.define('x-before-reset', OldElement);
    Object.defineProperty(document, '__ceRegistry', {configurable:true, get() { throw new Error('registry getter'); }, set() { throw new Error('registry setter'); }});
    env.reset();
    assert.equal(window.customElements.get('x-before-reset'), undefined);
    assert.equal(document.createElement('x-before-reset') instanceof OldElement, false);
    class NewElement extends window.HTMLElement {}
    window.customElements.define('x-after-reset', NewElement);
    assert.equal(document.createElement('x-after-reset') instanceof NewElement, true);
  } finally { env.reset(); }
});

test('registry marker cannot forge or disable definitions', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  const {document, window} = env;
  try {
    document.__ceRegistry = {defs: new Map()};
    const unknown = document.createElement('x-not-defined');
    assert.equal(unknown.localName, 'x-not-defined');
    class XKnown extends window.HTMLElement {}
    window.customElements.define('x-known', XKnown);
    document.__ceRegistry = undefined;
    assert.equal(document.createElement('x-known') instanceof XKnown, true);
  } finally { env.reset(); }
});

test('registry lifecycle matches pinned Chrome', () => {
  const probe = readFileSync(new URL('./fixtures/private-ce-registry-probe.js', import.meta.url), 'utf8');
  const chrome = JSON.parse(readFileSync(new URL('./fixtures/private-ce-registry-chrome158.json', import.meta.url), 'utf8'));
  assert.equal(createHash('sha256').update(probe).digest('hex'), chrome.probeSha256);
  const env = createEnvironment('<!doctype html><body></body>');
  try {
    const result = vm.runInNewContext(probe, {document:env.document, HTMLElement:env.window.HTMLElement, customElements:env.window.customElements, DOMParser});
    assert.deepEqual(JSON.parse(JSON.stringify(result)), chrome.result);
  } finally { env.reset(); }
});

test('registry maps do not escape through patched collection methods', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  const registry = env.window.customElements;
  class XPrivate extends env.window.HTMLElement {}
  const captured = [];
  const mapSet = Map.prototype.set, mapGet = Map.prototype.get, weakSet = WeakMap.prototype.set, weakGet = WeakMap.prototype.get;
  try {
    Map.prototype.set = function(key, value) { if (key === 'x-secret-map') captured.push(this, value); return Reflect.apply(mapSet, this, [key, value]); };
    Map.prototype.get = function(key) { const result = Reflect.apply(mapGet, this, [key]); if (key === 'x-secret-map') captured.push(this, result); return result; };
    WeakMap.prototype.set = function(key, value) { if (key === XPrivate) captured.push(this, value); return Reflect.apply(weakSet, this, [key, value]); };
    WeakMap.prototype.get = function(key) { const result = Reflect.apply(weakGet, this, [key]); if (key === XPrivate) captured.push(this, result); return result; };
    registry.define('x-secret-map', XPrivate);
    assert.equal(registry.get('x-secret-map'), XPrivate);
    assert.equal(registry.getName(XPrivate), 'x-secret-map');
    new XPrivate();
  } finally {
    Map.prototype.set = mapSet; Map.prototype.get = mapGet;
    WeakMap.prototype.set = weakSet; WeakMap.prototype.get = weakGet;
    env.reset();
  }
  assert.deepEqual(captured, []);
});
