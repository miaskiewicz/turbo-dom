import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import vm from 'node:vm';
import { EventTarget } from '../src/runtime/events.mjs';

test('null listener still reads its options', () => {
  const target = new EventTarget();
  const keys = [];
  const options = new Proxy({}, {get(_target, key) { keys.push(key); }});
  target.addEventListener('x', null, options);
  assert.deepEqual(keys, ['capture', 'once', 'passive', 'signal']);
  keys.length = 0;
  target.removeEventListener('x', null, options);
  assert.deepEqual(keys, ['capture']);
  assert.throws(() => target.addEventListener('x', null, {get passive() { throw new Error('marker'); }}), /marker/);
  assert.throws(() => target.removeEventListener('x', null, {get capture() { throw new Error('marker'); }}), /marker/);
});

test('null listener option reads match pinned Chrome', () => {
  const probe = readFileSync(new URL('./fixtures/event-listener-null-probe.js', import.meta.url), 'utf8');
  const chrome = JSON.parse(readFileSync(new URL('./fixtures/event-listener-null-chrome158.json', import.meta.url), 'utf8'));
  assert.equal(createHash('sha256').update(probe).digest('hex'), chrome.probeSha256);
  assert.deepEqual(JSON.parse(JSON.stringify(vm.runInNewContext(probe, {EventTarget}))), chrome.result);
});

test('null listener accepts primitive options and propagates signal getter', () => {
  const target = new EventTarget();
  for (const options of [42, 'x', Symbol('x'), null]) target.addEventListener('x', null, options);
  assert.throws(() => target.addEventListener('x', null, {get signal() { throw new Error('marker'); }}), /marker/);
});
