import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment, setClock } from '../src/runtime/index.mjs';

// RED before the fix: Chrome 158 coarsens performance.now() and every event
// timeStamp to >= 5 microseconds. The npm runtime used to pass through the
// host's sub-microsecond clock and the safe-resolution WPT
// (dom/events/Event-timestamp-safe-resolution.html) failed at
// `gcd(deltas) >= 5 microseconds`.

function gcd(a, b) {
  while (b !== 0) { const r = a % b; a = b; b = r; }
  return Math.abs(a);
}

test('Event.timeStamp resolution is coarsened to at least 5 microseconds', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  try {
    const samples = [];
    for (let i = 0; i < 1000; i++) {
      let deltaMicros = 0;
      const e1 = new env.window.MouseEvent('test1');
      let e2;
      do {
        e2 = new env.window.MouseEvent('test2');
        deltaMicros = Math.round((e2.timeStamp - e1.timeStamp) * 1000);
      } while (deltaMicros === 0);
      samples.push(deltaMicros);
    }
    const resolution = samples.reduce((g, s) => g ? gcd(g, s) : s, 0);
    assert.ok(resolution >= 5, `expected resolution >= 5µs, got ${resolution}µs (samples head: ${samples.slice(0, 5).join(',')})`);
  } finally { env.reset(); }
});

test('performance.now() resolution is coarsened to at least 5 microseconds', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  try {
    const perf = env.window.performance;
    const samples = [];
    for (let i = 0; i < 1000; i++) {
      const before = perf.now();
      let after = before;
      let tries = 0;
      while (after === before && tries < 10000) { after = perf.now(); tries++; }
      if (after !== before) samples.push(Math.round((after - before) * 1000));
    }
    assert.ok(samples.length > 0, 'expected at least one non-zero delta');
    const resolution = samples.reduce((g, s) => g ? gcd(g, s) : s, 0);
    assert.ok(resolution >= 5, `expected performance.now resolution >= 5µs, got ${resolution}µs`);
  } finally { env.reset(); }
});

test('Event.timeStamp is between performance.now() readings taken around construction', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  try {
    for (let i = 0; i < 100; i++) {
      const before = env.window.performance.now();
      const e = new env.window.Event('x');
      const after = env.window.performance.now();
      assert.ok(e.timeStamp >= before, `iter ${i}: e.timeStamp ${e.timeStamp} < before ${before}`);
      assert.ok(e.timeStamp <= after, `iter ${i}: e.timeStamp ${e.timeStamp} > after ${after}`);
    }
  } finally { env.reset(); }
});

test('setClock-driven timestamps round-trip through the coarsener for 5µs-aligned values', () => {
  const env = createEnvironment('<!doctype html>');
  try {
    for (const raw of [10, 100, 1000, 5.005, 1234.005]) {
      setClock(() => raw);
      const e = new env.window.Event('x');
      assert.equal(e.timeStamp, Math.floor(raw * 200) / 200, `raw ${raw}`);
    }
  } finally { setClock(null); env.reset(); }
});

test('performance.now() with an injected non-number clock passes the value through coarsen unchanged', () => {
  const env = createEnvironment('<!doctype html>');
  try {
    // coarsen()'s defensive branches: a non-number or non-finite value from a
    // user-injected clock must pass through so callers can inspect the
    // diagnostic value (Infinity / NaN / 'x') directly instead of silently
    // coercing to 0.
    for (const raw of [Infinity, NaN, -Infinity, 'x', null]) {
      setClock(() => raw);
      const out = env.window.performance.now();
      // Numbers: NaN/Infinity compare with Object.is; non-numbers compare by identity.
      if (typeof raw === 'number') assert.ok(Object.is(out, raw), `raw ${raw} => ${out}`);
      else assert.equal(out, raw, `raw ${raw} => ${out}`);
    }
  } finally { setClock(null); env.reset(); }
});

test('window.GamepadEvent constructs and reports an Event-shaped instance', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  try {
    const { GamepadEvent, Event, performance } = env.window;
    assert.equal(typeof GamepadEvent, 'function');
    const before = performance.now();
    const e = new GamepadEvent('gamepadconnected', { gamepad: null });
    const after = performance.now();
    assert.ok(e instanceof Event, 'GamepadEvent extends Event');
    assert.equal(e.type, 'gamepadconnected');
    assert.equal(e.gamepad, null);
    assert.ok(e.timeStamp >= before && e.timeStamp <= after,
      `timeStamp ${e.timeStamp} not in [${before}, ${after}]`);
  } finally { env.reset(); }
});

test('GamepadEvent defaults gamepad to null and returns the init.gamepad verbatim', () => {
  const env = createEnvironment('<!doctype html>');
  try {
    const { GamepadEvent } = env.window;
    assert.equal(new GamepadEvent('x').gamepad, null);
    const sentinel = { id: 'fake-gamepad' };
    assert.equal(new GamepadEvent('x', { gamepad: sentinel }).gamepad, sentinel);
  } finally { env.reset(); }
});
