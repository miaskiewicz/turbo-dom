// IntersectionObserver with real layout-driven geometry.
//
// Honest contract (test-time only, per src/runtime/stubs.mjs):
//
//   - Fires once async with one initial entry per observed target.
//   - rootBounds = root element's rect, or the viewport rect when root is null.
//   - boundingClientRect = target's getBoundingClientRect() box.
//   - intersectionRect = the geometric overlap of target ∩ root (clipped).
//   - intersectionRatio = area(intersectionRect) / area(boundingClientRect),
//     clamped to [0, 1]. Zero when the target has zero area, matching Chrome.
//   - isIntersecting = ratio > 0.
//   - Options parse: rootMargin, threshold scalar or array, root element.
//   - Callback throws don't crash the render tier.
//   - Still honors unobserve / disconnect / takeRecords (returns []).
//
// Observer does NOT re-fire on layout changes — the synthetic box is stable,
// so a loop would be pointless. A later version that models real scroll /
// resize can add that behaviour.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

function wait() { return new Promise((r) => setImmediate(r)); }

test('IntersectionObserver fires once with the target box as both rects when root is null', async () => {
  const { document, window } = createEnvironment('<!doctype html><div id=t style="width:40px;height:20px"></div>');
  const el = document.getElementById('t');
  const entries = await new Promise((res) => {
    new window.IntersectionObserver((e) => res(e)).observe(el);
  });
  assert.equal(entries.length, 1);
  const [entry] = entries;
  assert.equal(entry.target, el);
  assert.equal(typeof entry.time, 'number');
  assert.equal(entry.boundingClientRect.width, el.getBoundingClientRect().width);
  assert.equal(entry.boundingClientRect.height, el.getBoundingClientRect().height);
  // positions are always (0,0) in the synthetic model; both the target and the
  // viewport live at the origin so the overlap is the target itself.
  assert.equal(entry.intersectionRect.width, entry.boundingClientRect.width);
  assert.equal(entry.intersectionRect.height, entry.boundingClientRect.height);
  assert.ok(entry.isIntersecting);
  assert.equal(entry.intersectionRatio, 1);
  // rootBounds is the viewport box (window innerWidth × innerHeight).
  assert.equal(entry.rootBounds.width, window.innerWidth);
  assert.equal(entry.rootBounds.height, window.innerHeight);
});

test('IntersectionObserver clips intersection to the target × root overlap', async () => {
  const html = '<!doctype html><div id=root style="width:10px;height:10px"><div id=t style="width:100px;height:100px"></div></div>';
  const { document, window } = createEnvironment(html);
  const root = document.getElementById('root');
  const target = document.getElementById('t');
  const entries = await new Promise((res) => {
    new window.IntersectionObserver((e) => res(e), { root }).observe(target);
  });
  const [entry] = entries;
  const rootRect = root.getBoundingClientRect();
  const targetRect = target.getBoundingClientRect();
  // Both share origin (0,0); the overlap is the smaller of the two in each axis.
  assert.equal(entry.intersectionRect.width, Math.min(rootRect.width, targetRect.width));
  assert.equal(entry.intersectionRect.height, Math.min(rootRect.height, targetRect.height));
  const targetArea = targetRect.width * targetRect.height;
  const overlapArea = entry.intersectionRect.width * entry.intersectionRect.height;
  const expected = targetArea > 0 ? overlapArea / targetArea : 0;
  assert.equal(entry.intersectionRatio, expected);
  assert.equal(entry.isIntersecting, expected > 0);
  assert.equal(entry.rootBounds.width, rootRect.width);
  assert.equal(entry.rootBounds.height, rootRect.height);
});

test('IntersectionObserver reports a zero-ratio entry when the target has no observable rect', async () => {
  // Synthetic geometry (src/runtime/dom.mjs) never produces a zero-area element
  // for a real DOM node — a parent-fill block is at least 1 CSS pixel wide. A
  // bare object with no getBoundingClientRect() still goes through observe(),
  // and rectOf() falls back to zero: the overlap is zero and the ratio clamps
  // to 0 (division-by-zero guard), with isIntersecting false.
  const { window } = createEnvironment('<!doctype html><body>');
  const bare = {}; // no getBoundingClientRect
  const entries = await new Promise((res) => {
    new window.IntersectionObserver((e) => res(e)).observe(bare);
  });
  const [entry] = entries;
  assert.equal(entry.target, bare);
  assert.equal(entry.intersectionRect.width, 0);
  assert.equal(entry.intersectionRect.height, 0);
  assert.equal(entry.intersectionRatio, 0);
  assert.equal(entry.isIntersecting, false);
});

test('IntersectionObserver swallows callback errors without crashing', async () => {
  const { document, window } = createEnvironment('<!doctype html><div id=t></div>');
  const el = document.getElementById('t');
  new window.IntersectionObserver(() => { throw new Error('boom'); }).observe(el);
  await wait();
  // reaching here without throwing means the render tier survived.
  assert.ok(true);
});

test('IntersectionObserver options parse and the instance surface is the IO API', () => {
  const { window } = createEnvironment('<!doctype html><body>');
  const io = new window.IntersectionObserver(() => {}, { rootMargin: '5px', threshold: [0, 0.25, 1] });
  assert.equal(io.root, null);
  assert.equal(io.rootMargin, '5px');
  assert.deepEqual(io.thresholds, [0, 0.25, 1]);
  assert.deepEqual(new window.IntersectionObserver(() => {}).thresholds, [0]);
  assert.deepEqual(new window.IntersectionObserver(() => {}, { threshold: 0.5 }).thresholds, [0.5]);
  assert.equal(io.unobserve(), undefined);
  assert.equal(io.disconnect(), undefined);
  assert.deepEqual(io.takeRecords(), []);
});
