// Pinned cohorts retain their own inventories and exact expected outcomes.
import { createHash } from "node:crypto";
import {
	readFileSync,
	writeFileSync,
	mkdtempSync,
	rmSync,
	existsSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";
import { spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import { parseArgs } from "node:util";
const here = dirname(fileURLToPath(import.meta.url));
const { values } = parseArgs({
	options: {
		wpt: { type: "string" },
		engine: { type: "string" },
		mode: { type: "string", default: "chrome" },
		parser: { type: "string", default: "native" },
		probe: { type: "string" },
		chrome: { type: "string" },
		playwright: { type: "string" },
		out: { type: "string" },
		suite: { type: "string", default: "selection-range" },
	},
});
if (
	!values.wpt ||
	!values.out ||
	!["npm", "browserEnv", "chrome"].includes(values.engine) ||
	!["chrome", "spec"].includes(values.mode) ||
	!["native", "wasm"].includes(values.parser) ||
	![
		"selection-range",
		"html-pi",
		"tokenlist",
		"xml-entities",
		"counter-math",
		"token-contains",
	].includes(values.suite)
)
	throw Error(
		"Pass --wpt, --engine npm|browserEnv|chrome, --mode chrome|spec and fresh --out",
	);
if (existsSync(values.out)) throw Error("Refusing to overwrite a report");
if (values.engine === "chrome" && values.mode !== "chrome")
	throw Error(
		"Chrome is the browser control, not the strict DOM implementation",
	);
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const manifest = JSON.parse(
	readFileSync(join(here, `suites/${values.suite}/resources.json`)),
);
const resources = {};
const loaded = {};
for (const [file, pin] of Object.entries(manifest.resources)) {
	const bytes = readFileSync(join(resolve(values.wpt), file));
	if (sha(bytes) !== pin.sha256) throw Error(`Changed WPT resource: ${file}`);
	const blob = createHash("sha1")
		.update(`blob ${bytes.length}\0`)
		.update(bytes)
		.digest("hex");
	if (blob !== pin.gitBlob) throw Error(`Changed WPT Git blob: ${file}`);
	loaded[file] = bytes.toString("utf8");
	resources[file] = pin.sha256;
}
const harness = loaded["resources/testharness.js"];
let browser;
if (values.engine === "chrome") {
	const pin = JSON.parse(
		readFileSync(join(here, "../../scripts/agent/chrome-oracle-pin.json")),
	);
	if (
		!values.chrome ||
		sha(readFileSync(values.chrome)) !== pin.executable_sha256
	)
		throw Error("Chrome executable does not match repository pin");
	const require = createRequire(import.meta.url);
	const { chromium } = require(resolve(values.playwright));
	browser = await chromium.launch({
		executablePath: resolve(values.chrome),
		headless: true,
	});
	if ((await browser.version()) !== pin.version) {
		await browser.close();
		throw Error("Chrome version mismatch");
	}
}
const probeHash =
	values.engine === "browserEnv" ? sha(readFileSync(values.probe)) : null;
const reports = [];
const dir = mkdtempSync(join(tmpdir(), "turbo-input-wpt-"));
try {
	for (const file of Object.keys(loaded).filter((file) =>
		file.endsWith(".html"),
	)) {
		const html = loaded[file];
		const scripts = [];
		for (const [, attrs, inline] of html.matchAll(
			/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi,
		)) {
			const source = /\bsrc=["']?([^\s"'>]+)/.exec(attrs)?.[1];
			if (source) {
				if (
					![
						"/resources/testharness.js",
						"/resources/testharnessreport.js",
					].includes(source)
				)
					throw Error("Unreviewed script resource");
			} else scripts.push(inline);
		}
		const body = html.replace(/<script\b[^>]*>[\s\S]*?<\/script\s*>/gi, "");
		const setupOptions =
			values.suite === "token-contains"
				? { explicit_done: true, output: false }
				: { explicit_done: true };
		const setup = `(0,eval)(${JSON.stringify(harness)});setup(${JSON.stringify(setupOptions)});globalThis.__wptRows=[];globalThis.__wptComplete=null;add_result_callback(t=>__wptRows.push({name:t.name,status:t.status,message:t.message}));add_completion_callback((_,s)=>__wptComplete={status:s.status,message:s.message});test(()=>assert_unreached("window css assertion proof"),"__window_css_failure_proof");`;
		const authored = `for(const script of ${JSON.stringify(scripts)})(0,eval)(script);dispatchEvent(new Event('load'));done();`;
		// These cases use synchronous DOM calls and promise microtasks, not elapsed timers.
		const program = `(async()=>{globalThis.__tasks=[];globalThis.setTimeout=(fn,delay)=>{if(!delay)__tasks.push(fn);return 1};globalThis.clearTimeout=()=>{};${setup}${authored}for(let i=0;i<1000&&!__wptComplete;i++){while(__tasks.length)__tasks.shift()();await Promise.resolve();}return JSON.stringify({results:__wptRows,complete:__wptComplete})})()`;
		let data, host;
		if (browser) {
			const page = await browser.newPage();
			try {
				await page.setContent(body);
				await page.addScriptTag({ content: setup });
				await page.addScriptTag({ content: authored });
				await page.waitForFunction(
					() => globalThis.__wptComplete !== null,
					{},
					{ timeout: 10000 },
				);
				data = await page.evaluate(() => ({
					results: __wptRows,
					complete: __wptComplete,
				}));
				host = { version: await browser.version() };
			} finally {
				await page.close();
			}
		} else if (values.engine === "npm") {
			const run = spawnSync(
				process.execPath,
				[
					join(
						here,
						values.suite === "token-contains"
							? "token-contains-npm-host.mjs"
							: values.suite === "tokenlist"
								? "tokenlist-npm-host.mjs"
								: "selection-range-npm-host.mjs",
					),
					resolve(values.wpt),
					file,
					values.mode,
					values.parser,
				],
				{
					encoding: "utf8",
					timeout: 15000,
					env: { ...process.env, TURBO_DOM_WPT_CONFORMANCE: values.mode },
				},
			);
			if (run.error || run.status !== 0)
				throw Error(run.stderr || String(run.error));
			data = JSON.parse(run.stdout);
			host = data.host;
			if (
				["tokenlist", "token-contains"].includes(values.suite) &&
				(!host.windowIsNodeGlobal ||
					!host.arrayIntrinsicIdentity ||
					!host.genuineParser ||
					host.helperSha256 !==
						sha(
							readFileSync(
								join(
									here,
									values.suite === "token-contains"
										? "token-contains-npm-host.mjs"
										: "tokenlist-npm-host.mjs",
								),
							),
						) ||
					host.sourceSha256 !== resources[file])
			)
				throw Error("Token-list owned-global proof failed");
			if (
				values.suite === "token-contains" &&
				(host.teardown !== "fresh-process-exit" ||
					host.observerProof !== "canonical-runtime-takeRecords")
			)
				throw Error("Original classList process/observer proof failed");
		} else {
			const path = join(dir, "probe.js");
			writeFileSync(path, program);
			const fixture = join(dir, "fixture.html");
			writeFileSync(fixture, body);
			const run = spawnSync(
				resolve(values.probe),
				[path, "--wpt-html", fixture],
				{
					encoding: "utf8",
					timeout: 15000,
					env: { ...process.env, TURBO_DOM_WPT_CONFORMANCE: values.mode },
				},
			);
			if (run.error || run.status !== 0)
				throw Error(
					run.error?.message || run.stderr || `probe exit ${run.status}`,
				);
			if (
				!run.stderr.includes(
					`"mode":"${values.mode === "chrome" ? "chrome-158" : "spec"}"`,
				)
			)
				throw Error("Missing native conformance control");
			data = JSON.parse(run.stdout);
			host = { stderr: run.stderr, sha256: probeHash };
		}
		const proofs = data.results.filter(
			(row) => row.name === "__window_css_failure_proof",
		);
		if (
			proofs.length !== 1 ||
			proofs[0].status !== 1 ||
			proofs[0].message !==
				"assert_unreached: window css assertion proof Reached unreachable code"
		)
			throw Error("WPT assertion delivery control failed");
		host.outputSuppressed = values.suite === "token-contains";
		host.assertionProof = proofs[0];
		data.results = data.results.filter(
			(row) => row.name !== "__window_css_failure_proof",
		);
		if (!manifest.names?.[file] && values.engine !== "chrome")
			throw Error("Pin Chrome inventory first");
		if (
			manifest.names?.[file] &&
			JSON.stringify(data.results.map((row) => row.name)) !==
				JSON.stringify(manifest.names[file])
		)
			throw Error("WPT inventory changed");

		const count = manifest.subtests[file];
		if (
			data.complete?.status !== 0 ||
			data.results?.length !== count ||
			new Set(data.results.map((row) => row.name)).size !== count
		)
			throw Error("Missing WPT completion or subtests");
		reports.push({
			file,
			engine: values.engine,
			mode: values.mode,
			host,
			...data,
			results: data.results.map((row) => {
				const expected =
					manifest.expectedFailures?.[values.engine]?.[file]?.[row.name];
				let classification = row.status === 0 ? "PASS" : "UNEXPECTED FAIL";
				if (row.status > 1) classification = "HARNESS ERROR";
				else if (expected && row.status === 0) classification = "XPASS";
				else if (
					expected &&
					row.status === expected.status &&
					row.message === expected.message
				)
					classification = "XFAIL";
				return { ...row, classification };
			}),
		});
	}
	if (probeHash && sha(readFileSync(values.probe)) !== probeHash)
		throw Error("Probe changed during run");
	const statuses = reports.flatMap((row) => row.results);
	const counts = {
		pass: statuses.filter((row) => row.classification === "PASS").length,
		expectedFailures: statuses.filter((row) => row.classification === "XFAIL")
			.length,
		unsupported: statuses.filter((row) => row.classification === "UNSUPPORTED")
			.length,
		unexpectedFailures: statuses.filter(
			(row) => row.classification === "UNEXPECTED FAIL",
		).length,
		unexpectedPasses: statuses.filter((row) => row.classification === "XPASS")
			.length,
		harnessErrors: statuses.filter(
			(row) => row.status !== 0 && row.status !== 1,
		).length,
	};
	const report = {
		suite: values.suite,
		revision: manifest.revision,
		engine: values.engine,
		mode: values.mode,
		resources,
		runner: {
			path: "harness/dom-wpt/selection-range-run.mjs",
			sha256: sha(readFileSync(fileURLToPath(import.meta.url))),
		},
		expectedFailures: manifest.expectedFailures ?? {},
		counts,
		reports,
	};
	writeFileSync(resolve(values.out), JSON.stringify(report, null, 2) + "\n");
	if (
		counts.unexpectedFailures ||
		counts.unexpectedPasses ||
		counts.harnessErrors
	)
		process.exitCode = 1;
} finally {
	await browser?.close();
	rmSync(dir, { recursive: true, force: true });
}
