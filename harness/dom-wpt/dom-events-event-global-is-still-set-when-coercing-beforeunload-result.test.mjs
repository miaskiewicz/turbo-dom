// WPT regression gate — slug: dom-events-event-global-is-still-set-when-coercing-beforeunload-result
// URL: /dom/events/event-global-is-still-set-when-coercing-beforeunload-result.html
// Pin: e4262470e942d456c363f674c6b5eec749845aca
//
// PASS stays PASS, FAIL stays FAIL, UNSUPPORTED* stays UNSUPPORTED* unless
// changed in the SAME commit as the capability-landing fix. Drift fails.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const SLUG = "dom-events-event-global-is-still-set-when-coercing-beforeunload-result";
const URL = "/dom/events/event-global-is-still-set-when-coercing-beforeunload-result.html";
const PIN = "e4262470e942d456c363f674c6b5eec749845aca";

const ALLOWED_STATUSES = Object.freeze([
  'PASS', 'FAIL', 'TIMEOUT', 'ERROR',
  'UNSUPPORTED', 'UNSUPPORTED_PENDING_HOST_CONTROL', 'UNSUPPORTED_PENDING_WPTSERVE',
]);

const EXPECTED_LANES = Object.freeze([
  'npm-native-spec','npm-native-chrome-158','npm-wasm-spec','npm-wasm-chrome-158',
  'rust-spec','rust-chrome-158',
]);

const readJson = (name) => JSON.parse(readFileSync(join(here, name), 'utf8'));
const sha256 = (buf) => createHash('sha256').update(buf).digest('hex');

test(`dom-wpt/${SLUG}: pin and URL are frozen`, () => {
  const sel = readJson(`${SLUG}.selection.json`);
  const base = readJson(`${SLUG}.baseline.json`);
  const ch = readJson(`${SLUG}.chrome.json`);
  assert.equal(sel.url, URL);
  assert.equal(sel.wptRevision, PIN);
  assert.equal(base.url, URL);
  assert.equal(base.wptRevision, PIN);
  assert.equal(ch.url, URL);
  assert.equal(ch.wptRevision, PIN);
  assert.equal(ch.chrome.executableSha256,
    '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
});

test(`dom-wpt/${SLUG}: every selection resource matches the on-disk byte`, () => {
  const sel = readJson(`${SLUG}.selection.json`);
  assert.equal(sel.sealed, true);
  for (const r of sel.resources) {
    const buf = readFileSync(join(here, 'wpt-resources', r.path));
    assert.equal(sha256(buf), r.sha256, `${r.path}: sha256 drift`);
    assert.equal(buf.length, r.bytes, `${r.path}: byte-length drift`);
  }
});

test(`dom-wpt/${SLUG}: baseline source byte matches selection source`, () => {
  const sel = readJson(`${SLUG}.selection.json`);
  const base = readJson(`${SLUG}.baseline.json`);
  const src = readFileSync(join(here, 'wpt-resources', sel.sourceFile));
  assert.equal(sha256(src), base.sourceSha256,
    'baseline.sourceSha256 does not match the sealed source bytes');
});

test(`dom-wpt/${SLUG}: baseline lane coverage and allowed-status set`, () => {
  const base = readJson(`${SLUG}.baseline.json`);
  assert.deepEqual(Object.keys(base.lanes).sort(), [...EXPECTED_LANES].sort());
  for (const lane of EXPECTED_LANES) {
    const cell = base.lanes[lane];
    assert.ok(cell, `${lane}: missing`);
    assert.ok(ALLOWED_STATUSES.includes(cell.status),
      `${lane}: status ${cell.status} not in allowed set`);
    assert.ok(cell.note && cell.note.length > 0,
      `${lane}: missing note`);
  }
});

test(`dom-wpt/${SLUG}: regression-gate semantics are frozen`, () => {
  const base = readJson(`${SLUG}.baseline.json`);
  const g = base.regressionGateSemantics;
  assert.equal(g.passStaysPass, true);
  assert.equal(g.failStaysFail, true);
  assert.equal(g.driftFailsGate, true);
});

test(`dom-wpt/${SLUG}: Chrome oracle has an allowed status`, () => {
  const ch = readJson(`${SLUG}.chrome.json`);
  assert.ok(ALLOWED_STATUSES.includes(ch.status),
    `chrome oracle status ${ch.status} not in allowed set`);
});
