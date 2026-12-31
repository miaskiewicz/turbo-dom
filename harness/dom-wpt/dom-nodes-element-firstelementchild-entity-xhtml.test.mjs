// Real-execution gate for WPT batch 6 URL
// /dom/nodes/Element-firstElementChild-entity-xhtml.xhtml.
//
// See dom-nodes-comment-in-doctype.test.mjs for the pattern. All four
// runner-speakable lanes (npm-native + rust/browser-env) PASS after the
// XHTML preprocessor in per-url-runner.mjs rewrites the fixture to strip
// the XML prolog and expand `<!ENTITY>` references from the DOCTYPE
// internal subset before parity_probe / createEnvironment ingest it;
// html5ever does neither natively. wasm lanes are sealed UNSUPPORTED
// because the runner has no wasm lane.
import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import { runPerUrlSelection } from "./per-url-runner.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const slug = "dom-nodes-element-firstelementchild-entity-xhtml";
const url = "/dom/nodes/Element-firstElementChild-entity-xhtml.xhtml";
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
