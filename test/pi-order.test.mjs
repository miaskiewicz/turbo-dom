import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { createEnvironment } from '../src/runtime/index.mjs';
import { orderPiAttributes } from '../src/runtime/pi-order.mjs';

const broadBytes = readFileSync(new URL('../crates/turbo-dom/src/rtdom/pi_order_chrome158.json', import.meta.url));
const chrome = JSON.parse(broadBytes);

test('PI reparsing follows 140 pinned Chrome order cases', () => {
  assert.equal(chrome.version, '158.0.8127.88');
  assert.equal(chrome.result.length, 140);
  assert.equal(createHash('sha256').update(broadBytes).digest('hex'), '2fd02d8cbd78028960089d2e620483f49a25089093a476414439905fd45fcb02');
  const { document } = createEnvironment('<html><body></body></html>');
  const xml = document.implementation.createDocument(null, 'root', null);
  for (const row of chrome.result) {
    const doc = row.mode === 'html' ? document : xml;
    const data = row.input.map((name, i) => `${name}="${i}"`).join(' ');
    const pi = doc.createProcessingInstruction('x', data);
    assert.deepEqual(pi.getAttributeNames(), row.output, `case ${row.index} ${row.mode}`);
  }
});

test('PI follows pinned Chrome boundary, collision and clone cases', () => {
  const edgeBytes = readFileSync(new URL('../crates/turbo-dom/src/rtdom/pi_order_edge_chrome158.json', import.meta.url));
  const edge = JSON.parse(edgeBytes);
  assert.equal(edge.version, '158.0.8127.88');
  assert.equal(edge.result.length, 384);
  assert.equal(createHash('sha256').update(edgeBytes).digest('hex'), '2a0fd703048d9f9935343efb64a23232e24b3468dcdfe741405f5e40f4f6ada2');
  const { document } = createEnvironment('<html><body></body></html>');
  const xml = document.implementation.createDocument(null, 'root', null);
  for (const row of edge.result) {
    const doc = row.mode.startsWith('html') ? document : xml;
    let pi;
    if (row.mode.endsWith('-clone')) {
      pi = doc.createProcessingInstruction('x', '');
      for (let i = 0; i < row.input.length; i++) pi.setAttribute(row.input[i], `${i}`);
      pi = pi.cloneNode();
    } else {
      const data = row.input.map((name, i) => `${name}="${i}"`).join(' ');
      pi = doc.createProcessingInstruction('x', data);
    }
    assert.deepEqual(pi.getAttributeNames(), row.output, `case ${row.index} ${row.mode}`);
  }
});

test('PI mutations retain live order until data is reparsed', () => {
  const { document } = createEnvironment('<html><body></body></html>');
  const pi = document.createProcessingInstruction('x', 'a="1" x="2"');
  pi.setAttribute('c', '3');
  assert.deepEqual(pi.getAttributeNames(), ['a', 'x', 'c']);
  assert.deepEqual(pi.cloneNode().getAttributeNames(), ['c', 'a', 'x']);
  pi.data = pi.data;
  assert.deepEqual(pi.getAttributeNames(), ['c', 'a', 'x']);
});

test('PI ordering keeps every entry even across a million repeated-bucket probes', () => {
  // Public PI parsing rejects duplicate names; this stresses the private probe sequence.
  const attrs = Array.from({length: 1500}, (_,i) => ['same', String(i)]);
  const result = orderPiAttributes(attrs);
  assert.equal(result.length,attrs.length);
  assert.deepEqual(new Set(result),new Set(attrs));
  assert.notEqual(result,attrs);
});

test('PI ordering resists patched array and map methods', () => {
  const { document } = createEnvironment('<html><body></body></html>');
  const pi = document.createProcessingInstruction('x', 'a="1" x="2" c="3"');
  const savedIndex = Object.getOwnPropertyDescriptor(Array.prototype, '0');
  const savedGet = Map.prototype.get, savedSet = Map.prototype.set;
  let names;
  try {
    Object.defineProperty(Array.prototype, '0', { configurable: true, set() { throw new Error('inherited index'); } });
    Map.prototype.get = Map.prototype.set = () => { throw new Error('patched map'); };
    names = pi.getAttributeNames();
  } finally {
    if (savedIndex) Object.defineProperty(Array.prototype, '0', savedIndex); else delete Array.prototype[0];
    Map.prototype.get = savedGet; Map.prototype.set = savedSet;
  }
  assert.deepEqual(names, ['c', 'a', 'x']);
});
