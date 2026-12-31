// Auto-generated for turbo-dom WPT batch 16 (dom-traversal-treewalker-realm).
// Checks the sealed baseline JSON matches the Chrome 158 shared control: PASS stays PASS,
// any drift fails the gate. Updating the baseline must happen in the same commit as any
// code change that moves a lane out of UNSUPPORTED.
import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const slug = "dom-traversal-treewalker-realm";
const url = "/dom/traversal/TreeWalker-realm.html";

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
	// Original batch-16 contract: the four npm lanes (native|wasm x
	// spec|chrome158) remain UNSUPPORTED. rust/browser-env/* lanes were
	// added in a later slice (schema-fill) and are allowed to carry a
	// verified PASS; they go through the rustLanes top-level block
	// enforcement below and the matrix test's own drift accounting.
	const npmLaneKeys = ["native-spec", "native-chrome158", "wasm-spec", "wasm-chrome158"];
	for (const key of npmLaneKeys) {
		const lane = baseline.lanes[key];
		assert.ok(lane, `baseline must carry ${key}`);
		assert.equal(
			lane.verdict,
			"UNSUPPORTED",
			`a lane changed verdict without a baseline update: ${JSON.stringify(lane)}`,
		);
	}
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
const __rl_slug = "dom-traversal-treewalker-realm";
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
