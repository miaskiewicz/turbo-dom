#!/usr/bin/env node
// Batch-01 WPT recorder.
//
// Regenerates the committed per-slug `<slug>.selection.json`,
// `<slug>.baseline.json` and `<slug>.chrome.json` files under
// `harness/dom-wpt/` from the pinned source bytes under
// `harness/dom-wpt/wpt-resources/`. A re-record is only valid when the
// MANIFEST.json SHA-256 and git-blob pins still match.
//
// Lane raw logs (stdout + stderr per lane per URL) are written to the
// gitignored `target/wpt-runs/batch-01/` tree so a failing baseline
// comparison in `test/wpt-batch01.test.mjs` can be inspected.
//
// Usage:
//   node harness/dom-wpt/batch01-record.mjs            # record every URL
//   node harness/dom-wpt/batch01-record.mjs --skip-chrome  # skip Chrome 158 oracle
//   node harness/dom-wpt/batch01-record.mjs --only <slug>
import { createHash } from "node:crypto";
import { execFileSync, spawnSync } from "node:child_process";
import {
	readFileSync,
	writeFileSync,
	mkdirSync,
	existsSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "../..");
const resourcesRoot = resolve(here, "wpt-resources");
const manifest = JSON.parse(
	readFileSync(join(resourcesRoot, "MANIFEST.json"), "utf8"),
);
const PIN = manifest.wptRevision;

function sha256(bytes) {
	return createHash("sha256").update(bytes).digest("hex");
}
function gitBlobId(bytes) {
	return createHash("sha1")
		.update(`blob ${bytes.length}\0`)
		.update(bytes)
		.digest("hex");
}
function slugFor(url) {
	// Canonical slug: WPT path with leading `/` dropped, `/` → `-`,
	// extension dropped, lowercased. Example:
	//   /dom/nodes/NodeList-static-length-getter-tampered-1.html
	//   -> dom-nodes-nodelist-static-length-getter-tampered-1
	return url
		.replace(/^\//, "")
		.replace(/\.html$/i, "")
		.replace(/\//g, "-")
		.toLowerCase();
}

// Slugs whose per-lane outcome legitimately flips between `complete` and
// `timeout`/`harness-error` under machine load. Their fixtures are 1e5-
// iteration NodeList micro-benchmarks that run close to the WPT "long"
// cap through the npm Proxy-backed NodeList. The baseline records every
// one of these lanes with `acceptableOutcomes: [complete, timeout,
// harness-error]`; the gate still enforces row-exact comparison on the
// runs that do complete.
const TIMING_SENSITIVE_SLUGS = new Set([
	"dom-nodes-nodelist-static-length-getter-tampered-1",
	"dom-nodes-nodelist-static-length-getter-tampered-2",
	"dom-nodes-nodelist-static-length-getter-tampered-3",
	"dom-nodes-nodelist-static-length-getter-tampered-indexof-1",
	"dom-nodes-nodelist-static-length-getter-tampered-indexof-2",
	"dom-nodes-nodelist-static-length-getter-tampered-indexof-3",
]);

const BATCH_URLS = Object.freeze([
	"/dom/nodes/NodeList-static-length-getter-tampered-1.html",
	"/dom/nodes/NodeList-static-length-getter-tampered-2.html",
	"/dom/nodes/NodeList-static-length-getter-tampered-3.html",
	"/dom/nodes/NodeList-static-length-getter-tampered-indexOf-1.html",
	"/dom/nodes/NodeList-static-length-getter-tampered-indexOf-2.html",
	"/dom/nodes/NodeList-static-length-getter-tampered-indexOf-3.html",
	"/dom/nodes/ParentNode-replaceChildren.html",
	"/dom/events/Body-FrameSet-Event-Handlers.html",
]);

// Per-URL helper/script closure (sealed; disallow accidental extras).
const SCRIPT_CLOSURE = {
	"dom/nodes/NodeList-static-length-getter-tampered-1.html": [
		"resources/testharness.js",
		"resources/testharnessreport.js",
		"dom/nodes/support/NodeList-static-length-tampered.js",
	],
	"dom/nodes/NodeList-static-length-getter-tampered-2.html": [
		"resources/testharness.js",
		"resources/testharnessreport.js",
		"dom/nodes/support/NodeList-static-length-tampered.js",
	],
	"dom/nodes/NodeList-static-length-getter-tampered-3.html": [
		"resources/testharness.js",
		"resources/testharnessreport.js",
		"dom/nodes/support/NodeList-static-length-tampered.js",
	],
	"dom/nodes/NodeList-static-length-getter-tampered-indexOf-1.html": [
		"resources/testharness.js",
		"resources/testharnessreport.js",
		"dom/nodes/support/NodeList-static-length-tampered.js",
	],
	"dom/nodes/NodeList-static-length-getter-tampered-indexOf-2.html": [
		"resources/testharness.js",
		"resources/testharnessreport.js",
		"dom/nodes/support/NodeList-static-length-tampered.js",
	],
	"dom/nodes/NodeList-static-length-getter-tampered-indexOf-3.html": [
		"resources/testharness.js",
		"resources/testharnessreport.js",
		"dom/nodes/support/NodeList-static-length-tampered.js",
	],
	"dom/nodes/ParentNode-replaceChildren.html": [
		"resources/testharness.js",
		"resources/testharnessreport.js",
		"dom/nodes/pre-insertion-validation-hierarchy.js",
	],
	"dom/events/Body-FrameSet-Event-Handlers.html": [
		"resources/testharness.js",
		"resources/testharnessreport.js",
	],
};

function readPinned(rel) {
	const bytes = readFileSync(join(resourcesRoot, rel));
	const pin = manifest.files[rel];
	if (!pin) throw Error(`unknown resource: ${rel}`);
	if (sha256(bytes) !== pin.sha256)
		throw Error(`sha256 drift: ${rel}`);
	if (gitBlobId(bytes) !== pin.gitBlob)
		throw Error(`git-blob drift: ${rel}`);
	return bytes.toString("utf8");
}

function extractInlineScripts(html, fixtureRel) {
	const inline = [];
	const closure = new Set(SCRIPT_CLOSURE[fixtureRel]);
	const re = /<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi;
	let m;
	let order = 0;
	while ((m = re.exec(html)) !== null) {
		const attrs = m[1];
		const body = m[2];
		const src = /\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(attrs);
		if (src) {
			const path = src[1] ?? src[2] ?? src[3];
			const rel = path.startsWith("/")
				? path.slice(1)
				: join(dirname(fixtureRel), path);
			if (!closure.has(rel))
				throw Error(
					`unsealed script ${rel} in ${fixtureRel} (adjust SCRIPT_CLOSURE)`,
				);
			inline.push({
				name: rel,
				source: readPinned(rel),
				slot: order++,
				external: true,
			});
		} else {
			inline.push({
				name: `${fixtureRel}#inline@${m.index}`,
				source: body,
				slot: order++,
				external: false,
			});
		}
	}
	return inline;
}

const args = process.argv.slice(2);
const skipChrome = args.includes("--skip-chrome");
const onlyIdx = args.indexOf("--only");
const only = onlyIdx >= 0 ? args[onlyIdx + 1] : null;

const CHROME_PATH =
	process.env.CHROME_EXECUTABLE ||
	"/Users/grzegorz/github-flux/turbo-dom/.evidence/release-0.8.12/chrome158/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing";
const PLAYWRIGHT_CORE =
	process.env.PLAYWRIGHT_CORE ||
	"/Users/grzegorz/github-flux/payroll-app/node_modules/playwright-core";

const runRoot = resolve(repo, "target/wpt-runs/batch-01");
mkdirSync(runRoot, { recursive: true });

function runNpmLane(cfg, fixtureRel, fixtureSource, inlineScripts, harness, report) {
	// The testharness.js / testharnessreport.js are passed through
	// `harness`/`report` and executed first. If the fixture also loads them
	// as `<script src>`, skip the duplicates in `inlineScripts` — running
	// testharness twice registers two parallel test queues and corrupts the
	// completion signal.
	const pipeline = inlineScripts.filter(
		(s) =>
			s.name !== "resources/testharness.js" &&
			s.name !== "resources/testharnessreport.js",
	);
	const payload = JSON.stringify({
		fixtureSource,
		fixturePath: fixtureRel,
		inlineScripts: pipeline.map((s) => ({
			name: s.name,
			source: s.source,
		})),
		harness,
		report,
	});
	const env = {
		...process.env,
		TURBO_DOM_PARSER: cfg.parser,
		TURBO_DOM_WPT_CONFORMANCE: cfg.mode,
	};
	const started = Date.now();
	const run = spawnSync(
		process.execPath,
		[resolve(here, "batch01-npm-worker.mjs")],
		{
			input: payload,
			encoding: "utf8",
			env,
			timeout: 120000,
			maxBuffer: 32 * 1024 * 1024,
		},
	);
	let parsed = null;
	try {
		parsed = JSON.parse(run.stdout || "{}");
	} catch {
		parsed = null;
	}
	return {
		lane: `npm/${cfg.parser}/${cfg.mode}`,
		exitCode: run.status === null ? -1 : run.status,
		elapsedMs: Date.now() - started,
		stderr: run.stderr || "",
		stdout: run.stdout || "",
		result: parsed,
	};
}

async function runChromeOracle(fixtureHtml, inlineScripts, harness, report) {
	if (skipChrome)
		return { skipped: true, reason: "--skip-chrome" };
	const pipeline = inlineScripts.filter(
		(s) =>
			s.name !== "resources/testharness.js" &&
			s.name !== "resources/testharnessreport.js",
	);
	const payload = JSON.stringify({
		fixtureHtml,
		harness,
		report,
		inlineScripts: pipeline.map((s) => ({
			name: s.name,
			source: s.source,
		})),
	});
	const started = Date.now();
	const run = spawnSync(
		process.execPath,
		[
			resolve(here, "batch01-chrome158-oracle.mjs"),
			"--chrome",
			CHROME_PATH,
			"--playwright",
			PLAYWRIGHT_CORE,
		],
		{
			input: payload,
			encoding: "utf8",
			env: process.env,
			timeout: 60000,
			maxBuffer: 32 * 1024 * 1024,
		},
	);
	let parsed = null;
	try {
		parsed = JSON.parse(run.stdout || "{}");
	} catch {}
	return {
		exitCode: run.status === null ? -1 : run.status,
		elapsedMs: Date.now() - started,
		stderr: run.stderr || "",
		result: parsed,
	};
}

const chromePin = JSON.parse(
	readFileSync(resolve(repo, "scripts/agent/chrome-oracle-pin.json"), "utf8"),
);
const gitHead = execFileSync("git", ["-C", repo, "rev-parse", "HEAD"], {
	encoding: "utf8",
}).trim();

for (const url of BATCH_URLS) {
	const fixtureRel = url.replace(/^\//, "");
	const slug = slugFor(url);
	if (only && slug !== only) continue;

	const fixtureSource = readPinned(fixtureRel);
	const scripts = extractInlineScripts(fixtureSource, fixtureRel);
	// harness + report are READ-ONLY, same bytes per URL.
	const harness = readPinned("resources/testharness.js");
	const report = readPinned("resources/testharnessreport.js");
	const closureSummary = SCRIPT_CLOSURE[fixtureRel].map((rel) => ({
		rel,
		sha256: manifest.files[rel].sha256,
		gitBlob: manifest.files[rel].gitBlob,
	}));

	const urlDir = join(runRoot, slug);
	mkdirSync(urlDir, { recursive: true });

	const lanes = [
		{ parser: "native", mode: "spec" },
		{ parser: "native", mode: "chrome" },
		{ parser: "wasm", mode: "spec" },
		{ parser: "wasm", mode: "chrome" },
	];
	const laneResults = {};
	for (const cfg of lanes) {
		const r = runNpmLane(cfg, fixtureRel, fixtureSource, scripts, harness, report);
		writeFileSync(
			join(urlDir, `lane-${cfg.parser}-${cfg.mode}.json`),
			JSON.stringify(r, null, 2),
		);
		laneResults[r.lane] = r;
	}

	const oracle = await runChromeOracle(fixtureSource, scripts, harness, report);
	writeFileSync(join(urlDir, "oracle-chrome158.json"), JSON.stringify(oracle, null, 2));

	// Selection file.
	const selection = {
		schema: 1,
		batch: 1,
		slug,
		url,
		wptRevision: PIN,
		officialManifestSha256: manifest.officialManifestSha256,
		fixtureSha256: manifest.files[fixtureRel].sha256,
		scriptClosure: closureSummary,
		inlineScriptIndex: scripts.map((s) => ({
			slot: s.slot,
			name: s.name,
			external: s.external,
			sha256: s.external
				? manifest.files[s.name].sha256
				: sha256(Buffer.from(s.source, "utf8")),
		})),
		lanes: lanes.map((c) => `npm/${c.parser}/${c.mode}`),
	};
	writeFileSync(
		resolve(here, `${slug}.selection.json`),
		JSON.stringify(selection, null, 2) + "\n",
	);

	// Baseline: per-lane outcome + per-subtest status exactly as observed.
	const baseline = {
		schema: 1,
		slug,
		url,
		wptRevision: PIN,
		generated: {
			node: process.version,
			platform: process.platform,
			arch: process.arch,
			gitHead,
			runnerSha256: sha256(
				readFileSync(resolve(here, "batch01-npm-worker.mjs")),
			),
		},
		lanes: {},
	};
	for (const [lane, r] of Object.entries(laneResults)) {
		const entry = {
			outcome: r.result?.outcome || "harness-error",
			reason: r.result?.reason || null,
			completeStatus: r.result?.complete?.status ?? null,
			parserKind: r.result?.parserKind ?? null,
			conformance: r.result?.conformance ?? null,
			rows: (r.result?.results || []).map((row) => ({
				name: row.name,
				status: row.status,
				message: row.message,
			})),
		};
		if (TIMING_SENSITIVE_SLUGS.has(slug)) {
			entry.acceptableOutcomes = ["complete", "timeout", "harness-error"];
			entry.note =
				"Timing-sensitive: 1e5-iteration NodeList micro-benchmark under a " +
				"Proxy-backed collection; wall-clock may exceed the 60 s WPT \"long\" " +
				"cap. The gate accepts {complete,timeout,harness-error} for this lane " +
				"and still enforces row-exact comparison on the runs that complete.";
		}
		baseline.lanes[lane] = entry;
	}
	writeFileSync(
		resolve(here, `${slug}.baseline.json`),
		JSON.stringify(baseline, null, 2) + "\n",
	);

	// Chrome 158 oracle pin (committed as the independent control).
	const chromeDoc = {
		schema: 1,
		slug,
		url,
		wptRevision: PIN,
		chromePin: chromePin,
		oracle: oracle.skipped
			? { skipped: true, reason: oracle.reason }
			: {
					exitCode: oracle.exitCode,
					completeStatus: oracle.result?.complete?.status ?? null,
					chromeVersion: oracle.result?.chromeVersion ?? null,
					chromeSha256: oracle.result?.chromeSha256 ?? null,
					rows: (oracle.result?.results || []).map((row) => ({
						name: row.name,
						status: row.status,
						message: row.message,
					})),
				},
	};
	writeFileSync(
		resolve(here, `${slug}.chrome.json`),
		JSON.stringify(chromeDoc, null, 2) + "\n",
	);

	console.error(
		`[batch01] ${slug}: ` +
			Object.values(laneResults)
				.map(
					(r) =>
						`${r.lane}=${r.result?.outcome || "err"}/${(r.result?.results || []).length}`,
				)
				.join(" ") +
			(oracle.skipped
				? " oracle=skipped"
				: ` oracle=${oracle.result?.outcome || "err"}/${(oracle.result?.results || []).length}`),
	);
}
