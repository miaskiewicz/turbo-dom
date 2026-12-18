import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { createEnvironment } from '../src/runtime/index.mjs';
import { installEventNodeBrand } from '../src/runtime/events.mjs';

test('event trust and DOM listener order match pinned Chrome', () => {
  const source = readFileSync(new URL('./fixtures/event-trust-order-probe.js', import.meta.url), 'utf8');
  const control = JSON.parse(readFileSync(new URL('./fixtures/event-trust-order-chrome158.json', import.meta.url), 'utf8'));
  assert.equal(control.version, '158.0.8127.88');
  assert.equal(createHash('sha256').update(source).digest('hex'), control.probeSha256);
  const env = createEnvironment('<!doctype html><body></body>');
  try { assert.deepEqual(new Function(`return (${source})`)()(env.window), control.result); }
  finally { env.reset(); }
});

test('isTrusted setup ignores poisoned descriptor prototypes', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  let hits = 0, event;
  try {
    Object.defineProperty(Object.prototype, 'set', {configurable: true, get() { hits++; throw Error('guest setter'); }});
    event = new env.window.Event('x');
  } finally { delete Object.prototype.set; env.reset(); }
  assert.equal(event.isTrusted, false);
  assert.equal(hits, 0);
});

test('typed event construction ignores an isTrusted dictionary getter', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  let hits = 0;
  try {
    const event = new env.window.MouseEvent('x', {get isTrusted() { hits++; throw Error('guest'); }});
    assert.equal(event.isTrusted, false);
    assert.equal(hits, 0);
  } finally { env.reset(); }
});


test('event node brand cannot be replaced after bootstrap', () => {
  assert.throws(() => installEventNodeBrand(() => false), TypeError);
  assert.throws(() => installEventNodeBrand(null), TypeError);
});
