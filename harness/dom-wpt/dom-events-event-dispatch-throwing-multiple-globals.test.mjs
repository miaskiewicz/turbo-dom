// Self-consistency gate for WPT batch 8 URL /dom/events/Event-dispatch-throwing-multiple-globals.html
// (slug "dom-events-event-dispatch-throwing-multiple-globals"). Discovered by `node --test test/*.mjs`? No — this file
// lives under harness/dom-wpt/ so that the `dom-401.*` / `dom-next50.*`
// prefix layout stays consistent per the release handoff's canonical format.
// It is imported by harness/dom-wpt/wpt-batch-08.aggregate.test.mjs, which
// test/ picks up via its own re-export.
//
// This gate does NOT execute WPT. It enforces that:
//   * dom-events-event-dispatch-throwing-multiple-globals.selection.json pins the right URL and source bytes;
//   * harness/dom-wpt/wpt-resources/dom/events/Event-dispatch-throwing-multiple-globals.html `git hash-object`
//     equals the selection's sourceGitBlob and sha256 equals sourceSha256;
//   * dom-events-event-dispatch-throwing-multiple-globals.baseline.json carries all 7 lanes with non-empty reasons;
//   * dom-events-event-dispatch-throwing-multiple-globals.chrome.json records the Chrome 158 testharness outcome for
//     this URL (or DEFERRED with a specific reason).

import { readFileSync, existsSync } from "node:fs";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";
import assert from "node:assert/strict";
import { runPerUrlSelection, classifyDrift } from "./per-url-runner.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const SLUG = "dom-events-event-dispatch-throwing-multiple-globals";
const URL_ = "/dom/events/Event-dispatch-throwing-multiple-globals.html";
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
  test(`${SLUG} ${lane} runner result respects baseline (UNSUPPORTED bail or improvement)`, { timeout: 20000 }, async () => {
    const base = read("baseline.json");
    const entry = base.lanes[lane];
    assert.ok(entry, `baseline must carry ${lane}`);
    const expected = String(entry.status ?? "").toUpperCase();
    assert.ok(["PASS", "FAIL", "UNSUPPORTED"].includes(expected), `baseline status must be PASS/FAIL/UNSUPPORTED; got ${JSON.stringify(entry)}`);
    const result = await runPerUrlSelection(join(HERE, `${SLUG}.selection.json`), { lane, timeoutMs: 8000 });
    // CI-safe: when parity_probe is absent from target/release/examples/
    // (CI without the V8 158 SDK), the rust lane reports UNSUPPORTED and
    // we treat it as the baseline-pinned state (no regression, no improvement).
    if (lane.startsWith("rust/browser-env/") && result.status === "UNSUPPORTED" && /parity_probe/.test(result.reason ?? "")) return;
    const drift = classifyDrift(expected, result.status);
    if (drift.kind === "regression") {
      assert.fail(`REGRESSION ${lane}: ${drift.detail}; runner reason=${result.reason ?? ""}, subtests=${result.subtests.length}`);
    }
    if (drift.kind === "improvement") {
      assert.fail(`IMPROVEMENT ${lane}: ${drift.detail}. Update baseline in the same commit: observed runner status=${result.status}, subtests=${result.subtests.length}`);
    }
    // ok: baseline UNSUPPORTED + runner FAIL/TIMEOUT/HARNESS_ERROR/UNSUPPORTED is a runtime bail on a documented capability gap. Reason text in baseline is the pinned diagnostic.
    assert.equal(drift.kind, "ok", `classifyDrift returned ${drift.kind}: ${drift.detail}`);
  });
}

test(`${SLUG} baseline reason names the missing surface (not a generic bail)`, () => {
  const base = read("baseline.json");
  for (const lane of RUNNER_LANES) {
    const entry = base.lanes[lane];
    if (entry.status !== "UNSUPPORTED") continue;
    assert.ok(typeof entry.reason === "string" && entry.reason.length > 60, `${lane} UNSUPPORTED reason must name the missing surface in detail; got ${entry.reason?.length ?? 0} chars`);
    assert.ok(!/needs.*hostNeeds/.test(entry.reason), `${lane} UNSUPPORTED reason still carries the generic hostNeeds placeholder: ${entry.reason}`);
  }
});

test(`${SLUG} chrome-158/vs-spec: Chrome non-conform subtest count is pinned`, { timeout: 2000 }, async () => {
  const result = await runPerUrlSelection(join(HERE, `${SLUG}.selection.json`), { lane: "chrome-158/vs-spec" });
  const base = read("baseline.json");
  base.chromeVsSpec ??= {};
  if (typeof base.chromeVsSpec.expectedNonConform === "number") {
    assert.equal(result.chromeNonConformSubtests?.length ?? 0, base.chromeVsSpec.expectedNonConform, `Chrome non-conform count drifted vs baseline.chromeVsSpec.expectedNonConform`);
  }
  // On first run (no baseline.chromeVsSpec yet) just assert the lane returned a readable summary.
  assert.ok(["PASS", "FAIL", "UNSUPPORTED"].includes(result.status), `chrome-158/vs-spec result shape unexpected: ${result.status}`);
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
const __rl_slug = "dom-events-event-dispatch-throwing-multiple-globals";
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
