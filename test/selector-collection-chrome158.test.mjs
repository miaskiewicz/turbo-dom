import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';
import {probe} from './fixtures/selector-collection-control.mjs';

const source=readFileSync(new URL('./fixtures/selector-collection-control.mjs',import.meta.url));
const control=JSON.parse(readFileSync(new URL('./fixtures/selector-collection-chrome158.json',import.meta.url)));
for(const mode of ['chrome','spec']) test(`selector and collection behavior matches Chrome158 (${mode})`,()=>{
  assert.equal(control.browser,'158.0.8127.88');
  assert.equal(control.executableSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
  assert.equal(createHash('sha256').update(source).digest('hex'),control.probeSha256);
  const env=createEnvironment('<!doctype html><body></body>',{domConformance:mode});
  try {assert.deepEqual(probe(env.window),control.result)} finally {env.reset()}
});

test('query snapshots keep identity and contents across scope changes',()=>{
  const env=createEnvironment('<!doctype html><body><main><i></i></main></body>');
  try {
    const root=env.document.querySelector('main'),first=root.querySelector('i');
    assert.equal(root.querySelector('i'),first);
    const list=root.querySelectorAll(':scope > i');
    assert.equal(list.item(0),first);assert.equal(list.item(1),null);
    assert.notEqual(root.querySelectorAll(':scope > i'),list);
    root.removeChild(first);
    assert.equal(list.length,1);assert.equal(list[0],first);
    assert.equal(root.querySelectorAll(':scope > i').length,0);
    root.appendChild(first);
    const clone=root.cloneNode(true);
    assert.equal(clone.querySelectorAll(':scope > i').length,1);
    assert.equal(clone.querySelectorAll(':scope > i').item(0),clone.firstChild);
    assert.notEqual(clone.firstChild,first);
  } finally {env.reset()}
});

test('host matching uses a real containing shadow root',()=>{
  const env=createEnvironment('<!doctype html><body></body>');
  try {
    const d=env.document,host=d.createElement('x-host'),shadow=host.attachShadow({mode:'closed'});
    shadow.innerHTML='<article><b></b></article>';
    const article=shadow.firstChild,b=article.firstChild;
    for(const selector of [':host b',':is(:host) b',':host(x-host) b']) assert.equal(article.querySelector(selector),b);
    assert.equal(article.querySelector(':host > article'),null);
    assert.equal(article.querySelector(':scope > b'),b);
    assert.equal(b.matches(':host'),false);
    assert.equal(d.querySelector(':host b'),null);
    const fake=d.createDocumentFragment();fake.host=host;fake.append(d.createElement('b'));
    assert.equal(fake.querySelector(':host > b'),null);
  } finally {env.reset()}
});
