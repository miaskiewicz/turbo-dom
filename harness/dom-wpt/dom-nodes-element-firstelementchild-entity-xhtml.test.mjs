// Auto-generated for turbo-dom WPT batch 6 (dom-nodes-element-firstelementchild-entity-xhtml).
// Checks the sealed baseline JSON matches the Chrome 158 shared control: PASS stays PASS,
// any drift fails the gate. Updating the baseline must happen in the same commit as any
// code change that moves a lane out of UNSUPPORTED.
import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const slug = "dom-nodes-element-firstelementchild-entity-xhtml";
const url = "/dom/nodes/Element-firstElementChild-entity-xhtml.xhtml";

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
	await readFile(join(here, `dom-wpt-batch-06.chrome158.json`), "utf8"),
);

test(`[dom-wpt batch 6] ${slug} selection + Chrome 158 agree`, () => {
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

test(`[dom-wpt batch 6] ${slug} baseline matches the promoted lane shape`, () => {
	// Shape locked after the dom-wpt batch-6 XML-ingress flip: native-* lanes run
	// through createXmlEnvironment() and should match the Chrome oracle; wasm-*
	// lanes stay UNSUPPORTED (no npm/wasm/* runner lane yet) behind a harness-side
	// host gap. A silent drift either way fails this gate.
	const entries = Object.entries(baseline.lanes);
	assert.equal(entries.length, 4, "four lanes");
	for (const [key, lane] of entries) {
		if (key === "native-spec" || key === "native-chrome158") {
			assert.equal(
				lane.verdict,
				"PASS",
				`native-* lane regressed from PASS: ${key} -> ${JSON.stringify(lane)}`,
			);
		} else if (key === "wasm-spec" || key === "wasm-chrome158") {
			assert.equal(
				lane.verdict,
				"UNSUPPORTED",
				`wasm-* lane changed verdict without a baseline update: ${key} -> ${JSON.stringify(lane)}`,
			);
			assert.equal(lane.hostGap, "host-gap/no-wpt-lane-runner");
		} else {
			assert.fail(`unexpected lane key ${key}`);
		}
	}
});
