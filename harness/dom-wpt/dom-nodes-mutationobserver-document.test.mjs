// Auto-generated for turbo-dom WPT batch 16 (dom-nodes-mutationobserver-document).
// Checks the sealed baseline JSON matches the Chrome 158 shared control: PASS stays PASS,
// any drift fails the gate. Updating the baseline must happen in the same commit as any
// code change that moves a lane out of UNSUPPORTED.
import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import { runPerUrlSelection } from "./per-url-runner.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const slug = "dom-nodes-mutationobserver-document";
const url = "/dom/nodes/MutationObserver-document.html";

const selection = JSON.parse(
	await readFile(join(here, `${slug}.selection.json`), "utf8"),
);
const baseline = JSON.parse(
	await readFile(join(here, `${slug}.baseline.json`), "utf8"),
);
const chrome = JSON.parse(
	await readFile(join(here, `${slug}.chrome.json`), "utf8"),
);
const combined = JSON.parse(
	await readFile(join(here, `dom-wpt-batch-16.chrome158.json`), "utf8"),
);

test(`[dom-wpt batch 16] ${slug} selection + Chrome 158 agree`, () => {
	assert.equal(selection.url, url);
	assert.equal(baseline.url, url);
	assert.equal(chrome.url, url);
	assert.equal(
		selection.wptRevision,
		"e4262470e942d456c363f674c6b5eec749845aca",
	);
	assert.equal(chrome.chrome.version, "158.0.8127.88");
	const obs = combined.observations[url];
	assert.ok(obs, "observation present in combined Chrome control");
	assert.deepEqual(obs, chrome.observation);
	assert.equal(baseline.chromeOracleVerdict, chrome.verdict);
	assert.equal(baseline.xfailInOracle, chrome.xfailInOracle);
});

test(`[dom-wpt batch 16] ${slug} host-gap baseline is sealed (no lane silently improved)`, () => {
	const lanes = Object.values(baseline.lanes);
	assert.ok(lanes.length >= 4, "at least four lanes");
	for (const lane of lanes) {
		assert.equal(
			lane.verdict,
			"UNSUPPORTED",
			`a lane changed verdict without a baseline update: ${JSON.stringify(lane)}`,
		);
	}
});

// turbo-dom-browser-env drives this test end-to-end (parser-driven
// MutationObserver dispatch simulation in the parity_probe async probe). The
// rust lanes have no entry in baseline.lanes (that section is npm-only —
// `native-*` / `wasm-*`), so they live under `rustBrowserEnvLanes` and we
// gate them live here.
test(`[dom-wpt batch 16] ${slug} rust/browser-env lanes match the live runner`, async (t) => {
	const rustLanes = baseline.rustBrowserEnvLanes;
	assert.ok(rustLanes, "baseline.rustBrowserEnvLanes must be present");
	for (const laneId of Object.keys(rustLanes)) {
		await t.test(laneId, async () => {
			const expected = rustLanes[laneId];
			if (String(expected.status).toUpperCase() !== "PASS") return;
			const result = await runPerUrlSelection(
				join(here, `${slug}.selection.json`),
				{ lane: laneId },
			);
			assert.equal(
				result.status,
				"PASS",
				`rust lane ${laneId} expected PASS but runner returned ${result.status}: ${result.reason ?? JSON.stringify(result.subtests?.slice(0, 2))}`,
			);
			if (Array.isArray(expected.expectedSubtests)) {
				const got = result.subtests.map((s) => s.name).sort();
				const want = expected.expectedSubtests.slice().sort();
				assert.deepEqual(
					got,
					want,
					`subtest names drift: got ${JSON.stringify(got)}`,
				);
				for (const s of result.subtests) {
					assert.equal(
						s.status,
						0,
						`subtest ${s.name} not PASS: ${s.message}`,
					);
				}
			}
		});
	}
});
