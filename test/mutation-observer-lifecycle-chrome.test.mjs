import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { createEnvironment } from '../src/runtime/index.mjs';

const probe = readFileSync(new URL('./fixtures/mutation-observer-lifecycle-probe.js', import.meta.url), 'utf8');
const chrome = JSON.parse(readFileSync(new URL('./fixtures/mutation-observer-lifecycle-chrome158.json', import.meta.url), 'utf8'));

test('MutationObserver removal, ordering, overlap and adoption match Chrome 158', async () => {
  assert.equal(createHash('sha256').update(probe).digest('hex'), chrome.probeSha256);
  const env = createEnvironment('<!doctype html><body></body>');
  try {
    const run = new Function('document', 'MutationObserver', `return ${probe}`);
    const result = JSON.parse(await run(env.window.document, env.window.MutationObserver));
    assert.deepEqual(result, chrome.result);
  } finally { env.reset(); }
});

test('observer registration follows repeated adoption', async () => {
  const env = createEnvironment('<!doctype html><body></body>');
  try {
    const first = env.window.document;
    const node = first.createElement('div');
    const observer = new env.window.MutationObserver(() => {});
    observer.observe(node, {attributes:true});
    let last = first;
    for (let i=0;i<5;i++) {
      last = first.implementation.createHTMLDocument('');
      last.adoptNode(node);
    }
    node.setAttribute('x', '1');
    assert.equal(observer.takeRecords().length, 1);
    observer.disconnect();
  } finally { env.reset(); }
});

test('reset removes old registrations and target indexes', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  try {
    const document = env.window.document;
    const old = new env.window.MutationObserver(() => {});
    old.observe(document, {subtree:true, childList:true});
    env.reset();
    const fresh = new env.window.MutationObserver(() => {});
    fresh.observe(document, {subtree:true, childList:true});
    document.body.appendChild(document.createElement('div'));
    assert.equal(old.takeRecords().length, 0);
    assert.equal(fresh.takeRecords().length, 1);
    fresh.disconnect();
  } finally { env.reset(); }
});

test('observer delivery does not use page-patched collection methods', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  try {
    const node = env.window.document.createElement('div');
    const observer = new env.window.MutationObserver(() => {});
    observer.observe(node, {attributes:true});
    const oldMapSet = Map.prototype.set, oldSetAdd = Set.prototype.add;
    try {
      Map.prototype.set = () => { throw new Error('patched Map.set'); };
      Set.prototype.add = () => { throw new Error('patched Set.add'); };
      node.setAttribute('x', '1');
    } finally { Map.prototype.set = oldMapSet; Set.prototype.add = oldSetAdd; }
    assert.equal(observer.takeRecords().length, 1);
    observer.disconnect();
  } finally { env.reset(); }
});

test('guest expandos and patched collection methods cannot alter observer indexing or delivery', async () => {
  const env = createEnvironment('<!doctype html><body></body>');
  try {
    const document = env.window.document, node = document.createElement('div');
    const delivered = [];
    const first = new env.window.MutationObserver(() => delivered.push('first'));
    const second = new env.window.MutationObserver(() => delivered.push('second'));
    first.observe(node, {attributes:true}); second.observe(node, {attributes:true});
    document.__moTargets = null; document.__moCount = 0; document.__mo = [];
    Object.defineProperty(first, '__id', {get(){throw new Error('guest id accessed')}});
    const prior = [Map.prototype.set, Set.prototype.add, Set.prototype.forEach, WeakMap.prototype.get, WeakMap.prototype.set, Array.prototype.sort, Object.create];
    try {
      Map.prototype.set = Set.prototype.add = Set.prototype.forEach = WeakMap.prototype.get = WeakMap.prototype.set = Array.prototype.sort = Object.create = () => { throw new Error('patched collection method'); };
      node.setAttribute('x', '1');
      await Promise.resolve();
    } finally {
      [Map.prototype.set, Set.prototype.add, Set.prototype.forEach, WeakMap.prototype.get, WeakMap.prototype.set, Array.prototype.sort, Object.create] = prior;
    }
    assert.deepEqual(delivered, ['first', 'second']);
    first.disconnect(); second.disconnect();
  } finally { env.reset(); }
});
