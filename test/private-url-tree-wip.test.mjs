import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createEnvironment} from '../src/runtime/index.mjs';

test('removing a custom element does not read its public owner getter', () => {
  const expected = JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-private-url-wip/ce-owner-hostile-chrome.json', import.meta.url))).result;
  const {document, window} = createEnvironment('<!doctype html><body><x-probe></x-probe></body>');
  const el = document.body.firstChild, events = [];
  let calls = 0;
  class Probe extends window.HTMLElement {
    constructor() { super(); Object.defineProperty(this, 'ownerDocument', {get() { calls++; throw Error('ownerDocument'); }}); }
    connectedCallback() { events.push('connected'); }
    disconnectedCallback() { events.push('disconnected'); }
  }
  window.customElements.define('x-probe', Probe); el.remove();
  assert.deepEqual({calls, events}, expected);
});

test('base-free tree mutations keep object URL options lazy', () => {
  let calls = 0;
  const url = {toString() { calls++; throw Error('URL conversion'); }};
  const {document} = createEnvironment('<!doctype html><body></body>', {url});
  const el = document.createElement('span'); document.body.append(el); el.remove();
  assert.equal(calls, 0);
});

test('base mutation resolves lazy URL before linking', () => {
  let linkedDuringConversion = null, base;
  const url = {toString() { linkedDuringConversion = base.parentNode !== null; return 'https://example.test/'; }};
  const {document} = createEnvironment('<!doctype html><head></head><body></body>', {url});
  base = document.createElement('base'); base.setAttribute('href', '/x/'); document.head.append(base);
  assert.equal(linkedDuringConversion, false);
});

test('private Window URL reader cannot be replaced with a guest callback', async () => {
  const {createWindowURLState, setWindowURLLocation, readWindowDocumentURL} = await import('../src/runtime/window-url-state.mjs');
  const {document} = createEnvironment('<!doctype html><body></body>', {url:'https://example.test/a'});
  let calls = 0;
  const bad = () => { calls++; throw Error('guest'); };
  assert.throws(() => createWindowURLState(document, bad), /already exists/);
  assert.throws(() => setWindowURLLocation({}, bad), /Invalid window URL state/);
  assert.equal(readWindowDocumentURL(document), 'https://example.test/a');
  assert.equal(calls, 0);
});

test('base-free parsed subtrees remain uninflated during removal', () => {
  const {document} = createEnvironment('<!doctype html><body><div><span>one</span><span>two</span></div></body>');
  const parent = document.body, root = parent.firstChild;
  assert.equal(root.__kids, null);
  parent.removeChild(root);
  assert.equal(root.__kids, null);
});

test('private base-tag summary is conservative for malformed tables', async () => {
  const {Buffer} = await import('../src/runtime/buffer.mjs');
  const make = tagNames => ({nodeType:[1],ns:[0],tagId:[0],tagNames,parent:[-1],firstChild:[-1],nextSib:[-1],textId:[-1],strings:[],pubId:[-1],sysId:[-1],attrStart:[-1],attrCount:[0]});
  const source = make(['div']), clean = new Buffer(source);
  source.tagNames[0] = 'base'; assert.equal(clean.mayHaveBaseTag(), false);
  assert.equal(new Buffer(make(['base'])).mayHaveBaseTag(), true);
  const bad = ['div']; let calls = 0;
  Object.defineProperty(bad, '0', {get() { calls++; throw Error('tagNames'); }});
  assert.equal(new Buffer(make(bad)).mayHaveBaseTag(), true);
  assert.equal(new Buffer(make(null)).mayHaveBaseTag(), true);
  assert.equal(calls, 0);
});

test('closed shadow base under parsed no-base ancestor refreshes light base', () => {
  const expected = JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-private-url-wip/base-shadow-no-base-chrome.json', import.meta.url))).result;
  const {document, window} = createEnvironment('<!doctype html><head></head><body><div id="outer"><div id="host"></div></div></body>', {url:'http://example.test/shop/list'});
  const outer = document.getElementById('outer'), host = document.getElementById('host'), base = document.createElement('base');
  base.href = 'assets/'; document.head.append(base);
  const before = new URL(document.baseURI).pathname, shadow = host.attachShadow({mode:'closed'}), hidden = document.createElement('base');
  hidden.href = 'ignored/'; shadow.append(hidden); window.history.replaceState(null, '', '/new/list'); outer.remove();
  assert.deepEqual({before, after:new URL(document.baseURI).pathname}, expected);
});

test('invalid tag IDs cannot certify base-free parser data', async () => {
  const {Buffer} = await import('../src/runtime/buffer.mjs');
  const make = tagId => ({nodeType:[1],ns:[0],tagId,tagNames:['div'],firstChild:[-1],nextSib:[-1],textId:[-1],strings:[],pubId:[-1],sysId:[-1],attrStart:[-1],attrCount:[0]});
  assert.equal(new Buffer(make([99])).mayHaveBaseTag(), true);
  assert.equal(new Buffer(make(null)).mayHaveBaseTag(), true);
});

test('cyclic parser edges cannot certify base-free data', async () => {
  const {Buffer} = await import('../src/runtime/buffer.mjs');
  const raw = {nodeType:[1],ns:[0],tagId:[0],tagNames:['div'],parent:[0],firstChild:[0],nextSib:[-1],textId:[-1],strings:[],pubId:[-1],sysId:[-1],attrStart:[-1],attrCount:[0]};
  assert.equal(new Buffer(raw).mayHaveBaseTag(), true);
});

test('orphaned, mismatched and cyclic parser links refuse the no-base shortcut', async () => {
  const {Buffer} = await import('../src/runtime/buffer.mjs');
  const make = () => ({nodeType:[1,1,1],ns:[0,0,0],tagId:[0,0,0],tagNames:['div'],parent:[-1,0,0],firstChild:[1,-1,-1],nextSib:[-1,2,-1],textId:[-1,-1,-1],strings:[],pubId:[-1,-1,-1],sysId:[-1,-1,-1],attrStart:[-1,-1,-1],attrCount:[0,0,0]});
  assert.equal(new Buffer(make()).mayHaveBaseTag(), false);
  for (const change of [r => {r.nextSib[2] = 1;}, r => {r.parent[2] = 1;}, r => {r.nextSib[1] = -1;}, r => {r.firstChild[0] = 99;}, r => {delete r.parent;}]) {
    const raw = make(); change(raw); assert.equal(new Buffer(raw).mayHaveBaseTag(), true);
  }
});

test('a second Window can be created for the same document', async () => {
  const {Document} = await import('../src/runtime/dom.mjs');
  const {createWindow} = await import('../src/runtime/window.mjs');
  const {readWindowDocumentURL, createWindowURLState} = await import('../src/runtime/window-url-state.mjs');
  const doc = new Document(), {window:first} = createWindow(doc, {url:'https://example.test/a'});
  const {window:second} = createWindow(doc, {url:'https://example.test/b'});
  assert.equal(readWindowDocumentURL(doc), 'https://example.test/b');
  first.history.replaceState(null, '', '/stale');
  assert.equal(readWindowDocumentURL(doc), 'https://example.test/b');
  second.history.replaceState(null, '', '/current');
  assert.equal(readWindowDocumentURL(doc), 'https://example.test/current');
  assert.throws(() => createWindowURLState(doc, 'https://evil.test/'), /already exists/);
});

test('oversized parser buffers cannot certify a no-base shortcut', async () => {
  const {Buffer} = await import('../src/runtime/buffer.mjs'), n = 1_000_001;
  const raw = {nodeType:new Uint8Array(n).fill(1), tagId:new Uint32Array(n), tagNames:['div'], parent:new Int32Array(n).fill(-1), firstChild:new Int32Array(n).fill(-1), nextSib:new Int32Array(n).fill(-1)};
  assert.equal(new Buffer(raw).mayHaveBaseTag(), true);
});

test('private parser summary ignores a replaced typed-array length getter', async () => {
  const {Buffer} = await import('../src/runtime/buffer.mjs'), proto = Object.getPrototypeOf(Uint8Array.prototype);
  const descriptor = Object.getOwnPropertyDescriptor(proto, 'length');
  const raw = {nodeType:new Uint8Array([1]), tagId:new Uint32Array([0]), tagNames:['div'], parent:new Int32Array([-1]), firstChild:new Int32Array([-1]), nextSib:new Int32Array([-1])};
  const buffer = new Buffer(raw); let calls = 0;
  try {
    Object.defineProperty(proto, 'length', {configurable:true, get() { calls++; throw Error('length'); }});
    assert.equal(buffer.mayHaveBaseTag(), false);
    assert.equal(new Buffer(raw).mayHaveBaseTag(), false);
  } finally { Object.defineProperty(proto, 'length', descriptor); }
  assert.equal(calls, 0);
});

test('base insertion ignores public attribute storage', () => {
  const expected = JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-private-url-wip/base-attrs-hostile-chrome.json', import.meta.url))).result;
  const {document} = createEnvironment('<!doctype html><head></head><body></body>', {url:'http://example.test/shop/list'});
  const base = document.createElement('base'); base.href = '/assets/'; let calls = 0, error = null, path = null;
  Object.defineProperty(base, '__attrs', {get() { calls++; throw Error('attrs'); }});
  try { document.head.append(base); } catch (e) { error = e.name; }
  try { path = new URL(document.baseURI).pathname; } catch { path = null; }
  assert.deepEqual({calls, error, connected:base.isConnected, path}, expected);
});

test('parser leaf nodes with children refuse the no-base shortcut', async () => {
  const {Buffer} = await import('../src/runtime/buffer.mjs');
  for (const kind of [3, 4, 7, 8, 10]) {
    const raw = {nodeType:[kind,1],ns:[0,0],tagId:[0,0],tagNames:['div'],parent:[-1,0],firstChild:[1,-1],nextSib:[-1,-1]};
    assert.equal(new Buffer(raw).mayHaveBaseTag(), true, `kind ${kind}`);
  }
});
