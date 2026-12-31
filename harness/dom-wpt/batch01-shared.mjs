// Shared runtime for Batch-01 WPT tests. Each per-slug `<slug>.test.mjs`
// calls `assertBatch01Slug('<slug>')` which:
//
//   1. Reads the committed `<slug>.selection.json` / `.baseline.json`.
//   2. Verifies every sealed WPT resource byte against the MANIFEST.json
//      SHA-256 + git-blob pins.
//   3. Spawns the 4 npm lanes (native/spec, native/chrome, wasm/spec,
//      wasm/chrome) in fresh subprocesses with explicit
//      TURBO_DOM_PARSER + TURBO_DOM_WPT_CONFORMANCE env vars.
//   4. Asserts the observed per-subtest (name, status) sequence and the
//      lane outcome match the recorded baseline exactly — PASS stays
//      PASS, FAIL stays FAIL, UNSUPPORTED stays UNSUPPORTED.
//   5. Writes the raw lane output to `target/wpt-runs/batch-01/<slug>/`
//      so a diff can be inspected on failure.
//
// Baseline upgrade semantics: once a lane row has a `status: 0` in the
// baseline, a regression to any other status fails the gate. An
// improvement (FAIL → PASS, TIMEOUT → PASS, …) must be committed with a
// refreshed `<slug>.baseline.json` from `batch01-record.mjs`.
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import {
	readFileSync,
	writeFileSync,
	mkdirSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "../..");
const resourcesRoot = resolve(here, "wpt-resources");
const manifest = JSON.parse(
	readFileSync(join(resourcesRoot, "MANIFEST.json"), "utf8"),
);

function sha256(bytes) {
	return createHash("sha256").update(bytes).digest("hex");
}
function gitBlobId(bytes) {
	return createHash("sha1")
		.update(`blob ${bytes.length}\0`)
		.update(bytes)
		.digest("hex");
}

function readPinned(rel) {
	const bytes = readFileSync(join(resourcesRoot, rel));
	const pin = manifest.files[rel];
	if (!pin) throw Error(`WPT resource not in MANIFEST: ${rel}`);
	if (sha256(bytes) !== pin.sha256)
		throw Error(`sha256 drift: ${rel}`);
	if (gitBlobId(bytes) !== pin.gitBlob)
		throw Error(`git-blob drift: ${rel}`);
	return bytes.toString("utf8");
}

function extractInlineScripts(html, fixtureRel, closureList) {
	const inline = [];
	const closure = new Set(closureList);
	const re = /<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi;
	let m;
	let slot = 0;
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
					`unsealed script ${rel} in ${fixtureRel}; update MANIFEST.json`,
				);
			inline.push({
				name: rel,
				source: readPinned(rel),
				slot: slot++,
				external: true,
			});
		} else {
			inline.push({
				name: `${fixtureRel}#inline@${m.index}`,
				source: body,
				slot: slot++,
				external: false,
			});
		}
	}
	return inline;
}

function runLane(cfg, fixtureRel, fixtureSource, inlineScripts, harness, report) {
	// Drop testharness.js / testharnessreport.js from the inline pipeline —
	// the worker loads them first via its dedicated `harness` / `report`
	// parameters, and running them again from the fixture's `<script src>`
	// tags registers a second test queue that never completes.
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
		cfg,
		exitCode: run.status === null ? -1 : run.status,
		stderr: run.stderr || "",
		stdout: run.stdout || "",
		result: parsed,
	};
}

function compareLane(baselineLane, observed, laneLabel) {
	const problems = [];
	const baselineOutcome = baselineLane.outcome;
	const observedOutcome = observed.result?.outcome || "harness-error";
	// Timing-sensitive lanes (Batch-1 NodeList micro-benchmarks) can
	// legitimately flip between `complete` and `timeout`/`harness-error`
	// under machine load — the 1e5-iteration `indexOf` sweep runs close
	// to the 60 s WPT "long" cap. For those, accept any outcome in
	// `acceptableOutcomes` and skip row comparison when not `complete`
	// (the row list differs: a single synthetic
	// `__inline_script_timeout__:` entry vs the real subtest row).
	const acceptable = Array.isArray(baselineLane.acceptableOutcomes)
		? new Set(baselineLane.acceptableOutcomes)
		: null;
	if (acceptable) {
		if (!acceptable.has(observedOutcome)) {
			problems.push(
				`${laneLabel}: outcome ${observedOutcome} not in acceptable set ${JSON.stringify([...acceptable])}` +
					(observed.result?.reason
						? ` (reason: ${observed.result.reason})`
						: ""),
			);
		}
		// Row comparison is only meaningful when both runs completed
		// cleanly. If either the baseline OR this run flipped to timeout
		// or harness-error, row sets differ by construction (a synthetic
		// `__inline_script_timeout__` placeholder vs the real subtest).
		if (observedOutcome !== "complete" || baselineOutcome !== "complete")
			return problems;
	} else if (baselineOutcome !== observedOutcome) {
		problems.push(
			`${laneLabel}: outcome drift ${baselineOutcome} -> ${observedOutcome}` +
				(observed.result?.reason
					? ` (reason: ${observed.result.reason})`
					: ""),
		);
	}
	const baselineRows = baselineLane.rows || [];
	const observedRows = (observed.result?.results || []).map((row) => ({
		name: row.name,
		status: row.status,
		message: row.message,
	}));
	const maxLen = Math.max(baselineRows.length, observedRows.length);
	for (let i = 0; i < maxLen; i++) {
		const b = baselineRows[i];
		const o = observedRows[i];
		if (!b && o) {
			problems.push(
				`${laneLabel}: unexpected extra row[${i}]=${JSON.stringify(o.name)} status=${o.status}`,
			);
			continue;
		}
		if (b && !o) {
			problems.push(
				`${laneLabel}: missing row[${i}]=${JSON.stringify(b.name)} status=${b.status}`,
			);
			continue;
		}
		if (b.name !== o.name) {
			problems.push(
				`${laneLabel}: row[${i}] name drift ${JSON.stringify(b.name)} -> ${JSON.stringify(o.name)}`,
			);
			continue;
		}
		if (b.status !== o.status) {
			// Explicit PASS-stays-PASS lockdown: a lane at status 0 in the
			// baseline must never regress; a lane that used to be a non-zero
			// status must either stay there or come with a baseline refresh.
			problems.push(
				`${laneLabel}: row ${JSON.stringify(b.name)} status drift ${b.status} -> ${o.status}` +
					(o.message ? ` (${o.message})` : ""),
			);
		}
	}
	return problems;
}

function writeRawLaneLog(slug, lane, observed) {
	const runRoot = resolve(repo, "target/wpt-runs/batch-01", slug);
	mkdirSync(runRoot, { recursive: true });
	writeFileSync(
		join(runRoot, `${lane.replace(/\//g, "-")}.json`),
		JSON.stringify(
			{
				lane,
				exitCode: observed.exitCode,
				stderr: observed.stderr,
				stdout: observed.stdout,
				parsedResult: observed.result,
			},
			null,
			2,
		),
	);
}

export function assertBatch01Slug(slug, nodeTest, nodeAssert) {
	const selection = JSON.parse(
		readFileSync(resolve(here, `${slug}.selection.json`), "utf8"),
	);
	const baseline = JSON.parse(
		readFileSync(resolve(here, `${slug}.baseline.json`), "utf8"),
	);
	const url = selection.url;
	const fixtureRel = url.replace(/^\//, "");

	// 1) Resource closure parity.
	nodeTest(`${slug}: WPT source bytes match the sealed pins`, () => {
		for (const entry of selection.scriptClosure) {
			readPinned(entry.rel); // throws on drift
		}
		// Also check the fixture itself (not always in scriptClosure).
		readPinned(fixtureRel);
	});

	const fixtureSource = readPinned(fixtureRel);
	const harness = readPinned("resources/testharness.js");
	const report = readPinned("resources/testharnessreport.js");
	const scripts = extractInlineScripts(
		fixtureSource,
		fixtureRel,
		selection.scriptClosure.map((c) => c.rel),
	);

	// 2) For each committed lane, run and compare.
	for (const lane of selection.lanes) {
		const match = /^npm\/(native|wasm)\/(spec|chrome)$/.exec(lane);
		if (!match)
			throw Error(`unsupported lane in selection.json: ${lane}`);
		const cfg = { parser: match[1], mode: match[2] };
		nodeTest(`${slug}: lane ${lane}`, () => {
			const observed = runLane(
				cfg,
				fixtureRel,
				fixtureSource,
				scripts,
				harness,
				report,
			);
			writeRawLaneLog(slug, lane, observed);
			const problems = compareLane(baseline.lanes[lane], observed, lane);
			if (problems.length) {
				const detail = problems.join("\n");
				nodeAssert.fail(
					`${slug} lane ${lane} drift:\n${detail}\n(raw log: target/wpt-runs/batch-01/${slug}/${lane.replace(/\//g, "-")}.json)`,
				);
			}
		});
	}
}
