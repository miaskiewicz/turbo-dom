// Chrome 158 control for turbo-dom WPT Worker-lane batch 36.
//
// Positions 17-24 of PLAN.json.unselectedAfterThisPlan.worker (eight pinned
// .any.worker.html variants). Each .any.worker.html is a wpt-generated
// wrapper that loads a matching .any.worker.js inside a Dedicated Worker.
// Both wrappers are synthesized here from the pinned .any.js source bytes
// so the Chrome observation is bit-identical to what wpt serve would
// produce. The pinned sources live under
//   harness/dom-wpt/wpt-resources/
// and their gitBlob / sha256 are checked against the per-URL .selection.json
// by each per-URL test gate.
//
// Resource closure (fetched from wpt-resources/):
//   /resources/testharness.js
//   /resources/testharnessreport.js
//   /resources/idlharness.js
//   /resources/WebIDLParser.js   (aliased to /resources/webidl2/lib/webidl2.js,
//                                  matching wpt's own serve mapping)
//   /common/gc.js
//   /dom/idlharness.any.js
//   /dom/observable/tentative/crashtests/observable-gc.any.js
//   /dom/observable/tentative/crashtests/observable-takeUntil-toArray.any.js
//   /dom/observable/tentative/observable-catch.any.js
//   /dom/observable/tentative/observable-constructor.any.js
//   /dom/observable/tentative/observable-drop.any.js
//   /dom/observable/tentative/observable-event-target.any.js
//   /dom/observable/tentative/observable-every.any.js
//   /dom/*.any.worker.html   (synthesized)
//   /dom/*.any.worker.js     (synthesized with META:script importScripts)

import { createServer } from "node:http";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { homedir } from "node:os";
import { dirname, extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "..");
const wptRoot = resolve(repo, "harness/dom-wpt/wpt-resources");
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
const chromePath =
	values.chrome ||
	join(
		homedir(),
		"Library/Caches/ms-playwright/chromium-1248/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing",
	);
const outPath = resolve(
	values.out ||
		join(repo, "harness/dom-wpt/dom-wpt-worker-batch-36.chrome158.json"),
);
const playwrightCore =
	process.env.PLAYWRIGHT_CORE ||
	resolve(repo, "../../../../payroll-app/node_modules/playwright-core");
const require = createRequire(import.meta.url);
const { chromium } = require(playwrightCore);
const playwrightVersion = require(join(playwrightCore, "package.json")).version;

// [url, sourceRel, metaScripts[], longTimeout]
const URLS = [
	[
		"/dom/idlharness.any.worker.html",
		"dom/idlharness.any.js",
		["/resources/WebIDLParser.js", "/resources/idlharness.js"],
		true,
	],
	[
		"/dom/observable/tentative/crashtests/observable-gc.any.worker.html",
		"dom/observable/tentative/crashtests/observable-gc.any.js",
		["/common/gc.js"],
		false,
	],
	[
		"/dom/observable/tentative/crashtests/observable-takeUntil-toArray.any.worker.html",
		"dom/observable/tentative/crashtests/observable-takeUntil-toArray.any.js",
		[],
		false,
	],
	[
		"/dom/observable/tentative/observable-catch.any.worker.html",
		"dom/observable/tentative/observable-catch.any.js",
		[],
		false,
	],
	[
		"/dom/observable/tentative/observable-constructor.any.worker.html",
		"dom/observable/tentative/observable-constructor.any.js",
		[],
		false,
	],
	[
		"/dom/observable/tentative/observable-drop.any.worker.html",
		"dom/observable/tentative/observable-drop.any.js",
		[],
		false,
	],
	[
		"/dom/observable/tentative/observable-event-target.any.worker.html",
		"dom/observable/tentative/observable-event-target.any.js",
		[],
		false,
	],
	[
		"/dom/observable/tentative/observable-every.any.worker.html",
		"dom/observable/tentative/observable-every.any.js",
		[],
		false,
	],
];

const MIME = {
	".html": "text/html",
	".js": "text/javascript",
	".css": "text/css",
};

function mimeFor(path) {
	return MIME[extname(path).toLowerCase()] || "application/octet-stream";
}

function workerWrapperHtml(variantWorkerJs) {
	return (
		"<!doctype html>\n<meta charset=utf-8>\n" +
		'<script src="/resources/testharness.js"></script>\n' +
		'<script src="/resources/testharnessreport.js"></script>\n' +
		"<div id=log></div>\n" +
		`<script>fetch_tests_from_worker(new Worker(${JSON.stringify(variantWorkerJs)}));</script>\n`
	);
}

function workerBodyJs(pinnedRelPath, metaScripts) {
	const metaImports = metaScripts
		.map((s) => `importScripts(${JSON.stringify(s)});\n`)
		.join("");
	return (
		"self.GLOBAL={isWindow:function(){return false},isWorker:function(){return true},isShadowRealm:function(){return false}};\n" +
		"importScripts('/resources/testharness.js');\n" +
		metaImports +
		`importScripts(${JSON.stringify("/" + pinnedRelPath)});\n` +
		"done();\n"
	);
}

// Map /resources/WebIDLParser.js to /resources/webidl2/lib/webidl2.js, which
// is wpt's own serve-time alias.
function aliasPathname(pathname) {
	if (pathname === "/resources/WebIDLParser.js") {
		return "/resources/webidl2/lib/webidl2.js";
	}
	return pathname;
}

function serveWorkerWrapper(pathname, res) {
	for (const [url, srcRel, metaScripts] of URLS) {
		if (pathname === url) {
			const workerJsVariant = url.replace(/\.html$/, ".js");
			res.writeHead(200, { "Content-Type": "text/html" });
			res.end(workerWrapperHtml(workerJsVariant));
			return true;
		}
		const variantJs = url.replace(/\.html$/, ".js");
		if (pathname === variantJs) {
			res.writeHead(200, { "Content-Type": "text/javascript" });
			res.end(workerBodyJs(srcRel, metaScripts));
			return true;
		}
	}
	return false;
}

function serveStatic(pathname, res) {
	const file = join(wptRoot, aliasPathname(pathname));
	if (!file.startsWith(wptRoot)) {
		res.writeHead(403).end();
		return;
	}
	try {
		const bytes = readFileSync(file);
		res.writeHead(200, { "Content-Type": mimeFor(file) });
		res.end(bytes);
	} catch (_err) {
		res.writeHead(404).end();
	}
}

function startServer() {
	return new Promise((resolveP) => {
		const server = createServer((req, res) => {
			const parsed = new globalThis.URL(req.url, "http://127.0.0.1");
			const pathname = parsed.pathname;
			if (serveWorkerWrapper(pathname, res)) return;
			serveStatic(pathname, res);
		});
		server.listen(0, "127.0.0.1", () => resolveP(server));
	});
}

function scrapeResults() {
	const summary = document.querySelector("#summary");
	if (!summary) return null;
	const harnessSpan = summary.querySelector("p > span[class]");
	const harness = harnessSpan ? harnessSpan.textContent.trim() : null;
	if (!harness) return null;
	const rows = Array.from(document.querySelectorAll("table#results tbody tr"));
	const tests = rows
		.map((tr) => {
			const cells = tr.querySelectorAll("td");
			if (cells.length < 2) return null;
			return {
				name: cells[1].textContent.trim(),
				status: cells[0].textContent.trim(),
				message: cells[2] ? cells[2].textContent.trim() : "",
			};
		})
		.filter(Boolean);
	return { harnessStatus: harness, tests };
}

async function runOne(context, baseUrl, url, longTimeout) {
	const timeoutMs = longTimeout ? 60000 : 20000;
	const page = await context.newPage();
	const errors = [];
	page.on("pageerror", (e) => errors.push(String(e.message)));
	let result = null;
	try {
		await page.goto(`${baseUrl}${url}`, {
			waitUntil: "load",
			timeout: timeoutMs,
		});
		const start = Date.now();
		while (Date.now() - start < timeoutMs) {
			result = await page.evaluate(scrapeResults);
			if (result) break;
			await page.waitForTimeout(100);
		}
		if (!result) result = { harnessStatus: "TIMEOUT", tests: [] };
	} catch (e) {
		result = { harnessStatus: "ERROR", tests: [], error: String(e) };
	}
	if (errors.length) result.pageErrors = errors;
	await page.close();
	return result;
}

async function main() {
	const server = await startServer();
	const { port } = server.address();
	const baseUrl = `http://127.0.0.1:${port}`;
	const browser = await chromium.launch({
		executablePath: chromePath,
		headless: true,
		args: ["--disable-dev-shm-usage"],
	});
	const context = await browser.newContext();
	const observations = {};
	try {
		for (const [url, , , longTimeout] of URLS) {
			observations[url] = await runOne(context, baseUrl, url, longTimeout);
		}
	} finally {
		await browser.close();
		server.close();
	}
	const envVersion = await (async () => {
		const b = await chromium.launch({
			executablePath: chromePath,
			headless: true,
		});
		const v = b.version();
		await b.close();
		return v;
	})();
	const payload = {
		wptRevision: "e4262470e942d456c363f674c6b5eec749845aca",
		chrome: {
			version: "158.0.8127.88",
			browserVersion: envVersion,
			executablePath: chromePath,
		},
		playwright: { version: playwrightVersion },
		scope:
			"turbo-dom WPT Worker-lane batch 36: 8 URLs (positions 17-24 of PLAN.json.unselectedAfterThisPlan.worker). Harness + per-row status scraped from testharness-rendered #summary + table#results against a real dedicated worker loading each pinned .any.js source.",
		urls: URLS.map(([u]) => u),
		observations,
	};
	writeFileSync(outPath, `${JSON.stringify(payload, null, 2)}\n`);
	console.log(`wrote ${outPath}`);
}

await main();
