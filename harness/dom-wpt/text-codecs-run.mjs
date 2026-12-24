// Encoding WPT counts stay outside the DOM-only inventory.
import { codecSource } from "./text-codecs-source.mjs";
import { createHash } from "node:crypto";
import {
	readFileSync,
	writeFileSync,
	existsSync,
	mkdtempSync,
	rmSync,
} from "node:fs";
import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { resolve, join, dirname } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
const { values: v } = parseArgs({
	options: {
		wpt: { type: "string" },
		engine: { type: "string" },
		mode: { type: "string", default: "chrome" },
		parser: { type: "string", default: "native" },
		probe: { type: "string" },
		chrome: { type: "string" },
		playwright: { type: "string" },
		out: { type: "string" },
	},
});
if (
	!v.wpt ||
	!v.out ||
	existsSync(v.out) ||
	!["npm", "browserEnv", "chrome"].includes(v.engine) ||
	!["chrome", "spec"].includes(v.mode) ||
	!["native", "wasm"].includes(v.parser)
)
	throw Error(
		"Pass pinned --wpt, --engine npm|browserEnv|chrome, --mode chrome|spec, and fresh --out",
	);
if (v.engine === "chrome" && v.mode !== "chrome")
	throw Error("Chrome is a control, not the strict implementation");
const here = dirname(fileURLToPath(import.meta.url)),
	sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const manifest = JSON.parse(
		readFileSync(join(here, "suites/text-codecs/resources.json")),
	),
	loaded = {};
for (const [file, pin] of Object.entries(manifest.resources)) {
	const bytes = readFileSync(join(v.wpt, file));
	const blob = createHash("sha1")
		.update(`blob ${bytes.length}\0`)
		.update(bytes)
		.digest("hex");
	if (sha(bytes) !== pin.sha256 || blob !== pin.gitBlob)
		throw Error(`Changed pinned input ${file}`);
	loaded[file] = bytes.toString("utf8");
}
const expectations = JSON.parse(
	readFileSync(join(here, "suites/text-codecs/expectations.json")),
);
let browser;
const reports = [],
	dir = mkdtempSync(join(tmpdir(), "turbo-codec-wpt-"));
try {
	if (v.engine === "chrome") {
		const pin = JSON.parse(
			readFileSync(join(here, "../../scripts/agent/chrome-oracle-pin.json")),
		);
		if (sha(readFileSync(v.chrome)) !== pin.executable_sha256)
			throw Error("Chrome binary pin mismatch");
		const { chromium } = createRequire(import.meta.url)(resolve(v.playwright));
		browser = await chromium.launch({
			executablePath: resolve(v.chrome),
			headless: true,
		});
		if ((await browser.version()) !== pin.version)
			throw Error("Chrome version pin mismatch");
	}
	for (const file of Object.keys(loaded).filter(
		(file) => file.endsWith(".any.js") || file.endsWith(".html"),
	)) {
		let data;
		const authored = codecSource(file, loaded[file]);
		if (browser) {
			const page = await browser.newPage();
			try {
				if (file.endsWith(".html")) {
					const headers = Object.fromEntries(
						loaded[file + ".headers"]
							.trim()
							.split("\n")
							.map((line) => {
								const split = line.indexOf(":");
								return [line.slice(0, split), line.slice(split + 1).trim()];
							}),
					);
					await page.route("http://localhost/**", (route) =>
						route.fulfill({
							contentType: "text/html",
							headers,
							body: "<!doctype html><body>",
						}),
					);
					await page.goto("http://localhost/" + file);
					if (!(await page.evaluate(() => crossOriginIsolated)))
						throw Error("Shared-buffer WPT needs isolation");
				} else await page.setContent("<!doctype html><body>");
				await page.addScriptTag({
					content: loaded["resources/testharness.js"],
				});
				await page.evaluate(() => {
					setup({ explicit_done: true, output: false });
					globalThis.__rows = [];
					globalThis.__complete = null;
					add_result_callback((t) =>
						__rows.push({ name: t.name, status: t.status, message: t.message }),
					);
					add_completion_callback(
						(_, s) => (__complete = { status: s.status, message: s.message }),
					);
				});
				await page.addScriptTag({ content: authored });
				await page.evaluate(() => {
					done();
					dispatchEvent(new Event("load"));
				});
				await page.waitForFunction(() => __complete !== null);
				data = await page.evaluate(() => ({
					results: __rows,
					complete: __complete,
				}));
				data.host = { version: await browser.version() };
			} finally {
				await page.close();
			}
		} else if (v.engine === "npm") {
			const run = spawnSync(
				process.execPath,
				[
					join(here, "text-codecs-npm-host.mjs"),
					join(v.wpt, "resources/testharness.js"),
					join(v.wpt, file),
					v.mode,
					v.parser,
				],
				{ encoding: "utf8", timeout: 15000 },
			);
			if (run.status !== 0 || run.error)
				throw Error(run.stderr || String(run.error));
			data = JSON.parse(run.stdout);
		} else {
			const path = join(dir, "probe.js");
			writeFileSync(
				path,
				`(async()=>{const tasks=[];globalThis.setTimeout=(f,delay)=>{if(!delay)tasks.push(f);return 1};globalThis.clearTimeout=()=>{};(0,eval)(${JSON.stringify(loaded["resources/testharness.js"])});setup({explicit_done:true,output:false});const rows=[];let complete=null;add_result_callback(t=>rows.push({name:t.name,status:t.status,message:t.message}));add_completion_callback((_,s)=>complete={status:s.status,message:s.message});(0,eval)(${JSON.stringify(authored)});done();dispatchEvent(new Event('load'));for(let i=0;i<20&&!complete;i++){while(tasks.length)tasks.shift()();await Promise.resolve()}return JSON.stringify({results:rows,complete})})()`,
			);
			const run = spawnSync(resolve(v.probe), [path], {
				encoding: "utf8",
				timeout: 15000,
				env: { ...process.env, TURBO_DOM_WPT_CONFORMANCE: v.mode },
			});
			if (run.status !== 0 || run.error)
				throw Error(run.stderr || String(run.error));
			if (
				!run.stderr.includes(
					`"mode":"${v.mode === "chrome" ? "chrome-158" : "spec"}"`,
				)
			)
				throw Error("Missing native mode attestation");
			data = JSON.parse(run.stdout);
			data.host = { stderr: run.stderr, sha256: sha(readFileSync(v.probe)) };
		}
		if (
			data.complete?.status !== 0 ||
			!data.results.length ||
			new Set(data.results.map((row) => row.name)).size !== data.results.length
		)
			throw Error("Missing completion or repeated test names");
		const expectation = expectations.files[file];
		if (
			JSON.stringify(data.results.map((row) => row.name)) !==
			JSON.stringify(expectation.names)
		)
			throw Error(`WPT inventory drift: ${file}`);
		data.results = data.results.map((row) => {
			const expectedFailure =
				v.mode === "chrome" && expectation.chromeFailures.includes(row.name);
			const classification =
				row.status === 0
					? expectedFailure
						? "XPASS"
						: "PASS"
					: row.status === 1 &&
							expectedFailure &&
							row.message === expectation.chromeFailureMessages[row.name]
						? "XFAIL"
						: "UNEXPECTED_FAIL";
			return { ...row, classification };
		});
		reports.push({ file, ...data });
	}
	writeFileSync(
		v.out,
		JSON.stringify(
			{
				revision: manifest.revision,
				engine: v.engine,
				mode: v.mode,
				parser: v.engine === "npm" ? v.parser : null,
				resources: manifest.resources,
				expectationsSha256: sha(
					readFileSync(join(here, "suites/text-codecs/expectations.json")),
				),
				reports,
			},
			null,
			2,
		) + "\n",
	);
	if (
		reports.some((report) =>
			report.results.some(
				(row) => !["PASS", "XFAIL"].includes(row.classification),
			),
		)
	)
		process.exitCode = 1;
} finally {
	await browser?.close();
	rmSync(dir, { recursive: true, force: true });
}
