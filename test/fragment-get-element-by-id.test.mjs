import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { createEnvironment } from '../src/runtime/index.mjs';

test('Fragment ID lookup matches Chrome brands, conversion, mutations and tree bounds', () => {
  const source = readFileSync(new URL('./fixtures/fragment-id-probe.js', import.meta.url), 'utf8');
  const chrome = JSON.parse(readFileSync(new URL('./fixtures/fragment-id-chrome158.json', import.meta.url), 'utf8'));
  assert.equal(chrome.executableSha256, '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
  assert.equal(createHash('sha256').update(source).digest('hex'), chrome.probeSha256);
  const env = createEnvironment();
  try { assert.deepEqual(new Function(`return ${source}`)()(env.document), chrome.result); }
  finally { env.reset(); }
});

test('Fragment ID lookup handles deep template trees and skips text', () => {
  const depth = 6000;
  const env = createEnvironment('<!doctype html><template>text' + '<div>'.repeat(depth) + '<i id="deep"></i>' + '</div>'.repeat(depth) + '</template>');
  try {
    const fragment = env.document.querySelector('template').content;
    assert.equal(fragment.getElementById('deep').localName, 'i');
    assert.equal(fragment.getElementById('absent'), null);
  } finally { env.reset(); }
});
