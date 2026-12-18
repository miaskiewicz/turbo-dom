import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';
import { readFileSync } from 'node:fs';

// Expected compatibility result comes from the registered, pinned Chrome control.
const priority = JSON.parse(readFileSync(new URL('../harness/dom-wpt/oracles/htmlcollection-priority-chrome-158.json', import.meta.url)));

test('DOM policies coexist and survive reset and derived documents', () => {
  const chrome = createEnvironment('<body><i name=x></i><b id=x></b>');
  const spec = createEnvironment('<body><i name=x></i><b id=x></b>', {domConformance:'spec'});
  assert.equal(chrome.document.constructor, chrome.window.HTMLDocument);
  for (const name of ['Document','EventTarget']) assert.equal(Object.getOwnPropertyDescriptor(chrome.window,name).enumerable, false);
  assert.equal(priority.chromeVersion, '158.0.8127.88');
  for (const [env, expected] of [[chrome, priority.controls[0].chromeObserved.namedItem.toUpperCase()], [spec, priority.controls[0].standardExpected.namedItem.toUpperCase()], [chrome, 'B']]) {
    assert.equal(env.document.body.children.namedItem('x').tagName, expected);
    assert.equal(env.document.body.children.x.tagName, expected);
  }
  assert.equal(spec.document.body.children.namedItem('missing'), null);
  spec.document.body.children[1].id = 'idOnly';
  assert.equal(spec.document.body.children.namedItem('idOnly'), spec.document.body.children[1]);
  const valid = doc => assert.equal(doc.createProcessingInstruction('\ufffd', 'x').target, '\ufffd');
  const invalid = doc => assert.throws(() => doc.createProcessingInstruction('\ufffd', 'x'), {name:'InvalidCharacterError'});
  for (const env of [chrome, spec]) {
    const check = env === spec ? valid : invalid;
    check(env.document);
    check(env.document.cloneNode(false));
    check(env.document.implementation.createDocument(null, 'root'));
    check(env.document.implementation.createHTMLDocument());
    check(new env.window.Document());
    assert.throws(() => new env.window.HTMLDocument(), TypeError);
    check(new env.window.DOMParser().parseFromString('<root/>', 'application/xml'));
    env.reset();
    check(env.document);
  }
});

test('unknown DOM policy fails before parsing', () => {
  for (const mode of ['firefox', '', null, {}, 1]) assert.throws(() => createEnvironment('', {domConformance:mode}), /domConformance/);
});

test('adoption reads new owner policy without guest ownerDocument traps', () => {
  const chrome = createEnvironment('<body>');
  const spec = createEnvironment('<body>', {domConformance:'spec'});
  const parent = chrome.document.createElement('div');
  parent.innerHTML = '<i name=x></i><b id=x></b>';
  const collection = parent.children;
  assert.equal(collection.namedItem('x').tagName, 'B');
  spec.document.adoptNode(parent);
  const first = parent.children[0];
  for (const child of parent.children) Object.defineProperty(child, 'ownerDocument', {configurable:true,get(){throw new Error('guest trap');}});
  assert.equal(collection.namedItem('x'), first);
  for (const child of parent.children) Object.defineProperty(child, 'ownerDocument', {configurable:true,writable:true,value:spec.document});
  chrome.document.adoptNode(parent);
  assert.equal(collection.namedItem('x').tagName, 'B');
});

test('mode scope docs account for each registered deviation', () => {
  const registry = JSON.parse(readFileSync(new URL('../harness/dom-wpt/deviations.json', import.meta.url)));
  const docs = readFileSync(new URL('../docs/DOM-CONFORMANCE-MODES.md', import.meta.url), 'utf8');
  for (const {id} of registry.records) assert.ok(docs.includes('`'+id+'`'), id);
});

const probeRecords = (0,eval)(readFileSync(new URL('./fixtures/dom-conformance-records.js', import.meta.url), 'utf8'));
const piControl = name => JSON.parse(readFileSync(new URL('../harness/dom-wpt/oracles/'+name+'-chrome-158.json', import.meta.url))).controls[0];
test('npm switches proven PI, collection, and event records using pinned controls', () => {
  for (const mode of ['chrome-158','spec']) {
    const env = createEnvironment('<body>', {domConformance:mode});
    const actual = probeRecords(env.window), expected = mode === 'spec' ? 'standardExpected' : 'chromeObserved';
    assert.deepEqual(actual.targets, [...Array(10).fill(mode === 'spec'),...Array(4).fill(mode !== 'spec')]);
    assert.deepEqual(actual.collection, [priority.controls[0][expected].namedItem,priority.controls[0][expected].property]);
    assert.deepEqual(actual.events, piControl('event-target-order')[expected].order);
    assert.equal(actual.toggle[0], piControl('pi-toggle')[expected]);
    assert.deepEqual(actual.toggle, mode === 'spec' ? ['true','true','false','false'] : Array(4).fill('undefined'));
    assert.deepEqual(actual.range, Array(2).fill(piControl('pi-attribute-range')[expected]));
    assert.deepEqual(actual.trailing[0], piControl('pi-attribute-terminator')[expected]);
    assert.deepEqual(actual.trailing[1], piControl('pi-attribute-terminator')[expected]);
    assert.deepEqual(actual.trailing[2], []); assert.deepEqual(actual.trailing[3], ['a']);
    assert.deepEqual(actual.reparse, piControl('pi-attribute-reparse-order')[expected]);
    assert.deepEqual(actual.reparseAgain, actual.reparse);
    assert.equal(actual.domError, mode !== 'spec');
    const spec = mode === 'spec';
    const attrOracle = JSON.parse(readFileSync(new URL('../harness/dom-wpt/oracles/attr-prefix-chrome-158.json', import.meta.url)));
    for (const row of actual.prefix) assert.equal(row[0], attrOracle.controls[0][expected].oldLookup);
    assert.equal(actual.priority[0][1], attrOracle.controls[1][expected].value);
    assert.deepEqual(actual.priority, spec ? [['read','namespaced',2],['set','changed',2],['remove','plain',1],['node','urn:test',2],['has',true,2]] : [['read','plain',2],['set','namespaced',2],['remove','namespaced',1],['node',null,2],['has',true,2]]);
    const foreign = piControl('svg-selector-case')[expected].lowercaseSelector;
    assert.deepEqual(actual.foreign, [foreign,true,foreign]);
  }
});

test('npm historical DOMError surface matches the pinned Chrome interface', () => {
  const {window} = createEnvironment('<body>');
  const source = readFileSync(new URL('../crates/turbo-dom-browser-env/src/dom_error_probe.js', import.meta.url), 'utf8').replaceAll('globalThis','window');
  const actual = JSON.parse(new Function('window', 'return '+source)(window));
  const oracle = JSON.parse(readFileSync(new URL('../harness/dom-wpt/oracles/dom-error-chrome-158.json', import.meta.url)));
  assert.deepEqual(actual, oracle.surface);
  const spec = createEnvironment('<body>', {domConformance:'spec'});
  assert.equal('DOMError' in spec.window, false);
  assert.equal(Object.getOwnPropertyDescriptor(spec.window,'DOMError'), undefined);
  assert.equal(spec.globalKeys.includes('DOMError'), false);
  assert.equal(window.DOMError, createEnvironment().window.DOMError);
});

test('spec EventTarget keeps signal instanceof and subclass behavior', () => {
  const {window}=createEnvironment('',{domConformance:'spec'});
  const signal=new window.AbortController().signal;
  assert.equal(signal instanceof window.EventTarget,true);
  class Child extends window.EventTarget {}
  const target=new Child();assert.equal(target instanceof window.EventTarget,true);assert.equal(target instanceof Child,true);
  assert.equal(signal instanceof Child,false);
  assert.equal(window.EventTarget.name,'EventTarget');
});
