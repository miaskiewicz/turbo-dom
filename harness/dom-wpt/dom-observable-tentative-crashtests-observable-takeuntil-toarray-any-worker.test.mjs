// Batch 35 WPT Worker-lane gate for /dom/observable/tentative/crashtests/observable-takeUntil-toArray.any.worker.html
//
// URL:  /dom/observable/tentative/crashtests/observable-takeUntil-toArray.any.worker.html
// Slug: dom-observable-tentative-crashtests-observable-takeuntil-toarray-any-worker
//
// Gates:
//   * dom-observable-tentative-crashtests-observable-takeuntil-toarray-any-worker.selection.json pins the right URL,
//     source blob, and sha256 against wpt-resources/dom/observable/tentative/crashtests/observable-takeUntil-toArray.any.js;
//   * dom-observable-tentative-crashtests-observable-takeuntil-toarray-any-worker.baseline.json carries all 8 lanes
//     with non-empty reasons;
//   * dom-observable-tentative-crashtests-observable-takeuntil-toarray-any-worker.chrome.json records the Chrome 158
//     oracle (captured via scripts/dom-wpt-worker-batch-35-chrome-control.mjs);
//   * the Worker lane actually runs: harness/dom-wpt/worker-lane.mjs
//     executes the pinned .any.js body inside a Node worker_threads Worker,
//     and the observed subtest array matches the baseline row-for-row.

import { readFileSync, existsSync } from "node:fs";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";
import assert from "node:assert/strict";
import { runWorkerLaneFromResource } from "./worker-lane.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const SLUG =
	"dom-observable-tentative-crashtests-observable-takeuntil-toarray-any-worker";
const URL_ =
	"/dom/observable/tentative/crashtests/observable-takeUntil-toArray.any.worker.html";
const EXPECTED_LANES = [
	"node/worker-threads",
	"npm/native/spec",
	"npm/native/chrome-158",
	"npm/wasm/spec",
	"npm/wasm/chrome-158",
	"rust/browser-env/Spec",
	"rust/browser-env/Chrome158",
	"chrome-158-oracle",
];

const read = (name) =>
	JSON.parse(readFileSync(join(HERE, `${SLUG}.${name}`), "utf8"));
const blobOf = (p) =>
	execFileSync("git", ["hash-object", p], { encoding: "utf8" }).trim();
const sha256Of = (p) => {
	const h = createHash("sha256");
	h.update(readFileSync(p));
	return h.digest("hex");
};

test(`${SLUG} selection.json pins URL + source bytes`, () => {
	const sel = read("selection.json");
	assert.equal(sel.url, URL_);
	assert.equal(sel.wptRevision, "e4262470e942d456c363f674c6b5eec749845aca");
	assert.equal(sel.primaryLane, "node/worker-threads");
	const src = join(HERE, "wpt-resources", sel.sourcePath);
	assert.ok(existsSync(src), `${sel.sourcePath} missing under wpt-resources/`);
	assert.equal(blobOf(src), sel.sourceGitBlob);
	assert.equal(sha256Of(src), sel.sourceSha256);
	for (const r of sel.resources) {
		const p = join(HERE, r.resource);
		assert.ok(existsSync(p), `resource ${r.resource} missing`);
		if (r.gitBlob)
			assert.equal(blobOf(p), r.gitBlob, `gitBlob drift on ${r.resource}`);
		if (r.sha256)
			assert.equal(sha256Of(p), r.sha256, `sha256 drift on ${r.resource}`);
	}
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

test(`${SLUG} Worker-lane shim executes and matches baseline`, async () => {
	const base = read("baseline.json");
	const laneBase = base.lanes["node/worker-threads"];
	const result = await runWorkerLaneFromResource(
		base.lanes["node/worker-threads"].runner
			? "dom/observable/tentative/crashtests/observable-takeUntil-toArray.any.js"
			: "dom/observable/tentative/crashtests/observable-takeUntil-toArray.any.js",
		{ timeoutMs: 15000 },
	);
	assert.equal(
		result.status,
		"OK",
		`shim returned ${result.status}: ${result.reason ?? ""}`,
	);
	assert.equal(result.subtests.length, laneBase.subtests.length);
	for (let i = 0; i < laneBase.subtests.length; i++) {
		const expected = laneBase.subtests[i];
		const actual = result.subtests[i];
		assert.equal(actual.name, expected.name, `subtest ${i} name drift`);
		assert.equal(
			actual.status,
			expected.status,
			`subtest ${i} status drift (message=${actual.message ?? ""})`,
		);
	}
});
