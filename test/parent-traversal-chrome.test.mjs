import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { createEnvironment } from '../src/runtime/index.mjs';

test('Document element traversal and CharacterData siblings match Chrome', () => {
  const source = readFileSync(new URL('./fixtures/parent-traversal-probe.js', import.meta.url), 'utf8');
  const chrome = JSON.parse(readFileSync(new URL('./fixtures/parent-traversal-chrome158.json', import.meta.url), 'utf8'));
  assert.equal(chrome.executableSha256, '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
  assert.equal(createHash('sha256').update(source).digest('hex'), chrome.probeSha256);
  const env = createEnvironment();
  try { assert.deepEqual(new Function(`return ${source}`)()(env.window), chrome.result); }
  finally { env.reset(); }
});

test('Document child lists stay live across root adoption and document-level CharacterData', () => {
  const env = createEnvironment();
  try {
    const d = env.document.implementation.createDocument(null, 'root'), list = d.children, root = d.documentElement;
    const before = d.createComment('before'), after = d.createComment('after'), pi = d.createProcessingInstruction('target','data');
    d.prepend(before, pi); d.append(after);
    assert.equal(before.nextElementSibling, root);
    assert.equal(before.previousElementSibling, null);
    assert.equal(pi.nextElementSibling, root);
    assert.equal(pi.previousElementSibling, null);
    assert.equal(after.previousElementSibling, root);
    assert.equal(after.nextElementSibling, null);
    assert.equal(list.length, 1);
    const other = d.implementation.createDocument(null, '');
    const next = other.children;
    assert.equal(next.length, 0);
    other.append(other.adoptNode(root));
    assert.equal(d.children, list);
    assert.equal(list.length, 0);
    assert.equal(d.childElementCount, 0);
    assert.equal(d.firstElementChild, null);
    assert.equal(d.lastElementChild, null);
    assert.equal(next[0], root);
    assert.equal(other.firstElementChild, root);
    assert.equal(other.lastElementChild, root);
  } finally { env.reset(); }
});

test('Document child cache ignores public cache and method overrides', () => {
  const env = createEnvironment();
  let calls = 0;
  try {
    const d = env.document.implementation.createDocument(null, 'root');
    const list = d.children, root = d.documentElement;
    for (const name of ['__children','__childrenList','__version']) Object.defineProperty(d,name,{get(){calls++;throw Error('guest');},configurable:true});
    env.document.body.setAttribute('data-change','invalidate');
    assert.equal(d.children, list);
    assert.equal(list[0], root);
    assert.equal(d.firstElementChild, root);
    assert.equal(d.lastElementChild, root);
    assert.equal(d.childElementCount, 1);
    assert.equal(calls, 0);
  } finally { env.reset(); }
});

test('detached CharacterData does not follow a forged parent value', () => {
  const env = createEnvironment();
  let calls = 0;
  try {
    const text = env.document.createTextNode('detached');
    const unrelated = env.document.createElement('div'); unrelated.append(env.document.createElement('span'));
    Object.defineProperty(text,'parentNode',{value:unrelated,configurable:true});
    assert.equal(text.nextElementSibling, null);
    assert.equal(text.previousElementSibling, null);
    const fake = new Proxy({},{get(){calls++;throw Error('guest');},getPrototypeOf(){calls++;throw Error('guest');}});
    Object.defineProperty(text,'parentNode',{value:fake,configurable:true});
    assert.equal(text.nextElementSibling, null);
    assert.equal(text.previousElementSibling, null);
    assert.equal(calls, 0);
  } finally { env.reset(); }
});
