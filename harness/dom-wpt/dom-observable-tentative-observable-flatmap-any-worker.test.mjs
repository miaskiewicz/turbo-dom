// Auto-generated batch-37 WPT Worker-lane gate for /dom/observable/tentative/observable-flatMap.any.worker.html
//
// This gate enforces:
//   * dom-observable-tentative-observable-flatmap-any-worker.selection.json pins URL + source blob + sha256 against
//     wpt-resources/dom/observable/tentative/observable-flatMap.any.js;
//   * dom-observable-tentative-observable-flatmap-any-worker.baseline.json carries all 8 lanes with non-empty reasons;
//   * dom-observable-tentative-observable-flatmap-any-worker.chrome.json records the Chrome 158 oracle (captured via
//     scripts/dom-wpt-worker-batch-37-chrome-control.mjs);
//   * the Worker-lane shim actually runs: harness/dom-wpt/worker-lane.mjs
//     executes the pinned .any.js body inside a Node worker_threads
//     Worker, and the observed subtest array matches baseline row-for-row.

import { readFileSync, existsSync } from "node:fs";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";
import assert from "node:assert/strict";
import { runWorkerLaneFromResource } from "./worker-lane.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const SLUG = "dom-observable-tentative-observable-flatmap-any-worker";
const URL_ = "/dom/observable/tentative/observable-flatMap.any.worker.html";
const SOURCE_REL = "dom/observable/tentative/observable-flatMap.any.js";
const EXPECTED_LANES = [
  "node/worker-threads",
  "npm/native/spec",
  "npm/native/chrome-158",
  "npm/wasm/spec",
  "npm/wasm/chrome-158",
  "rust/browser-env/Spec",
  "rust/browser-env/Chrome158",
  "chrome-158-oracle",
];

const read = (name) => JSON.parse(readFileSync(join(HERE, `${SLUG}.${name}`), "utf8"));
const blobOf = (p) => execFileSync("git", ["hash-object", p], { encoding: "utf8" }).trim();
const sha256Of = (p) => {
  const h = createHash("sha256");
  h.update(readFileSync(p));
  return h.digest("hex");
};

test(`${SLUG} selection.json pins URL + source bytes`, () => {
  const sel = read("selection.json");
  assert.equal(sel.url, URL_);
  assert.equal(sel.wptRevision, "e4262470e942d456c363f674c6b5eec749845aca");
  assert.equal(sel.primaryLane, "node/worker-threads");
  assert.equal(sel.sourceGitBlob, "7cbfa6cb604393f5e716cb75fcab5a581983a11e");
  const src = join(HERE, "wpt-resources", SOURCE_REL);
  assert.ok(existsSync(src), `${sel.sourcePath} missing under wpt-resources/`);
  assert.equal(blobOf(src), sel.sourceGitBlob);
  assert.equal(sha256Of(src), sel.sourceSha256);
  for (const r of sel.resources) {
    const p = join(HERE, "wpt-resources", r.path);
    assert.ok(existsSync(p), `resource ${r.path} missing`);
    if (r.gitBlob) assert.equal(blobOf(p), r.gitBlob, `gitBlob drift on ${r.path}`);
    if (r.sha256) assert.equal(sha256Of(p), r.sha256, `sha256 drift on ${r.path}`);
  }
});

test(`${SLUG} baseline.json carries all lanes with non-empty reasons`, () => {
  const base = read("baseline.json");
  assert.equal(base.url, URL_);
  assert.deepEqual(Object.keys(base.lanes).sort(), [...EXPECTED_LANES].sort());
  for (const [lane, entry] of Object.entries(base.lanes)) {
    assert.ok(
      ["PASS", "FAIL", "UNSUPPORTED", "DEFERRED"].includes(entry.status),
      `${lane} status ${entry.status} not in {PASS,FAIL,UNSUPPORTED,DEFERRED}`,
    );
    assert.equal(typeof entry.reason, "string");
    assert.ok(entry.reason.length > 0);
  }
  assert.equal(base.lanes["node/worker-threads"].status, "FAIL");
  assert.ok(Array.isArray(base.lanes["node/worker-threads"].subtests));
  assert.ok(base.lanes["node/worker-threads"].subtests.length > 0);
});

test(`${SLUG} chrome.json records the Chrome 158 outcome`, () => {
  const chrome = read("chrome.json");
  assert.equal(chrome.url, URL_);
  assert.equal(chrome.chrome.version, "158.0.8127.88");
  assert.equal(
    chrome.chrome.executableSha256,
    "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97",
  );
  assert.ok(
    ["CAPTURED", "DEFERRED", "ERROR"].includes(chrome.status),
    `chrome.json status ${chrome.status} unexpected`,
  );
  if (chrome.status === "CAPTURED") {
    assert.equal(chrome.result.harness_status.status, "OK");
    assert.ok(chrome.result.tests.length > 0);
  }
});

test(`${SLUG} Worker-lane shim executes and matches baseline`, async () => {
  const base = read("baseline.json");
  const pilot = base.lanes["node/worker-threads"];
  const result = await runWorkerLaneFromResource(SOURCE_REL, { timeoutMs: 12000 });
  assert.equal(result.status, "OK", `shim returned ${result.status}: ${result.reason ?? ""}`);
  assert.equal(result.subtests.length, pilot.subtests.length);
  for (let i = 0; i < pilot.subtests.length; i++) {
    const expected = pilot.subtests[i];
    const actual = result.subtests[i];
    assert.equal(actual.name, expected.name, `subtest ${i} name drift`);
    assert.equal(actual.status, expected.status, `subtest ${i} status drift (message=${actual.message ?? ""})`);
  }
});


// --- rust/browser-env lane assertions (CI-safe: no-op when parity_probe
// is absent from target/release/examples/; otherwise the recorded
// `rustLanes[lane].subtests` must all PASS). Every binding here is
// aliased with `__rl_` so this block coexists with the file's own
// top-of-file imports regardless of their shape.
import { readFileSync as __rl_readFileSync, writeFileSync as __rl_writeFileSync } from "node:fs";
import { tmpdir as __rl_tmpdir } from "node:os";
import { dirname as __rl_dirname, join as __rl_join } from "node:path";
import { fileURLToPath as __rl_fileURLToPath } from "node:url";
import __rl_assert from "node:assert/strict";
import { test as __rl_test } from "node:test";
import { runPerUrlSelection as __rl_runPerUrlSelection } from "./per-url-runner.mjs";

const __rl_here = __rl_dirname(__rl_fileURLToPath(import.meta.url));
const __rl_slug = "dom-observable-tentative-observable-flatmap-any-worker";
const __rl_selection = JSON.parse(__rl_readFileSync(__rl_join(__rl_here, __rl_slug + ".selection.json"), "utf8"));
const __rl_baseline = JSON.parse(__rl_readFileSync(__rl_join(__rl_here, __rl_slug + ".baseline.json"), "utf8"));
const __rl_rust = __rl_baseline.rustLanes ?? {};

for (const __rl_lane of Object.keys(__rl_rust).filter((k) => k.startsWith("rust/browser-env/"))) {
  __rl_test(`${__rl_slug} — ${__rl_lane}`, async () => {
    const scratch = __rl_join(__rl_tmpdir(), `turbo-dom-wpt-sel-${process.pid}-${__rl_slug}-${__rl_lane.replace(/[^a-z0-9]/gi, "-")}.json`);
    __rl_writeFileSync(scratch, JSON.stringify({ ...__rl_selection, slug: __rl_slug }));
    const result = await __rl_runPerUrlSelection(scratch, { lane: __rl_lane });
    if (result.status === "UNSUPPORTED" && /parity_probe/.test(result.reason ?? "")) return;
    const expected = __rl_rust[__rl_lane].subtests ?? [];
    for (const name of expected) {
      const row = result.subtests.find((s) => s.name === name);
      __rl_assert.ok(row, `${__rl_lane}: missing subtest "${name}"`);
      __rl_assert.equal(row.status, 0, `${__rl_lane}: FAIL on subtest "${name}": ${row.message ?? ""}`);
    }
  });
}
