import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { compileFunction, runInNewContext } from 'node:vm';
import { createEnvironment } from '../src/runtime/index.mjs';

for (const [probe, fixture] of [['probe.js', 'chrome158.json'], ['lifecycle-probe.js', 'lifecycle-chrome158.json'], ['order-probe.js', 'order-chrome158.json'], ['topology-probe.js', 'topology-chrome158.json'], ['disconnected-probe.js', 'disconnected-chrome158.json'], ['empty-id-probe.js', 'empty-id-chrome158.json'], ['intrinsics-probe.js', 'intrinsics-chrome158.json'], ['descriptor-probe.js', 'descriptor-chrome158.json']]) test(`label association and activation match Chrome: ${probe}`, () => {
  const root = new URL('./fixtures/label-association-round2/', import.meta.url);
  const source = readFileSync(new URL(probe, root), 'utf8');
  const control = JSON.parse(readFileSync(new URL(fixture, root), 'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'), control.probeSha256);
  const { document, window } = createEnvironment('');
  const actual = (probe === 'intrinsics-probe.js' || probe === 'descriptor-probe.js') ? compileFunction(`return ${source}`, ['document'])(document)
    : runInNewContext(source, {document, MouseEvent:window.MouseEvent});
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

for (const mode of ['regexp', 'string', 'iterator', 'all']) test(`association bypasses replaced intrinsic: ${mode}`, () => {
  const {document,window} = createEnvironment('<label id=l><input id=x type=HIDDEN><input id=y></label>');
  const label=document.getElementById('l'), input=document.getElementById('y');
  // Inflate before poisoning unrelated parser/lazy-buffer paths.
  for(const node of [document,document.documentElement,document.head,document.body,label,...label.childNodes]) node.__children();
  const control=Object.getOwnPropertyDescriptor(window.Element.prototype,'control').get;
  const labels=Object.getOwnPropertyDescriptor(window.Element.prototype,'labels').get;
  const savedTest=RegExp.prototype.test, savedLower=String.prototype.toLowerCase, savedIterator=Array.prototype[Symbol.iterator];
  let hits=0, actualControl,actualLabels,created;
  const reject=()=>{hits++;throw new Error('author intrinsic ran');};
  try {
    if(mode === 'regexp' || mode === 'all') RegExp.prototype.test=reject;
    created=document.createElement('div');
    if(mode === 'string' || mode === 'all') String.prototype.toLowerCase=reject;
    if(mode === 'iterator' || mode === 'all') Array.prototype[Symbol.iterator]=reject;
    actualControl=control.call(label);actualLabels=labels.call(input);
  } finally {
    RegExp.prototype.test=savedTest;String.prototype.toLowerCase=savedLower;Array.prototype[Symbol.iterator]=savedIterator;
  }
  assert.equal(hits,0);assert.ok(created);assert.equal(actualControl,input);assert.deepEqual(actualLabels,[label]);
});

test('labels performs one root traversal even with many explicit labels', (t) => {
  const {document} = createEnvironment('');
  const group=document.createElement('div'), target=document.createElement('input'); target.id='target';
  const count=80;
  for(let i=0;i<count;i++){const label=document.createElement('label');label.htmlFor='target';group.append(label);}
  group.append(target);document.body.append(group);
  const nodes=[document,document.documentElement,document.head,document.body,group,...group.childNodes];
  let reads=0, attrReads=0;
  for(const node of nodes){node.__children();const children=node.__kids;Object.defineProperty(node,'__kids',{configurable:true,get(){reads++;return children;}});const attrs=node.__attrs;Object.defineProperty(node,'__attrs',{configurable:true,get(){attrReads++;return attrs;}});}
  const actual=target.labels;
  assert.equal(actual.length,count);
  t.diagnostic(`${count} labels / ${nodes.length} nodes: ${reads} child reads, ${attrReads} attribute reads`);
  assert.ok(reads<=nodes.length*2, `one traversal budget: ${reads} reads for ${nodes.length} nodes`);
  assert.ok(attrReads<=nodes.length*2+2, `attribute budget: ${attrReads} reads for ${nodes.length} nodes`);
});

test('deep connected label descendants do not consume the JavaScript call stack', () => {
  const {document} = createEnvironment('');
  const label=document.createElement('label');document.body.append(label);
  let parent=label;
  for(let i=0;i<6000;i++){const child=document.createElement('span');parent.appendChild(child);parent=child;}
  const input=document.createElement('input');parent.appendChild(input);
  assert.equal(label.control,input);
  assert.deepEqual(input.labels,[label]);
});
