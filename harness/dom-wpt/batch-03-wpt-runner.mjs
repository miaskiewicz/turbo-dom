// Shared runner for the WPT v0.8.12 expansion wave 1, batch 3 per-URL tests
// (`dom-nodes-movebefore-*.test.mjs`): each test file hands this module its
// slug, selection and baseline, and this module runs one URL across the four
// lanes (native|wasm × spec|chrome-158) and asserts every lane matches the
// committed baseline.
//
// Baseline semantics (per the batch-3 handover brief):
//   - Per-lane status is baselined as the per-run truth of this harness.
//   - PASS stays PASS: any lane subtest that is PASS in the baseline but fails
//     the current run fails this gate — drift is a regression.
//   - Any lane subtest that improves from non-PASS to PASS also fails the
//     gate: the baseline must be refreshed in the same commit so the
//     improvement is recorded, not silently absorbed.
//   - FAIL stays FAIL: we never relabel a real product deviation as
//     UNSUPPORTED just because the subtest text would be happier that way.
//
// The runner uses `vm.runInContext` to execute each test under a separate
// `TURBO_DOM_PARSER` process (forked by this file via `node --test`'s
// per-file invocation: each `*.test.mjs` runs in its own process, and inside
// that process we fork further `node` children for the four lanes so the
// parser binding is never swapped mid-process). Each child writes its result
// to a scratch file this runner reads.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "../..");
const laneRunner = join(here, "batch-03-wpt-lane.mjs");

const LANE_SPECS = [
	["native-spec", "native", "spec"],
	["native-chrome-158", "native", "chrome-158"],
	["wasm-spec", "wasm", "spec"],
	["wasm-chrome-158", "wasm", "chrome-158"],
];

function runOneLane(parserMode, conformance, url) {
	const dir = mkdtempSync(join(tmpdir(), "wpt-b3-lane-"));
	const out = join(dir, "lane.json");
	const result = spawnSync(
		process.execPath,
		[laneRunner, "--url", url, "--conformance", conformance, "--out", out],
		{
			env: { ...process.env, TURBO_DOM_PARSER: parserMode },
			encoding: "utf8",
			cwd: repo,
			timeout: 60000,
		},
	);
	if (result.status !== 0) {
		throw new Error(
			`lane ${parserMode}/${conformance} for ${url} failed: ${result.stderr || result.stdout}`,
		);
	}
	return JSON.parse(readFileSync(out, "utf8"));
}

function subtestKey(sub) {
	return `${sub.status}\t${sub.name}`;
}

function baselineLaneDiff(laneName, actual, baseline) {
	const actualKeys = new Set(actual.subtests.map(subtestKey));
	const baselineKeys = new Set(baseline.subtests.map(subtestKey));
	const added = [...actualKeys].filter((k) => !baselineKeys.has(k));
	const removed = [...baselineKeys].filter((k) => !actualKeys.has(k));
	// Overall-status drift is a regression too.
	const overallDrift =
		actual.overall.status !== baseline.overall.status ? [
			`overall: baseline=${baseline.overall.status}, actual=${actual.overall.status}`,
		] : [];
	return { laneName, added, removed, overallDrift };
}

export async function runBatch3Case({ url, baseline, t }) {
	for (const [laneName, parserMode, conformance] of LANE_SPECS) {
		await t.test(`lane ${laneName}`, () => {
			const actual = runOneLane(parserMode, conformance, url);
			const laneBaseline = baseline.lanes[laneName];
			assert.ok(laneBaseline, `baseline missing lane ${laneName}`);
			assert.equal(actual.parserMode, parserMode, "parser mode mismatch");
			assert.equal(actual.conformance, conformance, "conformance mismatch");
			const diff = baselineLaneDiff(laneName, actual, laneBaseline);
			const drift = [
				...diff.added.map((k) => `NEW subtest row: ${k}`),
				...diff.removed.map((k) => `MISSING subtest row: ${k}`),
				...diff.overallDrift,
			];
			assert.deepEqual(drift, [], drift.join("\n"));
		});
	}
}
