// Shared gate for the per-URL batch-15 WPT-conformance tests under
// harness/dom-wpt/dom-{nodes,ranges,traversal}-*.test.mjs.
//
// For each URL the three sibling pinned docs
//   <slug>.selection.json  — URL identity + pinned source + resource closure
//   <slug>.baseline.json   — per-lane expected outcome
//   <slug>.chrome.json     — Chrome 158 oracle capture
// are loaded and checked:
//   * resource closure: every pinned resource exists under wpt-resources/
//     and its git blob + sha256 match
//   * baseline-drift: every lane's status is the one pinned in baseline.json
//     (UNSUPPORTED today; once a lane moves beyond, add its runner here)
//   * oracle contract: a captured Chrome 158 oracle must agree with the
//     combined control (dom-wpt-batch-15.chrome158.json); a deferred oracle
//     is valid only while every baseline lane is UNSUPPORTED.
//
// Run-ephemeral per-lane logs land under target/wpt-runs/batch-15/, already
// covered by the existing /target gitignore rule.

import { createHash } from 'node:crypto';
import { readFileSync, existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import assert from 'node:assert/strict';
import { runPerUrlSelection } from './per-url-runner.mjs';

// Map batch-15 baseline lane names → per-url-runner lane ids.
const LANE_TO_RUNNER = Object.freeze({
  'npm-native-spec': 'npm/native/spec',
  'npm-native-chrome-158': 'npm/native/chrome-158',
  'rust-spec': 'rust/browser-env/Spec',
  'rust-chrome158': 'rust/browser-env/Chrome158',
});

function readJson(path) {
  return JSON.parse(readFileSync(path, 'utf8'));
}

function verifyClosure(selection, resourcesRoot) {
  for (const r of selection.resources) {
    const p = join(resourcesRoot, r.path);
    if (!existsSync(p)) throw new Error(`missing pinned resource: ${r.path}`);
    const bytes = readFileSync(p);
    const sha1 = createHash('sha1');
    sha1.update(`blob ${bytes.length}\0`);
    sha1.update(bytes);
    const gb = sha1.digest('hex');
    if (gb !== r.gitBlob) throw new Error(`gitBlob drift on ${r.path}: ${gb} != ${r.gitBlob}`);
    if (r.sha256) {
      const sha = createHash('sha256').update(bytes).digest('hex');
      if (sha !== r.sha256) throw new Error(`sha256 drift on ${r.path}: ${sha} != ${r.sha256}`);
    }
  }
}

function checkBaselineLane(laneName, laneBaseline) {
  assert.ok(laneBaseline, `missing baseline for lane ${laneName}`);
  const { status } = laneBaseline;
  if (status === 'UNSUPPORTED') {
    assert.equal(status, 'UNSUPPORTED');
    assert.ok(laneBaseline.reason?.length > 0, `UNSUPPORTED lane ${laneName} must carry a reason`);
    assert.deepEqual(laneBaseline.subtests, [], `UNSUPPORTED lane ${laneName} must pin no subtests`);
    return;
  }
  if (status === 'PASS') {
    // PASS lanes must still carry an explanation so the gate is readable.
    assert.ok(laneBaseline.reason?.length > 0, `PASS lane ${laneName} must carry a reason`);
    return;
  }
  throw new Error(`lane ${laneName} baseline status ${status} has no runner yet; add one in batch-15-runner.mjs before setting this baseline`);
}

async function runLaneAndCheck(slug, selectionPath, laneName, laneBaseline) {
  const runnerLane = LANE_TO_RUNNER[laneName];
  if (!runnerLane) return; // not runnable via per-url-runner (e.g. chrome-158-oracle / wasm lanes)
  const expected = String(laneBaseline.status ?? '').toUpperCase();
  if (expected !== 'PASS') return; // only enforce PASS baselines live (UNSUPPORTED stays doc-only)
  const result = await runPerUrlSelection(selectionPath, { lane: runnerLane });
  assert.equal(result.status, 'PASS',
    `lane ${laneName} baseline is PASS but runner returned ${result.status}: ${result.reason ?? JSON.stringify(result.subtests?.slice(0, 2))}`);
  if (laneBaseline.crashOnly) {
    assert.equal(result.crashOnly, true, `lane ${laneName} baseline says crashOnly but runner did not classify as crash-only`);
  }
}

export function runPinnedGate(testFileUrl, slug) {
  const here = dirname(fileURLToPath(testFileUrl));
  const selection = readJson(resolve(here, `${slug}.selection.json`));
  const baseline = readJson(resolve(here, `${slug}.baseline.json`));
  const oracle = readJson(resolve(here, `${slug}.chrome.json`));
  if (selection.url !== baseline.url || selection.url !== oracle.url) {
    throw new Error(`url mismatch between .selection / .baseline / .chrome for ${slug}`);
  }
  if (selection.wptRevision !== baseline.wptRevision || selection.wptRevision !== oracle.wptRevision) {
    throw new Error(`wptRevision mismatch for ${slug}`);
  }
  const resourcesRoot = resolve(here, 'wpt-resources');
  test(`wpt(batch-15): ${slug} — resource closure`, () => {
    verifyClosure(selection, resourcesRoot);
  });
  const selectionPath = resolve(here, `${slug}.selection.json`);
  test(`wpt(batch-15): ${slug} — baseline drift`, async (t) => {
    for (const laneName of Object.keys(baseline.lanes)) {
      await t.test(laneName, () => checkBaselineLane(laneName, baseline.lanes[laneName]));
    }
  });
  test(`wpt(batch-15): ${slug} — PASS lanes match the live runner`, async (t) => {
    for (const laneName of Object.keys(baseline.lanes)) {
      await t.test(laneName, async () => {
        await runLaneAndCheck(slug, selectionPath, laneName, baseline.lanes[laneName]);
      });
    }
  });
  test(`wpt(batch-15): ${slug} — chrome-158 oracle contract`, () => {
    const baselineStatuses = new Set(Object.values(baseline.lanes).map((l) => l.status));
    if (oracle.captured === false) {
      assert.deepEqual([...baselineStatuses], ['UNSUPPORTED'],
        `oracle for ${slug} is deferred but baseline has non-UNSUPPORTED lanes; capture Chrome 158 first`);
      return;
    }
    const combined = readJson(resolve(here, `dom-wpt-batch-15.chrome158.json`));
    const perUrl = combined.perUrl?.[slug];
    assert.ok(perUrl, `combined chrome-158 control missing perUrl.${slug}`);
    assert.equal(perUrl.url, oracle.url);
    assert.equal(perUrl.status, oracle.status);
    assert.equal(combined.chrome.executableSha256, oracle.executableSha256);
    assert.equal(combined.wptRevision, oracle.wptRevision);
    assert.equal(combined.chrome.version, oracle.chromeVersion);
  });
}
