import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { CHROME_ASYNC_NODES, chromeAsyncNode, validChromeAsyncHelper } from './chrome-async-nodes.mjs';
import { generatedWindow, UnsupportedGeneratedTest } from './generated-window.mjs';
import { unsupportedCapability } from './battery-run.mjs';

test('async admission is exact and rejects changed sources', () => {
  const file = Object.keys(CHROME_ASYNC_NODES)[0], variant = '/' + file.replace(/\.js$/, '.html');
  const source = 'promise_test(async () => {});';
  assert.equal(chromeAsyncNode(file, variant, source), false);
  assert.equal(chromeAsyncNode(file, variant + '?x', source), false);
  assert.equal(validChromeAsyncHelper('/resources/testharness.js', Buffer.from('changed')), false);
  assert.equal(validChromeAsyncHelper('/resources/other.js', Buffer.from('')), false);
  assert.throws(() => generatedWindow(file, variant, source, CHROME_ASYNC_NODES), UnsupportedGeneratedTest);
  assert.equal(unsupportedCapability(source), 'asynchronous behavior');
});
