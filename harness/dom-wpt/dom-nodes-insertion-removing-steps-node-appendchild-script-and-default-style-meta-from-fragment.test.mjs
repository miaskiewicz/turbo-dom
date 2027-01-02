// Canonical per-URL baseline gate for WPT Batch 17.
// Slug: dom-nodes-insertion-removing-steps-node-appendchild-script-and-default-style-meta-from-fragment
// URL:  /dom/nodes/insertion-removing-steps/Node-appendChild-script-and-default-style-meta-from-fragment.html
//
// Insertion-removing-steps lanes: the four baseline lanes (native-spec,
// native-chrome158, wasm-spec, wasm-chrome158) all stay NOT_MEASURED here
// because these URLs exercise script-and-sibling insertion ordering —
// a callback-ordered browser-env feature (script exec, `connectedCallback`,
// media network fetches, iframe `beforescriptexecute`). The reviewed shared
// runner (harness/dom-wpt/runner.mjs, Batch 1) will promote lanes in the
// same commit that lands the matching feature wiring in each adapter.
// `npm test` globs `test/*.mjs` and does not pick up this file directly;
// the runner sweeps `harness/dom-wpt/*.test.mjs` for the four-lane runs.
// Manual invocation:
//   node --test harness/dom-wpt/dom-nodes-insertion-removing-steps-node-appendchild-script-and-default-style-meta-from-fragment.test.mjs

import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { strict as assert } from "node:assert";
import { test } from "node:test";

const here = dirname(fileURLToPath(import.meta.url));
const selection = JSON.parse(readFileSync(join(here, "dom-nodes-insertion-removing-steps-node-appendchild-script-and-default-style-meta-from-fragment.selection.json"), "utf8"));
const baseline = JSON.parse(readFileSync(join(here, "dom-nodes-insertion-removing-steps-node-appendchild-script-and-default-style-meta-from-fragment.baseline.json"), "utf8"));
const chrome = JSON.parse(readFileSync(join(here, "dom-nodes-insertion-removing-steps-node-appendchild-script-and-default-style-meta-from-fragment.chrome.json"), "utf8"));
const wptManifest = JSON.parse(readFileSync(join(here, "wpt-resources/batch-17.resources-manifest.json"), "utf8"));
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

test("[dom-nodes-insertion-removing-steps-node-appendchild-script-and-default-style-meta-from-fragment] selection pins /dom/nodes/insertion-removing-steps/Node-appendChild-script-and-default-style-meta-from-fragment.html", () => {
  assert.equal(selection.wptRevision, 'e4262470e942d456c363f674c6b5eec749845aca');
  assert.equal(selection.variants.length, 1);
  assert.equal(selection.variants[0].url, '/dom/nodes/insertion-removing-steps/Node-appendChild-script-and-default-style-meta-from-fragment.html');
  assert.equal(selection.variants[0].source, 'dom/nodes/insertion-removing-steps/Node-appendChild-script-and-default-style-meta-from-fragment.html');
});

test("[dom-nodes-insertion-removing-steps-node-appendchild-script-and-default-style-meta-from-fragment] every resource is byte-identical to the shared pin", () => {
  for (const [path, record] of Object.entries(wptManifest.resources)) {
    const bytes = readFileSync(join(here, "wpt-resources", path));
    assert.equal(sha256(bytes), record.sha256, `${path}: on-disk hash drifted from pin`);
  }
});

test("[dom-nodes-insertion-removing-steps-node-appendchild-script-and-default-style-meta-from-fragment] chrome oracle locks Chrome 158.0.8127.88 + executable SHA", () => {
  assert.equal(chrome.browser, "158.0.8127.88");
  assert.equal(chrome.chromeExecutableSha256, "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97");
  assert.equal(chrome.url, '/dom/nodes/insertion-removing-steps/Node-appendChild-script-and-default-style-meta-from-fragment.html');
  assert.equal(chrome.case.url, '/dom/nodes/insertion-removing-steps/Node-appendChild-script-and-default-style-meta-from-fragment.html');
});

test("[dom-nodes-insertion-removing-steps-node-appendchild-script-and-default-style-meta-from-fragment] baseline lanes stay NOT_MEASURED until the shared runner arrives", () => {
  for (const lane of ["native-spec", "native-chrome158", "wasm-spec", "wasm-chrome158"]) {
    assert.equal(baseline.lanes[lane].status, "NOT_MEASURED",
      `${lane}: promoting a lane requires the reviewed runner in the same commit`);
  }
});
