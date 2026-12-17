import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { createEnvironment } from '../src/runtime/index.mjs';
import { dispatchHostTouches } from '../src/runtime/touch-device.mjs';

const read = (name) =>
  readFileSync(new URL('../crates/turbo-dom-browser-env/src/touch_gate_' + name, import.meta.url), 'utf8');
const observe = read('probe.js');
const control = JSON.parse(read('chrome158.json'));
const fixture = Function('document', 'window', 'phase', '(' + observe + ')(phase)');

// All fixture children occupy the same square. Ignore HTML inert subtrees.
function square(document) {
  let el = document.getElementById('s') || document.getElementById('a');
  const sibling = document.getElementById('b');
  if (sibling && (!el || el.hasAttribute('inert'))) return sibling;
  for (let parent = el; parent; parent = parent.parentElement)
    if (parent.namespaceURI === 'http://www.w3.org/1999/xhtml' && parent.hasAttribute('inert'))
      el = parent.parentElement;
  return el;
}
function tap(window, hit, phase, policy, focus = (el) => el.localName === 'button') {
  dispatchHostTouches(window, phase, [{ hit, id: 7, x: 50, y: 50 }], focus, policy);
}

test('trusted touch compatibility matches the Chrome 158 activation control', () => {
  assert.equal(createHash('sha256').update(observe).digest('hex'), control.probeSha256);
  for (const [name, expected] of Object.entries(control.results)) {
    const { window, document } = createEnvironment();
    fixture(document, window, name);
    const hit = square(document);
    const policy = () => square(document);
    tap(window, hit, 'pointerDown', policy);
    tap(window, hit, 'pointerUp', policy);
    assert.deepEqual(window.gate, expected, name);
  }
});

test('inert starts and stale or missing live hits cannot synthesize a click', () => {
  for (const phase of [0, 1, 2, 3]) {
    const { window, document } = createEnvironment(
      '<body><div inert><button>first</button></div><button id=b>second</button>',
    );
    const invalid = document.querySelector('button'),
      hit = document.getElementById('b');
    assert.throws(() => tap(window, invalid, 'pointerDown'), /Inert touch hit/);
    const seen = [];
    for (const name of ['touchend', 'mousemove', 'mousedown', 'mouseup', 'click'])
      document.addEventListener(name, (e) => seen.push([name, e.defaultPrevented]));
    let calls = 0;
    const policy = (x, y) => {
      assert.deepEqual([x, y], [50, 50]);
      return ++calls === phase ? null : hit;
    };
    tap(window, hit, 'pointerDown', policy);
    if (!phase) hit.setAttribute('inert', '');
    tap(window, hit, 'pointerUp', policy);
    assert.deepEqual(
      seen,
      [
        ['touchend', false],
        ['mousemove', false],
        ['mousedown', false],
      ].slice(0, phase || 1),
    );
  }
});

test('disabled controls use private attributes and block real mouse activation only', () => {
  for (const tag of ['button', 'input', 'textarea', 'select', 'option', 'optgroup']) {
    const { window, document } = createEnvironment();
    const hit = document.body.appendChild(document.createElement(tag));
    hit.setAttribute('disabled', '');
    let reads = 0;
    for (const key of ['disabled', 'getAttribute', 'hasAttribute', 'localName', 'inert', 'namespaceURI'])
      Object.defineProperty(hit, key, {
        get() {
          reads++;
          throw Error('guest ' + key);
        },
      });
    const seen = [];
    for (const name of ['touchend', 'mousemove', 'mousedown', 'mouseup', 'click'])
      hit.addEventListener(name, (e) => seen.push([name, e.isTrusted]));
    tap(window, hit, 'pointerDown');
    tap(window, hit, 'pointerUp');
    assert.deepEqual(seen, [
      ['touchend', true],
      ['mousemove', true],
    ]);
    assert.equal(reads, 0);
  }
});

test('a disabled parent clips only trusted compatibility events', () => {
  const { window, document } = createEnvironment('<body><button disabled><span id=s></span></button>');
  const hit = document.getElementById('s');
  const seen = [];
  let retained;
  hit.addEventListener('click', (e) => {
    retained = e;
    seen.push(['child', e.isTrusted]);
  });
  document.addEventListener('click', (e) => seen.push(['document', e.isTrusted]));
  tap(window, hit, 'pointerDown');
  tap(window, hit, 'pointerUp');
  hit.dispatchEvent(retained, true);
  assert.deepEqual(seen, [
    ['child', true],
    ['child', false],
    ['document', false],
  ]);
});

test('an npm open dialog does not escape inherited inertness or confer a modal privilege', () => {
  const { window, document } = createEnvironment(
    '<body><section inert><dialog open><button>tap</button></dialog></section>',
  );
  const dialog = document.querySelector('dialog'),
    hit = document.querySelector('button');
  assert.ok(dialog instanceof window.HTMLDialogElement);
  assert.ok(dialog.hasAttribute('open'));
  let reads = 0,
    clicks = 0;
  Object.defineProperty(dialog, 'matches', {
    get() {
      reads++;
      throw Error('guest matches');
    },
  });
  hit.addEventListener('click', () => clicks++);
  assert.throws(() => tap(window, hit, 'pointerDown'), /Inert touch hit/);
  dialog.parentNode.removeAttribute('inert');
  dialog.setAttribute('inert', '');
  assert.throws(() => tap(window, hit, 'pointerDown'), /Inert touch hit/);
  dialog.removeAttribute('inert');
  tap(window, hit, 'pointerDown');
  tap(window, hit, 'pointerUp');
  assert.equal(clicks, 1);
  assert.equal(reads, 0);
});
