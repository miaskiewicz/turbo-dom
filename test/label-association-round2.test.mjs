import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { runInNewContext } from 'node:vm';
import { createEnvironment } from '../src/runtime/index.mjs';

for (const [probe, fixture] of [['probe.js', 'chrome158.json'], ['lifecycle-probe.js', 'lifecycle-chrome158.json'], ['order-probe.js', 'order-chrome158.json'], ['topology-probe.js', 'topology-chrome158.json'], ['disconnected-probe.js', 'disconnected-chrome158.json']]) test(`label association and activation match Chrome: ${probe}`, () => {
  const root = new URL('./fixtures/label-association-round2/', import.meta.url);
  const source = readFileSync(new URL(probe, root), 'utf8');
  const control = JSON.parse(readFileSync(new URL(fixture, root), 'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'), control.probeSha256);
  const { document, window } = createEnvironment('');
  const actual = runInNewContext(source, {document, MouseEvent:window.MouseEvent});
  assert.deepEqual(JSON.parse(JSON.stringify(actual)), control.result);
});

for (const prefix of ['<div id=x></div>', '', '<svg id=x></svg>']) test(`association bypasses author getters with prefix ${prefix}`, () => {
  const {document, window} = createEnvironment('<div id=host></div>');
  const shadow = document.getElementById('host').attachShadow({mode:'closed'});
  shadow.innerHTML = `<label for=x></label>${prefix}<input id=x type=checkbox>`;
  const label = shadow.querySelector('label'), input = shadow.querySelector('input[type=checkbox]');
  const expected = prefix ? null : input;
  const control = Object.getOwnPropertyDescriptor(window.Element.prototype, 'control').get;
  const labels = Object.getOwnPropertyDescriptor(window.Element.prototype, 'labels').get;
  const reject = () => { throw new Error('author getter must not run'); };
  for (const node of [shadow, ...shadow.querySelectorAll('*')]) {
    for (const name of ['getRootNode', '__children', 'querySelector', 'querySelectorAll', 'getElementById', 'getAttribute']) Object.defineProperty(node, name, {configurable:true,get:reject});
    for (const name of ['localName', 'namespaceURI', 'type', 'id']) Object.defineProperty(node, name, {configurable:true,get:reject});
  }
  assert.equal(control.call(label), expected);
  assert.deepEqual(Array.from(labels.call(input)), expected ? [label] : []);
});

test('parsed label kinds survive lazy inflation, cloning and cross-document adoption', () => {
  const {document:source} = createEnvironment('<div id=group><label id=l for=c></label><input id=c type=checkbox></div>');
  const group = source.getElementById('group'), label = source.getElementById('l'), input = source.getElementById('c');
  assert.ok(label.__idx >= 0 && input.__idx >= 0, 'parsed lazy SoA handles');
  assert.equal(label.control, input);
  assert.deepEqual(Array.from(input.labels), [label]);
  const copy = group.cloneNode(true), cloneLabel = copy.querySelector('label'), cloneInput = copy.querySelector('input');
  assert.equal(cloneLabel.control, null);
  assert.deepEqual(Array.from(cloneInput.labels), []);
  const {document:target} = createEnvironment('');
  target.body.append(target.adoptNode(copy));
  assert.equal(cloneLabel.control, cloneInput);
  assert.deepEqual(Array.from(cloneInput.labels), [cloneLabel]);
  target.body.append(target.adoptNode(group));
  assert.equal(label.control, cloneInput, 'first ID target in adopted document wins');
  assert.deepEqual(Array.from(input.labels), []);
  copy.remove();
  assert.equal(label.control, input);
  assert.deepEqual(Array.from(input.labels), [label]);
  input.type = 'HIDDEN';
  assert.equal(label.control, null);
  assert.equal(input.labels, null);
});
