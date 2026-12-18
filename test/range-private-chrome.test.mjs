import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { createEnvironment } from '../src/runtime/index.mjs';
const source = readFileSync(new URL('./fixtures/range-private-probe.js', import.meta.url), 'utf8');
const expected = JSON.parse(readFileSync(new URL('./fixtures/range-private-chrome158.json', import.meta.url), 'utf8'));
test('live Range updates ignore page boundary getters like Chrome', () => {
  assert.equal(createHash('sha256').update(source).digest('hex'), expected.probeSha256);
  const env = createEnvironment('<!doctype html><body></body>');
  try { assert.deepEqual(new Function(`return (${source})`)()(env.window.document, env.window.Range), expected.result); }
  finally { env.reset(); }
});


test('Range and Selection ignore shadowed internal operations like Chrome', () => {
  const source = readFileSync(new URL('./fixtures/range-internal-probe.js', import.meta.url), 'utf8');
  const expected = JSON.parse(readFileSync(new URL('./fixtures/range-internal-chrome158.json', import.meta.url), 'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'), expected.probeSha256);
  const env = createEnvironment('<!doctype html><body></body>');
  try { assert.deepEqual(new Function(`return (${source})`)()(env.window.document, env.window.Range, () => env.window.getSelection()), expected.result); }
  finally { env.reset(); }
});

test('live Range and iterator bookkeeping use captured WeakRef methods', () => {
  const env = createEnvironment('<!doctype html><body><div><span>abc</span><i></i></div></body>');
  try {
    const document = env.window.document, host = document.querySelector('div'), target = host.firstChild;
    const range = document.createRange(); range.selectNodeContents(target.firstChild);
    const iterator = document.createNodeIterator(host, 0xffffffff, null);
    iterator.nextNode(); iterator.nextNode();
    const deref = WeakRef.prototype.deref;
    try { WeakRef.prototype.deref = () => { throw new Error('page deref'); }; host.removeChild(target); }
    finally { WeakRef.prototype.deref = deref; }
    assert.equal(range.startContainer, host); assert.equal(range.startOffset, 0);
    assert.equal(iterator.nextNode(), host.firstChild);
  } finally { env.reset(); }
});

test('range and selection bookkeeping ignore patched Array helpers', () => {
  const env = createEnvironment('<!doctype html><body><p>abc</p></body>');
  try {
    const text = env.window.document.querySelector('p').firstChild;
    const range = env.window.document.createRange(), selection = env.window.getSelection();
    const iterator = Array.prototype[Symbol.iterator], push = Array.prototype.push;
    const filter = Array.prototype.filter, every = Array.prototype.every;
    try {
      Array.prototype[Symbol.iterator] = Array.prototype.push = Array.prototype.filter = Array.prototype.every = () => { throw new Error('page Array'); };
      range.setStart(text, 1); range.setEnd(text, 2);
      selection.addRange(range);
      assert.equal(selection.isCollapsed, false); assert.equal(selection.rangeCount, 1);
      selection.removeRange(range); assert.equal(selection.rangeCount, 0);
    } finally {
      Array.prototype[Symbol.iterator] = iterator; Array.prototype.push = push;
      Array.prototype.filter = filter; Array.prototype.every = every;
    }
  } finally { env.reset(); }
});


test('frozen Range receives live updates like Chrome', () => {
  const source = readFileSync(new URL('./fixtures/range-frozen-probe.js', import.meta.url), 'utf8');
  const expected = JSON.parse(readFileSync(new URL('./fixtures/range-frozen-chrome158.json', import.meta.url), 'utf8'));
  assert.equal(createHash('sha256').update(source).digest('hex'), expected.probeSha256);
  const env = createEnvironment('<!doctype html><body></body>');
  try { assert.deepEqual(new Function(`return (${source})`)()(env.window.document, env.window.Range), expected.result); }
  finally { env.reset(); }
});


test('runtime still imports when WeakRef is absent', () => {
  const entry = new URL('../src/runtime/index.mjs', import.meta.url).href;
  const code = `globalThis.WeakRef=undefined; await import(${JSON.stringify(entry)});`;
  const result = spawnSync(process.execPath, ['--input-type=module', '-e', code], {encoding: 'utf8'});
  assert.equal(result.status, 0, result.stderr);
});
