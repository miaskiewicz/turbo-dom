import {test} from 'node:test';
import assert from 'node:assert/strict';
import {Document, Node} from '../src/runtime/dom.mjs';
import {makeCustomElements, removedNode, withReactions} from '../src/runtime/custom-elements.mjs';
import {createEnvironment} from '../src/runtime/index.mjs';

test('removal traversal does not invoke a nodeType getter during a move', () => {
  const doc = new Document(), old = doc.createElement('old'), node = doc.createElement('a'), dest = doc.createElement('b');
  doc.append(old); old.append(node); makeCustomElements(doc);
  let calls = 0;
  Object.defineProperty(node, 'nodeType', {get() { calls++; node.append(dest); return 1; }});
  Node.prototype.insertBefore.call(dest, node, null);
  const parent = Object.getOwnPropertyDescriptor(Node.prototype, 'parentNode').get;
  assert.equal(calls, 0); assert.equal(parent.call(node), dest); assert.equal(parent.call(dest), null);
});

test('custom-element walk uses private state, children and closed shadow links', () => {
  const {document, window} = createEnvironment(), seen = [];
  let inner, light;
  class Probe extends window.HTMLElement { disconnectedCallback() { seen.push(this === inner ? 'shadow' : 'light'); } }
  window.customElements.define('x-probe', Probe);
  const root = document.createElement('div'), shadow = root.attachShadow({mode:'closed'});
  inner = document.createElement('x-probe'); light = document.createElement('x-probe');
  shadow.append(inner); root.append(light); document.body.append(root);
  for (const node of [root, inner, light]) {
    for (const name of ['__ce', '__ceIs', 'nodeType', '__children', '__shadow'])
      Object.defineProperty(node, name, {get() { throw Error(name); }});
  }
  Object.defineProperty(shadow, '__children', {get() { throw Error('shadow children'); }});
  withReactions(removedNode, null, [root]);
  assert.deepEqual(seen, ['shadow', 'light']);
});

test('custom-element upgrade and removal do not read an overridden nodeType', async () => {
  const {readFileSync} = await import('node:fs');
  const expected = JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-private-ce-state-wip/ce-state-hostile-chrome.json', import.meta.url))).result;
  const {document, window} = createEnvironment('<!doctype html><body><x-probe></x-probe></body>');
  const el = document.body.firstChild, events = [];
  let calls = 0;
  class Probe extends window.HTMLElement {
    constructor() { super(); Object.defineProperty(this, 'nodeType', {get() { calls++; throw Error('nodeType getter'); }}); }
    connectedCallback() { events.push('connected'); }
    disconnectedCallback() { events.push('disconnected'); }
  }
  window.customElements.define('x-probe', Probe); el.remove();
  assert.deepEqual({calls, events}, expected);
});

test('custom-element state checks do not call a replaced Set.has', async () => {
  const {setCustomElementState, PRECUSTOMIZED} = await import('../src/runtime/custom-elements.mjs');
  const doc = new Document().implementation.createHTMLDocument(''), el = doc.createElement('div'), original = Set.prototype.has;
  let calls = 0;
  try {
    Set.prototype.has = function() { calls++; throw Error('Set.has'); };
    setCustomElementState(el, PRECUSTOMIZED);
  } finally { Set.prototype.has = original; }
  assert.equal(calls, 0);
});

test('custom-element state changes do not use public owner or touch hooks', async () => {
  const {setCustomElementState, PRECUSTOMIZED} = await import('../src/runtime/custom-elements.mjs');
  const doc = new Document().implementation.createHTMLDocument(''), el = doc.createElement('div');
  let calls = 0;
  Object.defineProperty(el, 'ownerDocument', {get() { calls++; throw Error('ownerDocument'); }});
  Object.defineProperty(doc, '__touch', {get() { calls++; throw Error('__touch'); }});
  assert.equal(setCustomElementState(el, PRECUSTOMIZED), true);
  assert.equal(calls, 0);
});

test('parsed custom is-value uses private owner and captured buffer reader', async () => {
  const {isValue} = await import('../src/runtime/custom-elements.mjs');
  const {Buffer} = await import('../src/runtime/buffer.mjs');
  const {document} = createEnvironment('<!doctype html><body><button id="b" is="x-b"></button></body>');
  const el = document.getElementById('b'), original = Buffer.prototype.attrGet;
  let calls = 0;
  Object.defineProperty(el, 'ownerDocument', {get() { calls++; throw Error('ownerDocument'); }});
  Object.defineProperty(el, '__attrIdx', {get() { calls++; throw Error('__attrIdx'); }});
  try { Buffer.prototype.attrGet = function() { calls++; throw Error('attrGet'); }; assert.equal(isValue(el), 'x-b'); }
  finally { Buffer.prototype.attrGet = original; }
  assert.equal(calls, 0);
});

async function parsedIsScenario() {
  const {readFileSync} = await import('node:fs');
  const expected = JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-private-ce-state-wip/ce-parsed-is-chrome.json', import.meta.url))).result;
  const {document, window} = createEnvironment(), parser = new window.DOMParser();
  const source = parser.parseFromString('<button id="removed" is="x-b"></button><button id="changed" is="x-b"></button><button id="added"></button>', 'text/html');
  const a = source.getElementById('removed'), c = source.getElementById('changed'), n = source.getElementById('added');
  a.removeAttribute('is'); c.setAttribute('is', 'x-c'); n.setAttribute('is', 'x-b');
  const clone = c.cloneNode(); clone.id = 'clone';
  for (const el of [a, c, n, clone]) document.body.appendChild(document.adoptNode(el));
  const events = [];
  class B extends window.HTMLButtonElement { constructor() { super(); events.push('b:' + this.id); } }
  class C extends window.HTMLButtonElement { constructor() { super(); events.push('c:' + this.id); } }
  window.customElements.define('x-b', B, {extends:'button'}); window.customElements.define('x-c', C, {extends:'button'});
  const states = [a,c,n,clone].map(el => [el.id, el instanceof B, el instanceof C, el.getAttribute('is')]);
  return {expected, events, states};
}

test('parsed is-values survive edits, cloning and adoption', async () => {
  const {expected, events, states} = await parsedIsScenario();
  assert.deepEqual(events, expected.events);
  assert.deepEqual(states.map(([id,,,is]) => [id, is]), expected.states.map(([id,,,is]) => [id, is]));
});

test('customized built-ins have distinct instanceof results', async () => {
  const {expected, states} = await parsedIsScenario();
  assert.deepEqual(states, expected.states);
});

test('custom-element upgrade ignores replaced Array.pop', async () => {
  const {readFileSync} = await import('node:fs');
  const expected = JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-private-ce-state-wip/ce-stack-chrome.json', import.meta.url))).result;
  const {document, window} = createEnvironment('<!doctype html><body><x-probe></x-probe></body>');
  const el = document.body.firstChild, events = [], original = Array.prototype.pop;
  let calls = 0;
  class Probe extends window.HTMLElement {
    constructor() { super(); Array.prototype.pop = function() { calls++; throw Error('pop'); }; }
    connectedCallback() { events.push('connected'); }
  }
  try { window.customElements.define('x-probe', Probe); } finally { Array.prototype.pop = original; }
  assert.deepEqual({calls, events, upgraded: el instanceof Probe}, expected);
});

test('nested custom-element upgrades preserve construction stack order', async () => {
  const {readFileSync} = await import('node:fs');
  const expected = JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-private-ce-state-wip/ce-stack-nested-chrome.json', import.meta.url))).result;
  const {document, window} = createEnvironment('<!doctype html><body><x-probe id="a"></x-probe><x-probe id="b"></x-probe></body>');
  const second = document.getElementById('b'), events = [];
  class Probe extends window.HTMLElement {
    constructor() { super(); events.push('ctor:' + this.id); if (this.id === 'a') window.customElements.upgrade(second); }
    connectedCallback() { events.push('connected:' + this.id); }
  }
  window.customElements.define('x-probe', Probe);
  assert.deepEqual({events}, expected);
});

test('nested failed upgrades restore the construction stack', async () => {
  const {readFileSync} = await import('node:fs');
  const expected = JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-private-ce-state-wip/ce-stack-throw-chrome.json', import.meta.url))).result;
  const {document, window} = createEnvironment('<!doctype html><body><x-probe id="a"></x-probe><x-probe id="b"></x-probe></body>');
  const second = document.getElementById('b'), later = document.createElement('x-probe'), events = [];
  later.id = 'c'; window.reportError = () => {};
  class Probe extends window.HTMLElement {
    constructor() { super(); events.push('ctor:' + this.id); if (this.id === 'a') { window.customElements.upgrade(second); events.push('outer resumes'); } if (this.id === 'b') throw Error('inner'); }
    connectedCallback() { events.push('connected:' + this.id); }
  }
  window.customElements.define('x-probe', Probe); window.customElements.upgrade(later);
  assert.deepEqual({events}, expected);
});

test('custom-element upgrade ignores replaced constructor intrinsics', async () => {
  const {readFileSync} = await import('node:fs');
  const expected = JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-private-ce-state-wip/ce-intrinsics-chrome.json', import.meta.url))).result;
  const {document, window} = createEnvironment('<!doctype html><body><x-probe></x-probe></body>');
  const el = document.body.firstChild, events = [], oldConstruct = Reflect.construct, oldProto = Object.setPrototypeOf;
  let calls = 0;
  class Probe extends window.HTMLElement { connectedCallback() { events.push('connected'); } }
  try {
    Reflect.construct = function() { calls++; throw Error('construct'); };
    Object.setPrototypeOf = function() { calls++; throw Error('setPrototypeOf'); };
    window.customElements.define('x-probe', Probe);
  } finally { Reflect.construct = oldConstruct; Object.setPrototypeOf = oldProto; }
  assert.deepEqual({calls, events, upgraded: el instanceof Probe}, expected);
});
