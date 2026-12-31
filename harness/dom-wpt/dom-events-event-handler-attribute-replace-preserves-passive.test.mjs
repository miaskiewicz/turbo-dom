// Canonical per-URL baseline gate for WPT Batch 2.
// Slug: dom-events-event-handler-attribute-replace-preserves-passive
// URL:  /dom/events/event-handler-attribute-replace-preserves-passive.html
//
// `npm test` globs `test/*.mjs` and does not pick up this file directly; it runs
// when `harness/dom-wpt/runner.mjs` (being built by the Batch 1 session) sweeps
// `harness/dom-wpt/*.test.mjs` for the four-lane runs (native/spec, native/chrome158,
// wasm/spec, wasm/chrome158) and diffs against `dom-events-event-handler-attribute-replace-preserves-passive.baseline.json`.
//
// Until that runner lands, this file is a self-contained integrity gate:
// it verifies the per-URL selection + resource closure + Chrome 158 oracle are
// byte-identical to the committed pins, and that the baseline keeps each lane
// at NOT_MEASURED (pass-stays-pass). Manual invocation:
//   node --test harness/dom-wpt/dom-events-event-handler-attribute-replace-preserves-passive.test.mjs

import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { strict as assert } from "node:assert";
import { test } from "node:test";

const here = dirname(fileURLToPath(import.meta.url));
const selection = JSON.parse(readFileSync(join(here, "dom-events-event-handler-attribute-replace-preserves-passive.selection.json"), "utf8"));
const baseline = JSON.parse(readFileSync(join(here, "dom-events-event-handler-attribute-replace-preserves-passive.baseline.json"), "utf8"));
const chrome = JSON.parse(readFileSync(join(here, "dom-events-event-handler-attribute-replace-preserves-passive.chrome.json"), "utf8"));
const wptManifest = JSON.parse(readFileSync(join(here, "wpt-resources/batch-02.resources-manifest.json"), "utf8"));
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

test("[dom-events-event-handler-attribute-replace-preserves-passive] selection pins /dom/events/event-handler-attribute-replace-preserves-passive.html", () => {
  assert.equal(selection.wptRevision, 'e4262470e942d456c363f674c6b5eec749845aca');
  assert.equal(selection.variants.length, 1);
  assert.equal(selection.variants[0].url, '/dom/events/event-handler-attribute-replace-preserves-passive.html');
  assert.equal(selection.variants[0].source, 'dom/events/event-handler-attribute-replace-preserves-passive.html');
});

test("[dom-events-event-handler-attribute-replace-preserves-passive] every resource is byte-identical to the shared pin", () => {
  for (const [path, record] of Object.entries(wptManifest.resources)) {
    const bytes = readFileSync(join(here, "wpt-resources", path));
    assert.equal(sha256(bytes), record.sha256, `${path}: on-disk hash drifted from pin`);
  }
});

test("[dom-events-event-handler-attribute-replace-preserves-passive] chrome oracle locks Chrome 158.0.8127.88 + executable SHA", () => {
  assert.equal(chrome.browser, "158.0.8127.88");
  assert.equal(chrome.chromeExecutableSha256, "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97");
  assert.equal(chrome.url, '/dom/events/event-handler-attribute-replace-preserves-passive.html');
  assert.equal(chrome.case.url, '/dom/events/event-handler-attribute-replace-preserves-passive.html');
});

test("[dom-events-event-handler-attribute-replace-preserves-passive] baseline lanes stay NOT_MEASURED until the shared runner arrives", () => {
  for (const lane of ["native-spec", "native-chrome158", "wasm-spec", "wasm-chrome158"]) {
    assert.equal(baseline.lanes[lane].status, "NOT_MEASURED",
      `${lane}: promoting a lane requires the reviewed runner in the same commit`);
  }
});
