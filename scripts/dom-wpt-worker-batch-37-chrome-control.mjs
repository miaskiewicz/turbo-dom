// Chrome 158 control for turbo-dom WPT Worker-lane expansion wave 4
// batch 37 (positions 25-32 of PLAN.unselectedAfterThisPlan.worker).
//
// 8 pinned WPT URLs (all observable-* dedicated-worker variants):
//   /dom/observable/tentative/observable-filter.any.worker.html
//   /dom/observable/tentative/observable-finally.any.worker.html
//   /dom/observable/tentative/observable-find.any.worker.html
//   /dom/observable/tentative/observable-first.any.worker.html
//   /dom/observable/tentative/observable-flatMap.any.worker.html
//   /dom/observable/tentative/observable-forEach.any.worker.html
//   /dom/observable/tentative/observable-from.any.worker.html
//   /dom/observable/tentative/observable-inspect.any.worker.html
//
// WPT serves .any.worker.html as a generated wrapper that loads a
// matching .any.worker.js inside a Dedicated Worker. Both wrappers are
// synthesized here from the pinned .any.js source bytes so the Chrome
// observation is bit-identical to what wpt serve would produce. The
// pinned sources live at
//   harness/dom-wpt/wpt-resources/dom/observable/tentative/observable-*.any.js
// and their gitBlob / sha256 are checked against the sibling .selection.json
// by each per-URL gate.
//
// Usage:
//   node scripts/dom-wpt-worker-batch-37-chrome-control.mjs --chrome PATH --out FILE
// Reviewed binary + exact Stable version are enforced by
// scripts/agent/record-chrome-control.sh; this probe trusts them.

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
		join(repo, "harness/dom-wpt/dom-wpt-worker-batch-37.chrome158.json"),
);
const playwrightCore =
	process.env.PLAYWRIGHT_CORE ||
	resolve(repo, "../../../../payroll-app/node_modules/playwright-core");
const require = createRequire(import.meta.url);
const { chromium } = require(playwrightCore);
const playwrightVersion = require(join(playwrightCore, "package.json")).version;

// Each entry is { url, sourceRel } where url is the .any.worker.html wpt
// URL and sourceRel is the pinned .any.js path under wpt-resources/.
const CASES = [
	{
		url: "/dom/observable/tentative/observable-filter.any.worker.html",
		sourceRel: "dom/observable/tentative/observable-filter.any.js",
	},
	{
		url: "/dom/observable/tentative/observable-finally.any.worker.html",
		sourceRel: "dom/observable/tentative/observable-finally.any.js",
	},
	{
		url: "/dom/observable/tentative/observable-find.any.worker.html",
		sourceRel: "dom/observable/tentative/observable-find.any.js",
	},
	{
		url: "/dom/observable/tentative/observable-first.any.worker.html",
		sourceRel: "dom/observable/tentative/observable-first.any.js",
	},
	{
		url: "/dom/observable/tentative/observable-flatMap.any.worker.html",
		sourceRel: "dom/observable/tentative/observable-flatMap.any.js",
	},
	{
		url: "/dom/observable/tentative/observable-forEach.any.worker.html",
		sourceRel: "dom/observable/tentative/observable-forEach.any.js",
	},
	{
		url: "/dom/observable/tentative/observable-from.any.worker.html",
		sourceRel: "dom/observable/tentative/observable-from.any.js",
	},
	{
		url: "/dom/observable/tentative/observable-inspect.any.worker.html",
		sourceRel: "dom/observable/tentative/observable-inspect.any.js",
	},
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

function workerBodyJs(pinnedRelPath) {
	return (
		"self.GLOBAL={isWindow:function(){return false},isWorker:function(){return true},isShadowRealm:function(){return false}};\n" +
		"importScripts('/resources/testharness.js');\n" +
		`importScripts(${JSON.stringify("/" + pinnedRelPath)});\n` +
		"done();\n"
	);
}

function startServer() {
	return new Promise((resolveP) => {
		const server = createServer((req, res) => {
			const parsed = new globalThis.URL(req.url, "http://127.0.0.1");
			const pathname = parsed.pathname;
			for (const c of CASES) {
				if (pathname === c.url) {
					const workerJsVariant = c.url.replace(/\.html$/, ".js");
					res.writeHead(200, { "Content-Type": "text/html" });
					res.end(workerWrapperHtml(workerJsVariant));
					return;
				}
				if (pathname === c.url.replace(/\.html$/, ".js")) {
					res.writeHead(200, { "Content-Type": "text/javascript" });
					res.end(workerBodyJs(c.sourceRel));
					return;
				}
			}
			const file = join(wptRoot, pathname);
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

const PAGE_TIMEOUT = 20000;

async function runOne(context, baseUrl, url) {
	const page = await context.newPage();
	const errors = [];
	page.on("pageerror", (e) => errors.push(String(e.message)));
	let result = null;
	try {
		await page.goto(`${baseUrl}${url}`, {
			waitUntil: "load",
			timeout: PAGE_TIMEOUT,
		});
		const start = Date.now();
		while (Date.now() - start < PAGE_TIMEOUT) {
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
		for (const c of CASES) {
			observations[c.url] = await runOne(context, baseUrl, c.url);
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
			"turbo-dom WPT Worker-lane wave 4 batch 37: 8 observable-* dedicated-worker URLs. Harness + per-row status scraped from testharness-rendered #summary + table#results against a real dedicated worker loading each pinned .any.js source.",
		urls: CASES.map((c) => c.url),
		observations,
	};
	writeFileSync(outPath, `${JSON.stringify(payload, null, 2)}\n`);
	console.log(`wrote ${outPath}`);
}

await main();
