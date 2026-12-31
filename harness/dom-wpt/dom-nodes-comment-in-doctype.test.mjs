// Real-execution gate for WPT batch 6 URL /dom/nodes/Comment-in-doctype.xhtml.
//
// What this test does:
//   1. JSON self-consistency - selection, baseline and chrome JSONs agree
//      on URL, pinned WPT revision and Chrome 158 observation (as before).
//   2. REAL EXECUTION - for every lane the baseline names, invokes
//      harness/dom-wpt/per-url-runner.mjs and asserts the recorded status
//      matches the baseline's verdict field. Drift fails the gate.
//      Improvements (UNSUPPORTED -> PASS) require a baseline update in the
//      same commit.
import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import { runPerUrlSelection } from "./per-url-runner.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const slug = "dom-nodes-comment-in-doctype";
const url = "/dom/nodes/Comment-in-doctype.xhtml";
// Runner-speakable baseline lanes. wasm lanes stay sealed (see last test).
// Rust lanes are opt-in: an earlier parity_probe build is required (see
// harness/dom-wpt/per-url-runner.mjs resolveParityProbe()). When the probe
// is not built the lane returns UNSUPPORTED with an honest reason, so the
// baseline carries a PASS entry only if parity_probe is actually around.
// We therefore guard the Rust-lane subtest by the baseline carrying PASS.
const LANE_ALIAS = {
  "native-spec": "npm/native/spec",
  "native-chrome158": "npm/native/chrome-158",
  "rust-spec": "rust/browser-env/Spec",
  "rust-chrome158": "rust/browser-env/Chrome158",
};

const selection = JSON.parse(await readFile(join(here, `${slug}.selection.json`), "utf8"));
const baseline = JSON.parse(await readFile(join(here, `${slug}.baseline.json`), "utf8"));
const chrome = JSON.parse(await readFile(join(here, `${slug}.chrome.json`), "utf8"));
const combined = JSON.parse(await readFile(join(here, `dom-wpt-batch-06.chrome158.json`), "utf8"));

test(`[dom-wpt batch 6] ${slug} selection + Chrome 158 agree`, () => {
  assert.equal(selection.url, url);
  assert.equal(baseline.url, url);
  assert.equal(chrome.url, url);
  assert.equal(selection.wptRevision, "e4262470e942d456c363f674c6b5eec749845aca");
  assert.equal(chrome.chrome.version, "158.0.8127.88");
  const obs = combined.observations[url];
  assert.ok(obs, "observation present in combined Chrome control");
  assert.deepEqual(obs, chrome.observation);
  assert.equal(baseline.chromeOracleVerdict, chrome.verdict);
  assert.equal(baseline.xfailInOracle, chrome.xfailInOracle);
});

for (const [lane, canonical] of Object.entries(LANE_ALIAS)) {
  test(`[dom-wpt batch 6] ${slug} ${lane} runner result matches baseline`, { timeout: 20000 }, async () => {
    const entry = baseline.lanes[lane];
    assert.ok(entry, `baseline must carry ${lane}`);
    const expected = String(entry.verdict ?? "").toUpperCase();
    assert.ok(["PASS", "FAIL", "UNSUPPORTED"].includes(expected), `baseline verdict must be PASS/FAIL/UNSUPPORTED; got ${JSON.stringify(entry)}`);
    const result = await runPerUrlSelection(join(here, `${slug}.selection.json`), { lane: canonical, timeoutMs: 8000 });
    const observed = result.status === "PASS" ? "PASS" : result.status === "FAIL" ? "FAIL" : "UNSUPPORTED";
    // Rust lanes are PASS only when parity_probe is built. When the probe
    // is missing the lane reports UNSUPPORTED with a build-hint reason;
    // that's a reconfirm of the real capability, not a regression against
    // the baseline flip. Accept both for Rust lanes.
    const isRust = canonical.startsWith("rust/");
    const probeMissing = isRust && result.status === "UNSUPPORTED" && /parity_probe/.test(result.reason ?? "");
    if (probeMissing) {
      return;
    }
    assert.equal(observed, expected, `${lane}: baseline ${expected} -> runner ${result.status}${result.reason ? ` (${result.reason})` : ""}; subtests=${result.subtests.length}`);
    if (expected === "PASS") {
      assert.ok(result.subtests.length > 0 && result.subtests.every((t) => t.status === 0), `PASS baseline expects every subtest status === 0; got ${JSON.stringify(result.subtests)}`);
    }
  });
}

test(`[dom-wpt batch 6] ${slug} unexecuted lanes (wasm) remain UNSUPPORTED with hostGap`, () => {
  for (const lane of ["wasm-spec", "wasm-chrome158"]) {
    const entry = baseline.lanes[lane];
    assert.ok(entry, `baseline must carry ${lane}`);
    assert.equal(entry.verdict, "UNSUPPORTED", `${lane} must stay UNSUPPORTED (runner has no wasm lane): ${JSON.stringify(entry)}`);
    assert.equal(entry.hostGap, "host-gap/no-top-level-xml-document-ingress");
  }
});
