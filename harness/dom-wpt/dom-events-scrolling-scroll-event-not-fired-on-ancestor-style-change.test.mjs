// Auto-generated for turbo-dom WPT batch 31 (dom-events-scrolling-scroll-event-not-fired-on-ancestor-style-change).
// Checks the sealed baseline JSON matches the Chrome 158 shared control: any drift fails the gate.
// Updating the baseline must happen in the same commit as any code change that moves a lane
// out of UNSUPPORTED.
import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const slug =
	"dom-events-scrolling-scroll-event-not-fired-on-ancestor-style-change";
const url =
	"/dom/events/scrolling/scroll-event-not-fired-on-ancestor-style-change.html";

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
	await readFile(join(here, `dom-wpt-batch-31.chrome158.json`), "utf8"),
);

test(`[dom-wpt batch 31] ${slug} selection + Chrome 158 agree`, () => {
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

test(`[dom-wpt batch 31] ${slug} per-lane baseline is sealed (no lane silently drifted)`, () => {
	// rust-browser-env-* flipped UNSUPPORTED -> PASS in codex/0812-fix-
	// scroll-passive: the V8 host already exposes id-named-globals on
	// window (the fixture's `scroller.scrollTop` relies on it), and the
	// parity_probe scroll port handles the write + coalesced dispatch.
	// native-* / wasm-* stay UNSUPPORTED (npm runtime has no window
	// id-named-global binding).
	assert.equal(baseline.lanes["native-spec"].verdict, "UNSUPPORTED", "native-spec UNSUPPORTED");
	assert.equal(baseline.lanes["native-chrome158"].verdict, "UNSUPPORTED", "native-chrome158 UNSUPPORTED");
	assert.equal(baseline.lanes["rust-browser-env-spec"].verdict, "PASS", "rust-browser-env-spec PASS");
	assert.equal(baseline.lanes["rust-browser-env-chrome158"].verdict, "PASS", "rust-browser-env-chrome158 PASS");
	assert.equal(baseline.lanes["wasm-spec"].verdict, "UNSUPPORTED", "wasm-spec UNSUPPORTED");
	assert.equal(baseline.lanes["wasm-chrome158"].verdict, "UNSUPPORTED", "wasm-chrome158 UNSUPPORTED");
});
