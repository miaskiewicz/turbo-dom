// WPT batch 11 gate — dom-nodes-document-contenttype-contenttype-contenttype_html.
//
// Baseline anchor: pass stays pass, fail stays fail, drift fails the gate.
// Any lane transition requires a baseline update + the supporting fix in a
// single commit (never flip the assertion in isolation).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, existsSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { dirname, join, resolve } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const slug = 'dom-nodes-document-contenttype-contenttype-contenttype_html';
const LANES = ['chrome158', 'npm-native', 'npm-wasm', 'rust-browser-env'];

const selection = JSON.parse(readFileSync(join(here, `${slug}.selection.json`), 'utf8'));
const baseline  = JSON.parse(readFileSync(join(here, `${slug}.baseline.json`),  'utf8'));
const oracle    = JSON.parse(readFileSync(join(here, `${slug}.chrome.json`),    'utf8'));

test(`${slug}: selection/baseline/chrome agree on identity`, () => {
  for (const f of [selection, baseline, oracle]) assert.equal(f.slug, slug);
  assert.equal(selection.wptRevision, baseline.wptRevision);
  assert.equal(selection.wptRevision, oracle.wptRevision);
});

test(`${slug}: pinned WPT source matches selection sha256`, () => {
  const repo = resolve(here, '..', '..');
  const abs = join(repo, selection.localSource);
  assert.ok(existsSync(abs), `local source present: ${selection.localSource}`);
  const got = createHash('sha256').update(readFileSync(abs)).digest('hex');
  assert.equal(got, selection.sourceSha256);
});

test(`${slug}: baseline carries the full four-lane set`, () => {
  for (const lane of LANES) assert.ok(lane in baseline.lanes, `missing lane ${lane}`);
});

test(`${slug}: baseline anchor (pass stays pass, drift fails)`, () => {
  // Current recorded status for every lane. If a lane later starts passing,
  // land the baseline update and the implementation fix in one commit.
  for (const lane of LANES) {
    const l = baseline.lanes[lane];
    assert.equal(l.status, 'UNSUPPORTED', `${slug} / ${lane}: baseline drifted`);
    assert.deepEqual(l.subtests, []);
  }
});

test(`${slug}: chrome oracle state is consistent with the baseline`, () => {
  assert.equal(oracle.captured, false);
  assert.equal(
    oracle.chromeExecutableSha256,
    '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'
  );
  assert.deepEqual(oracle.subtests, []);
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
const __rl_slug = "dom-nodes-document-contenttype-contenttype-contenttype_html";
const __rl_selection = JSON.parse(__rl_readFileSync(__rl_join(__rl_here, __rl_slug + ".selection.json"), "utf8"));
const __rl_baseline = JSON.parse(__rl_readFileSync(__rl_join(__rl_here, __rl_slug + ".baseline.json"), "utf8"));
const __rl_rust = __rl_baseline.rustLanes ?? {};

for (const __rl_lane of Object.keys(__rl_rust).filter((k) => k.startsWith("rust/browser-env/"))) {
  __rl_test(`${__rl_slug} — ${__rl_lane}`, async () => {
    const scratch = __rl_join(__rl_tmpdir(), `turbo-dom-wpt-sel-${process.pid}-${__rl_slug}-${__rl_lane.replace(/[^a-z0-9]/gi, "-")}.json`);
    __rl_writeFileSync(scratch, JSON.stringify({ ...__rl_selection, slug: __rl_slug }));
    const result = await __rl_runPerUrlSelection(scratch, { lane: __rl_lane });
    if (result.status === "UNSUPPORTED" && /parity_probe/.test(result.reason ?? "")) return;
    __rl_assert.equal(result.status, "PASS", `${__rl_lane} expected PASS; got ${result.status}: ${result.reason ?? ""}`);
    const expected = __rl_rust[__rl_lane].subtests ?? [];
    __rl_assert.equal(result.subtests.length, expected.length, `${__rl_lane}: subtest count mismatch (expected ${expected.length}, got ${result.subtests.length})`);
    for (const name of expected) {
      const row = result.subtests.find((s) => s.name === name);
      __rl_assert.ok(row, `${__rl_lane}: missing subtest "${name}"`);
      __rl_assert.equal(row.status, 0, `${__rl_lane}: FAIL on subtest "${name}": ${row.message ?? ""}`);
    }
  });
}
