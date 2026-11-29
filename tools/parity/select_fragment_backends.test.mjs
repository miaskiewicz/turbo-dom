import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, statSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';

// Run from any directory. Required environment variables intentionally have no
// defaults: a stale addon, old WASM, or changed Chrome receipt must fail closed.
const required = (key) => {
  const value = process.env[key];
  assert.ok(value, `${key} must name the reviewed artifact or SHA-256`);
  return value;
};
const sha256 = (path) => createHash('sha256').update(readFileSync(path)).digest('hex');
const checkedFile = (pathKey, shaKey) => {
  const path = required(pathKey);
  assert.ok(statSync(path).isFile(), `${pathKey} is not a file: ${path}`);
  const actual = sha256(path);
  assert.equal(actual, required(shaKey), `${pathKey} identity changed`);
  return path;
};
const receiptPath = checkedFile('SELECT_CHROME_RECEIPT', 'SELECT_CHROME_RECEIPT_SHA256');
assert.equal(sha256(receiptPath), '722e3836699f4225577e186e51b82f85581643130d3646296e1fb4616cb291bf');
const receipt = JSON.parse(readFileSync(receiptPath, 'utf8'));
assert.equal(receipt.channel, 'Stable');
assert.equal(receipt.result.length, 7);
assert.deepEqual(receipt.result.map(({ id }) => id), [
  'select-input-option', 'div-input-option', 'select-input-option-text',
  'select-textarea-option', 'select-option-input-option', 'select-option-only',
  'select-nested-select',
]);
assert.equal(receipt.probeSha256, 'ecbd5e2e7c7a1a6299ff8288f79ce241e6ce9dcd6a1aaceb486184bfe9054881');

const nativePath = checkedFile('SELECT_NAPI_ADDON', 'SELECT_NAPI_SHA256');
assert.match(nativePath, /\.node$/);
const native = createRequire(import.meta.url)(nativePath);
assert.equal(typeof native.parseFragment, 'function');

const wasmGluePath = checkedFile('SELECT_WASM_GLUE', 'SELECT_WASM_GLUE_SHA256');
const wasmPath = checkedFile('SELECT_WASM_BINARY', 'SELECT_WASM_SHA256');
assert.deepEqual([...readFileSync(wasmPath).subarray(0, 4)], [0, 97, 115, 109]);
const wasm = await import(pathToFileURL(wasmGluePath).href);
assert.equal(typeof wasm.initSync, 'function');
assert.equal(typeof wasm.parseFragment, 'function');
wasm.initSync({ module: readFileSync(wasmPath) });

const HTML_NS = 'http://www.w3.org/1999/xhtml';
const SVG_NS = 'http://www.w3.org/2000/svg';
const MATH_NS = 'http://www.w3.org/1998/Math/MathML';
const namespace = (short) => ({ '': HTML_NS, svg: SVG_NS, math: MATH_NS })[short];
function shape(node) {
  if (node.nodeType === 3) return { type: 'text', value: node.value };
  if (node.nodeType === 8) return { type: 'comment', value: node.value };
  assert.equal(node.nodeType, 1, `unexpected nodeType ${node.nodeType}`);
  assert.ok(Object.hasOwn({ '': 1, svg: 1, math: 1 }, node.namespace));
  return {
    type: 'element',
    namespace: namespace(node.namespace),
    localName: node.name,
    attributes: node.attrs.map(({ name, value, prefix }) => ({
      namespace: prefix === 'xlink' ? 'http://www.w3.org/1999/xlink'
        : prefix === 'xml' ? 'http://www.w3.org/XML/1998/namespace'
        : prefix === 'xmlns' ? 'http://www.w3.org/2000/xmlns/' : null,
      name: prefix ? `${prefix}:${name}` : name,
      value,
    })),
    children: node.children.map(shape),
  };
}
function fragmentChildren(fragment) {
  assert.equal(fragment.nodeType, 9);
  assert.equal(fragment.name, '#document-fragment');
  assert.ok(Array.isArray(fragment.children));
  return fragment.children.map(shape);
}
// Scoped to this receipt's ASCII HTML, text, and void <input> cases. Full HTML
// serialization needs the production serializer; topology is checked separately.
function serialize(nodes) {
  return nodes.map((node) => {
    if (node.type === 'text') return node.value.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
    if (node.type === 'comment') return `<!--${node.value}-->`;
    assert.equal(node.namespace, HTML_NS);
    const attrs = node.attributes.map(({ name, value }) => ` ${name}="${value.replaceAll('&', '&amp;').replaceAll('"', '&quot;')}"`).join('');
    const open = `<${node.localName}${attrs}>`;
    return node.localName === 'input' ? open : `${open}${serialize(node.children)}</${node.localName}>`;
  }).join('');
}
for (const [backend, parseFragment] of [
  ['napi', native.parseFragment],
  ['wasm-web', wasm.parseFragment],
]) {
  for (const control of receipt.result) {
    test(`${backend}: ${control.id}`, () => {
      const children = fragmentChildren(parseFragment(control.html, control.context));
      assert.deepEqual(children, control.children);
      assert.equal(serialize(children), control.serialized);
    });
  }
}
