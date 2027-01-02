// Auto-generated for turbo-dom WPT batch 28 (dom-events-non-cancelable-when-passive-non-passive-touchmove-event-listener-on-document).
// Checks the sealed baseline JSON matches the Chrome 158 shared control: a
// baseline that moves off UNSUPPORTED without a matching baseline + oracle
// update fails the gate. The Chrome 158 oracle for this URL fails because
// the WPT test needs wptrunner's testdriver-vendor.js to synthesize
// wheel/touch input (test_driver is not defined under the probe's static
// server); this is recorded as xfailInOracle=true.
import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const slug = "dom-events-non-cancelable-when-passive-non-passive-touchmove-event-listener-on-document";
const url = "/dom/events/non-cancelable-when-passive/non-passive-touchmove-event-listener-on-document.html";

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
	await readFile(join(here, `dom-wpt-batch-28.chrome158.json`), "utf8"),
);

test(`[dom-wpt batch 28] ${slug} selection + Chrome 158 agree`, () => {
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

test(`[dom-wpt batch 28] ${slug} host-gap baseline is sealed (no lane silently improved)`, () => {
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
