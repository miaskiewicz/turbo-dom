import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { createEnvironment } from '../src/runtime/index.mjs';

test('event propagation state and reentry match pinned Chrome', () => {
  const source = readFileSync(new URL('./fixtures/event-propagation-state-probe.js', import.meta.url), 'utf8');
  const control = JSON.parse(readFileSync(new URL('./fixtures/event-propagation-state-chrome158.json', import.meta.url), 'utf8'));
  assert.equal(control.version, '158.0.8127.88');
  assert.equal(createHash('sha256').update(source).digest('hex'), control.probeSha256);
  const env = createEnvironment('<!doctype html><body></body>');
  try { assert.deepEqual(new Function(`return (${source})`)()(env.window), control.result); }
  finally { env.reset(); }
});
