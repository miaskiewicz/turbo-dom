// Unit tests for per-url-runner.mjs fixture resolution across the three
// selection-schema shapes that landed in v0.8.12:
//   - top-level sourceSha256 (batches 1..N original schema)
//   - dom-wpt/selection/1 with inline `resources[]`
//   - variants-schema with `variants[0].source` and a sibling
//     `batch-NN.resources-manifest.json` carrying the sha
//
// Before this test file, the runner's resolveFixture threw on the last two
// shapes, promoting 15 real FAIL verdicts to UNSUPPORTED (fixture-resolution)
// in npm/native/{spec,chrome-158}. The baselines record FAIL, which the
// pre-schema-drift runner produced. This gate keeps all three shapes honest.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { resolveFixture, readVerifiedSource } from './per-url-runner.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));

const sha256Hex = (bytes) => createHash('sha256').update(bytes).digest('hex');

function makeTmpWptRoot() {
  const root = mkdtempSync(join(tmpdir(), 'per-url-fixture-'));
  return root;
}

test('resolveFixture: variants-schema reads source + sha from batch manifest', () => {
  // Real on-disk selection pointing at the committed batch-02 manifest.
  const selection = {
    wptRevision: 'e4262470e942d456c363f674c6b5eec749845aca',
    batch: 2,
    variants: [{
      url: '/dom/events/Event-timestamp-safe-resolution.html',
      source: 'dom/events/Event-timestamp-safe-resolution.html',
      kind: 'html',
    }],
    slug: 'dom-events-event-timestamp-safe-resolution',
  };
  const { relPath, expectedSha256 } = resolveFixture(selection);
  assert.equal(relPath, 'dom/events/Event-timestamp-safe-resolution.html');
  assert.equal(expectedSha256, '571c5965d411cdd81aeb43418405698ef03b7083fa796d4e00f8b36f33a4c96f');
});

test('resolveFixture: dom-wpt/selection/1 schema reads sha from inline resources[]', () => {
  const selection = {
    schema: 'dom-wpt/selection/1',
    slug: 'dom-nodes-moveBefore-focus-preserve',
    url: '/dom/nodes/moveBefore/focus-preserve.html',
    sourceFile: 'dom/nodes/moveBefore/focus-preserve.html',
    resources: [
      { path: 'dom/nodes/moveBefore/focus-preserve.html', sha256: 'b96948223893d007e7c1c467a2246a65fa0c76a1e8ef13856f61c21399ea9661' },
      { path: 'resources/testharness.js', sha256: '7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa' },
    ],
  };
  const { relPath, expectedSha256 } = resolveFixture(selection);
  assert.equal(relPath, 'dom/nodes/moveBefore/focus-preserve.html');
  assert.equal(expectedSha256, 'b96948223893d007e7c1c467a2246a65fa0c76a1e8ef13856f61c21399ea9661');
});

test('resolveFixture: top-level sourceSha256 schema (original) still resolves', () => {
  const selection = {
    slug: 'dom-events-scrolling-scrollend-event-fired-after-layout-clamping',
    url: '/dom/events/scrolling/scrollend-event-fired-after-layout-clamping.html',
    source: 'dom/events/scrolling/scrollend-event-fired-after-layout-clamping.html',
    sourceSha256: 'deadbeef',
  };
  const { relPath, expectedSha256 } = resolveFixture(selection);
  assert.equal(relPath, 'dom/events/scrolling/scrollend-event-fired-after-layout-clamping.html');
  assert.equal(expectedSha256, 'deadbeef');
});

test('resolveFixture: top-level fixtureSha256 alias also resolves', () => {
  const selection = {
    slug: 'foo',
    url: '/dom/foo.html',
    sourcePath: 'dom/foo.html',
    fixtureSha256: 'cafebabe',
  };
  const { relPath, expectedSha256 } = resolveFixture(selection);
  assert.equal(relPath, 'dom/foo.html');
  assert.equal(expectedSha256, 'cafebabe');
});

test('resolveFixture: dom-wpt/selection/1 with no matching entry falls through to top-level sha', () => {
  const selection = {
    schema: 'dom-wpt/selection/1',
    slug: 'foo',
    url: '/dom/bar.html',
    sourceFile: 'dom/bar.html',
    resources: [
      { path: 'dom/other.html', sha256: 'notit' },
    ],
    sourceSha256: 'top-sha',
  };
  const { relPath, expectedSha256 } = resolveFixture(selection);
  assert.equal(relPath, 'dom/bar.html');
  assert.equal(expectedSha256, 'top-sha');
});

test('resolveFixture: variants-schema without batch still errors cleanly', () => {
  const selection = {
    slug: 'orphan',
    variants: [{ url: '/foo.html', source: 'foo.html', kind: 'html' }],
  };
  assert.throws(
    () => resolveFixture(selection),
    /carries no sourceSha256/,
  );
});

test('resolveFixture: variants-schema with missing manifest entry errors cleanly', () => {
  const selection = {
    slug: 'orphan',
    batch: 2,
    variants: [{ url: '/not-in-manifest.html', source: 'not-in-manifest.html', kind: 'html' }],
  };
  assert.throws(
    () => resolveFixture(selection),
    /carries no sourceSha256/,
  );
});

test('resolveFixture: variants-schema with unknown batch (no manifest file) errors cleanly', () => {
  const selection = {
    slug: 'orphan',
    batch: 999,
    variants: [{ url: '/foo.html', source: 'foo.html', kind: 'html' }],
  };
  assert.throws(
    () => resolveFixture(selection),
    /carries no sourceSha256/,
  );
});

test('resolveFixture: dom-wpt/selection/1 with malformed resources entries falls through', () => {
  const selection = {
    schema: 'dom-wpt/selection/1',
    slug: 'malformed',
    url: '/dom/baz.html',
    sourceFile: 'dom/baz.html',
    resources: [
      null,
      { path: 'dom/baz.html' }, // missing sha256
      { path: 'dom/baz.html', sha256: 42 }, // sha256 not a string
    ],
  };
  assert.throws(
    () => resolveFixture(selection),
    /carries no sourceSha256/,
  );
});

test('resolveFixture: missing all paths throws explicit error', () => {
  assert.throws(
    () => resolveFixture({ slug: 'nothing' }),
    /cannot resolve fixture path/,
  );
});

test('readVerifiedSource: variants-schema loads the pinned bytes end-to-end', () => {
  const selection = {
    wptRevision: 'e4262470e942d456c363f674c6b5eec749845aca',
    batch: 2,
    variants: [{
      url: '/dom/events/Event-timestamp-safe-resolution.html',
      source: 'dom/events/Event-timestamp-safe-resolution.html',
      kind: 'html',
    }],
    slug: 'dom-events-event-timestamp-safe-resolution',
  };
  const { html, bytes } = readVerifiedSource(selection);
  assert.ok(html.includes('Event-timestamp-safe-resolution') || html.includes('Event.timeStamp') || bytes.length > 0);
  assert.equal(sha256Hex(bytes), '571c5965d411cdd81aeb43418405698ef03b7083fa796d4e00f8b36f33a4c96f');
});
