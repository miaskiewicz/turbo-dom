// Chrome 158 oracle capture for WPT batch 8 (release-0.8.12 expansion wave 1).
//
// Captures Chrome 158's testharness report for 8 WPT URLs by serving
// harness/dom-wpt/wpt-resources/ as the WPT root over a loopback HTTP server
// and loading each URL in Chrome via Playwright-core. The 1 sub.window.html
// URL stays DEFERRED (needs wptserve cross-origin sub-host SSL + {{hosts}}
// substitution — not available here). The other 7 URLs capture live
// testharness output including iframe realms, cross-realm DOMException /
// Event / EventTarget constructors, UA activation behavior, XHTML parsing.
//
// Usage: node scripts/wpt-batch-08-chrome-control.mjs [--chrome PATH] [--out PATH]
//   --chrome defaults to the repo-pinned Chrome 158 under .evidence/release-0.8.12/chrome158/
//   --out    defaults to harness/dom-wpt/wpt-batch-08-chrome158.json (combined manifest)
//
// Needs playwright-core:
//   PLAYWRIGHT_CORE=/Users/grzegorz/github-flux/payroll-app/node_modules/playwright-core
//
// The per-URL chrome.json fields are projected from the manifest by
// scripts/wpt-batch-08-emit.py, which also emits the .selection.json /
// .baseline.json / .test.mjs companions.

import { createReadStream, readFileSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { dirname, extname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "..");
const { values } = parseArgs({ options: { chrome: { type: "string" }, out: { type: "string" } } });
const chromePath =
	values.chrome ||
	resolve(
		repo,
		".evidence/release-0.8.12/chrome158/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing",
	);
const out = resolve(values.out || join(repo, "harness/dom-wpt/wpt-batch-08-chrome158.json"));
const wptRoot = resolve(repo, "harness/dom-wpt/wpt-resources");
const playwrightCore =
	process.env.PLAYWRIGHT_CORE ||
	resolve(repo, "/Users/grzegorz/github-flux/payroll-app/node_modules/playwright-core");
const require = createRequire(import.meta.url);
const { chromium } = require(playwrightCore);
const playwrightVersion = require(join(playwrightCore, "package.json")).version;

const MIME = {
	".html": "text/html",
	".xhtml": "application/xhtml+xml",
	".js": "text/javascript",
	".css": "text/css",
};

const URLS = [
	{ url: "/dom/nodes/ProcessingInstruction-in-doctype.xhtml", sameOrigin: true },
	{ url: "/dom/nodes/ProcessingInstruction-literal-2.xhtml", sameOrigin: true },
	{ url: "/dom/abort/abort-signal-timeout.html", sameOrigin: true },
	{ url: "/dom/abort/reason-constructor.html", sameOrigin: true },
	{ url: "/dom/events/Event-dispatch-single-activation-behavior.html", sameOrigin: true },
	{ url: "/dom/events/Event-dispatch-throwing-multiple-globals.html", sameOrigin: true },
	{ url: "/dom/events/Event-timestamp-cross-realm-getter.html", sameOrigin: true },
	{
		url: "/dom/events/EventListener-addEventListener.sub.window.html",
		sameOrigin: false,
		deferred:
			"wptserve-substituted cross-origin HTTPS alt-host (https://{{hosts[alt][]}}:{{ports[https][0]}}/common/blank.html) not available in this capture host",
	},
];

function serve() {
	return new Promise((resolveServer) => {
		const server = createServer((req, res) => {
			const path = decodeURIComponent((req.url || "/").split("?")[0]);
			const file = join(wptRoot, path.replace(/^\/+/, ""));
			try {
				statSync(file);
			} catch {
				res.statusCode = 404;
				res.end("Not Found");
				return;
			}
			const mime = MIME[extname(file).toLowerCase()] || "application/octet-stream";
			res.setHeader("Content-Type", mime);
			res.setHeader("Cache-Control", "no-store");
			createReadStream(file).pipe(res);
		});
		server.listen(0, "127.0.0.1", () => resolveServer(server));
	});
}

async function captureOne(browser, origin, entry) {
	if (entry.deferred) {
		return {
			url: entry.url,
			status: "DEFERRED",
			reason: entry.deferred,
		};
	}
	const context = await browser.newContext();
	const page = await context.newPage();
	// Install the testharness completion hook before any script runs.
	await page.addInitScript(() => {
		window.__wptResults = new Promise((resolveResults) => {
			window.__wptResolve = resolveResults;
		});
		const hook = () => {
			if (typeof window.add_completion_callback === "function") {
				window.add_completion_callback((tests, harness_status) => {
					window.__wptResolve({
						harness_status: {
							status: harness_status.status,
							message: harness_status.message,
							stack: harness_status.stack,
						},
						tests: tests.map((t) => ({
							name: t.name,
							status: t.status,
							message: t.message,
							stack: t.stack,
						})),
					});
				});
			} else {
				setTimeout(hook, 10);
			}
		};
		hook();
	});
	const consoleLog = [];
	page.on("console", (m) => consoleLog.push({ type: m.type(), text: m.text() }));
	const pageErrors = [];
	page.on("pageerror", (e) => pageErrors.push({ message: e.message, stack: e.stack }));
	const target = origin + entry.url;
	try {
		await page.goto(target, { waitUntil: "load", timeout: 15000 });
		const result = await page.evaluate(
			() =>
				Promise.race([
					window.__wptResults,
					new Promise((resolveTimeout) =>
						setTimeout(() => resolveTimeout({ timeout: true }), 10000),
					),
				]),
			null,
		);
		return {
			url: entry.url,
			status: "CAPTURED",
			result,
			consoleLog,
			pageErrors,
		};
	} catch (err) {
		return {
			url: entry.url,
			status: "ERROR",
			error: { message: err.message, stack: err.stack },
			consoleLog,
			pageErrors,
		};
	} finally {
		await context.close();
	}
}

async function main() {
	const server = await serve();
	const address = server.address();
	const origin = `http://127.0.0.1:${address.port}`;
	const browser = await chromium.launch({ executablePath: chromePath, headless: true });
	const captures = [];
	try {
		for (const entry of URLS) {
			console.error(`[wpt-batch-08] ${entry.url}`);
			captures.push(await captureOne(browser, origin, entry));
		}
	} finally {
		await browser.close();
		await new Promise((r) => server.close(r));
	}
	const manifest = {
		schema: "turbo-dom.wpt-batch-08.chrome158.v1",
		wptRevision: "e4262470e942d456c363f674c6b5eec749845aca",
		chrome: {
			binaryPath: chromePath,
			version: "158.0.8127.88",
			executableSha256:
				"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97",
		},
		playwright: { version: playwrightVersion, module: pathToFileURL(playwrightCore).href },
		recordedAt: new Date().toISOString(),
		server: { origin, root: wptRoot },
		captures,
	};
	writeFileSync(out, `${JSON.stringify(manifest, null, 2)}\n`);
	console.error(`wrote ${out}`);
}

main().catch((err) => {
	console.error(err);
	process.exit(1);
});
