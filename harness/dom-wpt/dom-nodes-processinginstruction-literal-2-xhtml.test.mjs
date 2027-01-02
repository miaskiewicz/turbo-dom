// Self-consistency gate for WPT batch 8 URL /dom/nodes/ProcessingInstruction-literal-2.xhtml
// (slug "dom-nodes-processinginstruction-literal-2-xhtml"). Discovered by `node --test test/*.mjs`? No — this file
// lives under harness/dom-wpt/ so that the `dom-401.*` / `dom-next50.*`
// prefix layout stays consistent per the release handoff's canonical format.
// It is imported by harness/dom-wpt/wpt-batch-08.aggregate.test.mjs, which
// test/ picks up via its own re-export.
//
// This gate does NOT execute WPT. It enforces that:
//   * dom-nodes-processinginstruction-literal-2-xhtml.selection.json pins the right URL and source bytes;
//   * harness/dom-wpt/wpt-resources/dom/nodes/ProcessingInstruction-literal-2.xhtml `git hash-object`
//     equals the selection's sourceGitBlob and sha256 equals sourceSha256;
//   * dom-nodes-processinginstruction-literal-2-xhtml.baseline.json carries all 7 lanes with non-empty reasons;
//   * dom-nodes-processinginstruction-literal-2-xhtml.chrome.json records the Chrome 158 testharness outcome for
//     this URL (or DEFERRED with a specific reason).

import { readFileSync, existsSync } from "node:fs";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";
import assert from "node:assert/strict";
import { runPerUrlSelection } from "./per-url-runner.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const SLUG = "dom-nodes-processinginstruction-literal-2-xhtml";
const URL_ = "/dom/nodes/ProcessingInstruction-literal-2.xhtml";
const EXPECTED_LANES = ["npm/native/spec", "npm/native/chrome-158", "npm/wasm/spec", "npm/wasm/chrome-158", "rust/browser-env/Spec", "rust/browser-env/Chrome158", "chrome-158-oracle"];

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
  const src = join(HERE, "wpt-resources", sel.sourcePath);
  assert.ok(existsSync(src), `${sel.sourcePath} missing under wpt-resources/`);
  assert.equal(blobOf(src), sel.sourceGitBlob);
  assert.equal(sha256Of(src), sel.sourceSha256);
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
});

const RUNNER_LANES = ["npm/native/spec", "npm/native/chrome-158", "rust/browser-env/Spec", "rust/browser-env/Chrome158"];
for (const lane of RUNNER_LANES) {
  test(`${SLUG} ${lane} runner result matches baseline`, { timeout: 20000 }, async () => {
    const base = read("baseline.json");
    const entry = base.lanes[lane];
    assert.ok(entry, `baseline must carry ${lane}`);
    const expected = String(entry.status ?? "").toUpperCase();
    assert.ok(["PASS", "FAIL", "UNSUPPORTED"].includes(expected), `baseline status must be PASS/FAIL/UNSUPPORTED; got ${JSON.stringify(entry)}`);
    const result = await runPerUrlSelection(join(HERE, `${SLUG}.selection.json`), { lane, timeoutMs: 8000 });
    const observed = result.status === "PASS" ? "PASS" : result.status === "FAIL" ? "FAIL" : "UNSUPPORTED";
    assert.equal(observed, expected, `${lane}: baseline ${expected} -> runner ${result.status}${result.reason ? ` (${result.reason})` : ""}; subtests=${result.subtests.length}`);
    if (expected === "PASS") {
      assert.ok(result.subtests.length > 0 && result.subtests.every((t) => t.status === 0), `PASS baseline expects every subtest status === 0; got ${JSON.stringify(result.subtests)}`);
    }
  });
}

test(`${SLUG} unexecuted lanes (wasm, chrome-158-oracle) keep their baseline status`, () => {
  const base = read("baseline.json");
  for (const lane of ["npm/wasm/spec", "npm/wasm/chrome-158"]) {
    assert.ok(base.lanes[lane], `baseline must carry ${lane}`);
    assert.equal(base.lanes[lane].status, "UNSUPPORTED", `${lane} has no runner; must stay UNSUPPORTED`);
  }
  const oracle = base.lanes["chrome-158-oracle"];
  assert.ok(oracle, "chrome-158-oracle lane present");
  assert.ok(["PASS", "FAIL", "DEFERRED"].includes(oracle.status), `chrome-158-oracle status must be PASS/FAIL/DEFERRED; got ${JSON.stringify(oracle)}`);
});
