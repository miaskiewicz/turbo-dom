// Reviewed HTML WPT cases; keep their count outside the DOM-only inventory.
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
import vm from "node:vm";
import { createEnvironment } from "../../src/runtime/index.mjs";
const here = dirname(fileURLToPath(import.meta.url));
const { values } = parseArgs({
	options: {
		wpt: { type: "string" },
		engine: { type: "string" },
		mode: { type: "string", default: "chrome" },
		probe: { type: "string" },
		chrome: { type: "string" },
		playwright: { type: "string" },
		out: { type: "string" },
	},
});
if (
	!values.wpt ||
	!values.out ||
	!["npm", "browserEnv", "chrome"].includes(values.engine) ||
	!["chrome", "spec"].includes(values.mode)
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
	readFileSync(join(here, "suites/focus-editing/resources.json")),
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
const dir = mkdtempSync(join(tmpdir(), "turbo-focus-wpt-"));
try {
	for (const file of Object.keys(loaded).filter((file) =>
		file.endsWith(".html"),
	)) {
		const html = loaded[file];
		const scripts = [];
		for (const [, attrs, inline] of html.matchAll(
			/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi,
		)) {
			const source = /\bsrc=["']([^"']+)["']/.exec(attrs)?.[1];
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
		const setup = `(0,eval)(${JSON.stringify(harness)});setup({explicit_done:true});globalThis.__wptRows=[];globalThis.__wptComplete=null;add_result_callback(t=>__wptRows.push({name:t.name,status:t.status,message:t.message}));add_completion_callback((_,s)=>__wptComplete={status:s.status,message:s.message});`;
		const authored = `for(const script of ${JSON.stringify(scripts)})(0,eval)(script);done();dispatchEvent(new Event('load'));`;
		// These cases use synchronous DOM calls and promise microtasks, not elapsed timers.
		const program = `(async()=>{globalThis.__tasks=[];globalThis.setTimeout=(fn,delay)=>{if(!delay)__tasks.push(fn);return 1};globalThis.clearTimeout=()=>{};document.body.innerHTML=${JSON.stringify(body)};${setup}${authored}for(let i=0;i<1000&&!__wptComplete;i++){while(__tasks.length)__tasks.shift()();await Promise.resolve();}return JSON.stringify({results:__wptRows,complete:__wptComplete})})()`;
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
			const env = createEnvironment("<!doctype html><body>", {
				domConformance: values.mode,
			});
			const sandbox = {};
			try {
				for (const key of env.globalKeys)
					if (typeof key === "string")
						try {
							sandbox[key] = env.window[key];
						} catch {}
				const context = vm.createContext(sandbox);
				context.window = context;
				context.self = context;
				context.parent = context;
				context.top = context;
				const control = vm.runInContext(
					`(()=>{try{return document.createProcessingInstruction('\\ufffd','').target==='\\ufffd'}catch(e){if(e.name!=='InvalidCharacterError')throw e;return false}})()`,
					context,
				);
				if (control !== (values.mode === "spec"))
					throw Error("Conformance mode control failed");
				data = JSON.parse(
					await vm.runInContext(program, context, { timeout: 10000 }),
				);
				host = { profile: env.conformance.id, control };
			} finally {
				env.reset();
			}
		} else {
			const path = join(dir, "probe.js");
			writeFileSync(path, program);
			const run = spawnSync(resolve(values.probe), [path], {
				encoding: "utf8",
				timeout: 15000,
				env: { ...process.env, TURBO_DOM_WPT_CONFORMANCE: values.mode },
			});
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
		const count = file.includes("contenteditable-enumerated") ? 24 : 1;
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
			results: data.results.map((row) => ({
				...row,
				classification:
					row.status === 0
						? "PASS"
						: row.status === 1
							? "UNEXPECTED FAIL"
							: "HARNESS ERROR",
			})),
		});
	}
	if (probeHash && sha(readFileSync(values.probe)) !== probeHash)
		throw Error("Probe changed during run");
	const statuses = reports.flatMap((row) => row.results);
	const counts = {
		pass: statuses.filter((row) => row.status === 0).length,
		expectedFailures: 0,
		unexpectedFailures: statuses.filter((row) => row.status === 1).length,
		unexpectedPasses: 0,
		harnessErrors: statuses.filter(
			(row) => row.status !== 0 && row.status !== 1,
		).length,
	};
	const report = {
		revision: manifest.revision,
		engine: values.engine,
		mode: values.mode,
		resources,
		expectedFailures: [],
		counts,
		reports,
	};
	writeFileSync(resolve(values.out), JSON.stringify(report, null, 2) + "\n");
	if (reports.some((row) => row.results.some((test) => test.status !== 0)))
		process.exitCode = 1;
} finally {
	await browser?.close();
	rmSync(dir, { recursive: true, force: true });
}
