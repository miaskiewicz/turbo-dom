// Shared gate for the per-URL batch-27 WPT-conformance tests under
// harness/dom-wpt/dom-events-non-cancelable-when-passive-*.test.mjs.
//
// Batch 27 pins 8 wheel/mousewheel non-cancelable-when-passive URLs from
// dom/events/non-cancelable-when-passive/. Every test calls
// `test_driver.Actions().scroll(...).send()` to synthesize a trusted wheel
// gesture; that path needs the WPT testdriver.js + WebDriver binding, which
// this batch's static server does not provision. All four runtime lanes
// (native-spec, native-chrome158, wasm-spec, wasm-chrome158) therefore land
// as UNSUPPORTED on host-gap/no-testdriver-wheel-event, and the Chrome 158
// oracle is pinned as UNSUPPORTED_PENDING_WPTSERVE with `captured: false`.
//
// For each URL the three sibling pinned docs
//   <slug>.selection.json  — URL identity + pinned source + resource closure
//   <slug>.baseline.json   — per-lane expected outcome (4 UNSUPPORTED lanes)
//   <slug>.chrome.json     — Chrome 158 oracle capture (deferred)
// are loaded and checked:
//   * resource closure: every pinned resource exists under wpt-resources/
//     and its git blob + sha256 match
//   * baseline-drift: every lane's status is the one pinned in baseline.json
//     (UNSUPPORTED today; a lane that moves out of UNSUPPORTED must land
//     together with the baseline update + per-lane adapter)
//   * oracle contract: `captured: false` is valid only while every baseline
//     lane is UNSUPPORTED; once any lane moves out of UNSUPPORTED the
//     oracle must be captured and this gate will fail loudly.

import { createHash } from "node:crypto";
import { readFileSync, existsSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import assert from "node:assert/strict";

function readJson(path) {
	return JSON.parse(readFileSync(path, "utf8"));
}

function verifyClosure(selection, resourcesRoot) {
	for (const r of selection.resources) {
		const p = join(resourcesRoot, r.path);
		if (!existsSync(p)) throw new Error(`missing pinned resource: ${r.path}`);
		const bytes = readFileSync(p);
		const sha1 = createHash("sha1");
		sha1.update(`blob ${bytes.length}\0`);
		sha1.update(bytes);
		const gb = sha1.digest("hex");
		if (gb !== r.gitBlob)
			throw new Error(`gitBlob drift on ${r.path}: ${gb} != ${r.gitBlob}`);
		if (r.sha256) {
			const sha = createHash("sha256").update(bytes).digest("hex");
			if (sha !== r.sha256)
				throw new Error(`sha256 drift on ${r.path}: ${sha} != ${r.sha256}`);
		}
	}
}

function checkBaselineLane(laneName, laneBaseline) {
	assert.ok(laneBaseline, `missing baseline for lane ${laneName}`);
	const { status } = laneBaseline;
	if (status === "UNSUPPORTED") {
		assert.equal(status, "UNSUPPORTED");
		assert.ok(
			laneBaseline.reason?.length > 0,
			`UNSUPPORTED lane ${laneName} must carry a reason`,
		);
		assert.ok(
			typeof laneBaseline.hostGap === "string" &&
				laneBaseline.hostGap.length > 0,
			`UNSUPPORTED lane ${laneName} must carry a hostGap`,
		);
		assert.deepEqual(
			laneBaseline.subtests,
			[],
			`UNSUPPORTED lane ${laneName} must pin no subtests`,
		);
		return;
	}
	// PASS / FAIL stays as pinned until a baseline + fix land together; the
	// real per-lane adapter attaches here (none needed while every baseline
	// row is UNSUPPORTED). Keep this branch loud until an adapter exists.
	throw new Error(
		`lane ${laneName} baseline status ${status} has no runner yet; add one in batch-27-runner.mjs before setting this baseline`,
	);
}

export function runPinnedGate(testFileUrl, slug) {
	const here = dirname(fileURLToPath(testFileUrl));
	const selection = readJson(resolve(here, `${slug}.selection.json`));
	const baseline = readJson(resolve(here, `${slug}.baseline.json`));
	const oracle = readJson(resolve(here, `${slug}.chrome.json`));
	if (selection.url !== baseline.url || selection.url !== oracle.url) {
		throw new Error(
			`url mismatch between .selection / .baseline / .chrome for ${slug}`,
		);
	}
	if (
		selection.wptRevision !== baseline.wptRevision ||
		selection.wptRevision !== oracle.wptRevision
	) {
		throw new Error(`wptRevision mismatch for ${slug}`);
	}
	const resourcesRoot = resolve(here, "wpt-resources");
	test(`wpt(batch-27): ${slug} — resource closure`, () => {
		verifyClosure(selection, resourcesRoot);
	});
	test(`wpt(batch-27): ${slug} — baseline drift`, async (t) => {
		const laneNames = Object.keys(baseline.lanes);
		assert.equal(laneNames.length, 4, "batch-27 pins four runtime lanes");
		assert.deepEqual(
			laneNames.sort(),
			["native-chrome158", "native-spec", "wasm-chrome158", "wasm-spec"],
			"batch-27 lane set is fixed",
		);
		for (const laneName of laneNames) {
			await t.test(laneName, () =>
				checkBaselineLane(laneName, baseline.lanes[laneName]),
			);
		}
	});
	test(`wpt(batch-27): ${slug} — chrome-158 oracle contract`, () => {
		const baselineStatuses = new Set(
			Object.values(baseline.lanes).map((l) => l.status),
		);
		if (oracle.captured === false) {
			assert.deepEqual(
				[...baselineStatuses],
				["UNSUPPORTED"],
				`oracle for ${slug} is deferred but baseline has non-UNSUPPORTED lanes; capture Chrome 158 first`,
			);
			assert.equal(
				oracle.status,
				"UNSUPPORTED_PENDING_WPTSERVE",
				"deferred oracle must record UNSUPPORTED_PENDING_WPTSERVE until wptserve lands",
			);
			assert.ok(
				typeof oracle.note === "string" && oracle.note.length > 0,
				"deferred oracle must carry an explanatory note",
			);
			assert.equal(baseline.chromeOracleStatus, oracle.status);
			return;
		}
		// When captured, the Chrome 158 shared control must carry the same
		// per-slug observation the per-URL file pins.
		const combined = readJson(
			resolve(here, `dom-wpt-batch-27.chrome158.json`),
		);
		const perUrl = combined.perUrl?.[slug];
		assert.ok(perUrl, `combined chrome-158 control missing perUrl.${slug}`);
		assert.equal(perUrl.url, oracle.url);
		assert.equal(perUrl.status, oracle.status);
		assert.equal(combined.chrome.executableSha256, oracle.executableSha256);
		assert.equal(combined.wptRevision, oracle.wptRevision);
		assert.equal(combined.chrome.version, oracle.chromeVersion);
	});
}
