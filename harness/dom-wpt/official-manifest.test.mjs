import { test } from 'node:test';
import assert from 'node:assert/strict';
import { parseOfficialManifest } from './official-manifest.mjs';

test('official manifest preserves generated variants and support files', () => {
  const fixture = { version: 9, url_base: '/', items: {
    testharness: { dom: { sample: { 'case.any.js': ['abc', ['dom/sample/case.any.html?one', {}], ['dom/sample/case.any.worker.html', { x: 1 }]],
      'normal.html': ['def', [null, {}]] } } }, support: { dom: { 'helper.js': ['aaa', []] } },
  } };
  const files = parseOfficialManifest(fixture);
  assert.equal(files.length, 3);
  assert.deepEqual(files.find(x => x.path.endsWith('case.any.js')).variants.map(x => x.url), ['/dom/sample/case.any.html?one', '/dom/sample/case.any.worker.html']);
  assert.equal(files.find(x => x.path.endsWith('normal.html')).variants[0].url, '/dom/sample/normal.html');
  assert.deepEqual(files.find(x => x.path.endsWith('helper.js')).variants, []);
});
test('invalid official manifest records fail closed', () => {
  assert.throws(() => parseOfficialManifest({ version: 8, url_base: '/', items: {} }));
  assert.throws(() => parseOfficialManifest({ version: 9, url_base: '/', items: { testharness: { dom: { 'a.html': [null, [null, {}]] } } } }));
  assert.throws(() => parseOfficialManifest({ version: 9, url_base: '/', items: { testharness: { dom: { 'a.html': ['hash', [4, {}]] } } } }));
});
