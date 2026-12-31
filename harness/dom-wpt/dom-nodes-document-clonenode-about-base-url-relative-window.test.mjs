// Auto-generated per-URL regression gate for /dom/nodes/Document-cloneNode-about-base-url-relative.window.html.
// Part of the canonical flat layout at harness/dom-wpt/<slug>.* .
// Verifies: (a) selection.json records the pinned resource bytes committed
// under harness/dom-wpt/wpt-resources/, (b) baseline.json pins every one of
// the 6 execution lanes to its current status (regression = drift; an
// improvement must ship the capability + flip in the same commit), and
// (c) chrome.json records a Chrome 158.0.8127.88 oracle captured by
// scripts/dom-nodes-document-clonenode-about-base-url-relative-window-chrome-control.mjs with a pinned subtest rollup.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = join(HERE, "..", "..");
const SLUG = "dom-nodes-document-clonenode-about-base-url-relative-window";
const URL = "/dom/nodes/Document-cloneNode-about-base-url-relative.window.html";
const WPT_REV = "e4262470e942d456c363f674c6b5eec749845aca";

const load = (name) => JSON.parse(readFileSync(join(HERE, name), "utf8"));

test(`${SLUG}: selection.json pins $/dom/nodes/Document-cloneNode-about-base-url-relative.window.html at the batch WPT revision`, () => {
  const sel = load(`${SLUG}.selection.json`);
  assert.equal(sel.id, `${SLUG}.selection`);
  assert.equal(sel.wptRevision, WPT_REV);
  assert.equal(sel.url, URL);
  assert.ok(Array.isArray(sel.pinnedResources) && sel.pinnedResources.length > 0);
  for (const row of sel.pinnedResources) {
    assert.match(row.gitBlob, /^[0-9a-f]{40}$/, `gitBlob for ${row.path}`);
    if (row.status === "closure-gap") continue;
    assert.match(row.sha256, /^[0-9a-f]{64}$/, `sha256 for ${row.path}`);
    assert.ok(row.committedPath, `committedPath for ${row.path}`);
    const bytes = readFileSync(join(REPO, row.committedPath));
    const actual = createHash("sha256").update(bytes).digest("hex");
    assert.equal(actual, row.sha256, `bytes drift at ${row.path}`);
  }
});

test(`${SLUG}: baseline.json pins 6 lanes with per-lane reasons`, () => {
  const bl = load(`${SLUG}.baseline.json`);
  assert.equal(bl.id, `${SLUG}.baseline`);
  assert.equal(bl.wptRevision, WPT_REV);
  const expectedLanes = [
    "npm/native/spec", "npm/native/chrome-158",
    "npm/wasm/spec", "npm/wasm/chrome-158",
    "rust/browser-env/spec", "rust/browser-env/chrome-158",
  ];
  assert.deepEqual(Object.keys(bl.lanes).sort(), expectedLanes.slice().sort());
  const valid = new Set(["PASS", "FAIL", "ERROR", "TIMEOUT", "XFAIL", "XPASS", "UNSUPPORTED"]);
  for (const lane of expectedLanes) {
    const e = bl.lanes[lane];
    assert.ok(valid.has(e.status), `${lane} status ${e.status}`);
    assert.ok(e.reason && e.reason.length > 0, `${lane} reason`);
  }
});

test(`${SLUG}: chrome.json pins the Chrome 158.0.8127.88 oracle`, () => {
  const c = load(`${SLUG}.chrome.json`);
  assert.equal(c.id, `${SLUG}.chrome`);
  assert.equal(c.wptRevision, WPT_REV);
  assert.equal(c.url, URL);
  assert.equal(c.oracle.chrome.version, "158.0.8127.88");
  assert.equal(
    c.oracle.chrome.executableSha256,
    "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97",
  );
  assert.equal(c.oracle.subtests.length, 4);
  assert.deepEqual(c.oracle.subtestRollup, {"1": 4});
  assert.ok(c.probe.startsWith("scripts/") && c.probe.endsWith("-chrome-control.mjs"));
});
