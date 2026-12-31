// Chrome 158 control for turbo-dom WPT expansion wave 3 — Batch 33 (GC lane).
//
// Three pinned WPT URLs that need a privileged `globalThis.gc()` (common/gc.js
// prefers `self.gc` for V8 / Node, falling back to allocation churn when the
// host does not expose a GC). This probe launches the pinned Chrome 158 with
// `--js-flags=--expose-gc` so Blink's isolate exposes `self.gc()` and the
// tests exercise the real-GC code path rather than the churn fallback.
//
// All four runtime lanes (native-spec, native-chrome158, wasm-spec,
// wasm-chrome158) land as UNSUPPORTED — the npm runtime and the Rust rtdom
// have no `globalThis.gc()`, no iframe contentWindow (required by one of the
// attr-identity subtests), and no WHATWG Observable — so there is no
// embedder-reachable GC lane to run the test suite through. This probe pins
// the real Chrome 158 observation so a later turbo-dom change cannot
// silently claim parity against a non-GC environment.
//
// Serves the pinned WPT bytes under harness/dom-wpt/wpt-resources/ from a
// MIME-aware static server on 127.0.0.1 and drives the pinned Chrome 158 via
// playwright-core. The `.any.html` URL is synthesized from the `.any.js`
// source + its `// META: script=` directives, matching WPT's any.js
// generator.
//
// Usage: node scripts/dom-wpt-batch-33-chrome-control.mjs [--chrome PATH] [--out PATH]
//   --chrome defaults to the playwright-cached Chrome for Testing 158 (as
//            the batch-16 probe does; the wrapper overrides it with the
//            reviewed binary path).
//   --out    defaults to harness/dom-wpt/dom-wpt-batch-33.chrome158.json.
// Needs playwright-core at PLAYWRIGHT_CORE (default: the payroll-app sibling
// checkout, matching the repo's existing chrome-control probes).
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
	values.out || join(repo, "harness/dom-wpt/dom-wpt-batch-33.chrome158.json"),
);
const playwrightCore =
	process.env.PLAYWRIGHT_CORE ||
	resolve(repo, "../../../../payroll-app/node_modules/playwright-core");
const require = createRequire(import.meta.url);
const { chromium } = require(playwrightCore);
const playwrightVersion = require(join(playwrightCore, "package.json")).version;

const URLS = [
	"/dom/collections/HTMLCollection-detached-root-gc.html",
	"/dom/nodes/attr-identity-preserved-across-gc.html",
	"/dom/observable/tentative/crashtests/observable-gc.any.html",
];

const MIME = {
	".html": "text/html",
	".xhtml": "application/xhtml+xml",
	".svg": "image/svg+xml",
	".js": "text/javascript",
	".css": "text/css",
};

// WPT's any.js generator reads `// META: script=...` directives from the
// `.any.js` source and emits an HTML wrapper that loads testharness.js,
// testharnessreport.js, each META script, then the `.any.js` source itself.
// Reproduce that here so the pinned `.any.js` bytes stay byte-accurate while
// Chrome still gets a loadable top-level HTML document.
function anyWrapperFor(relJsPath, source) {
	const metaLines = source.split(/\r?\n/).filter((l) => l.startsWith("// META:"));
	const scripts = [];
	for (const l of metaLines) {
		const m = l.match(/^\/\/ META:\s*script=(\S+)/);
		if (m) scripts.push(m[1]);
	}
	const scriptTags = scripts
		.map((s) => `<script src="${s}"></script>`)
		.join("\n");
	return (
		"<!doctype html>\n" +
		"<meta charset=utf-8>\n" +
		`<title>${relJsPath}</title>\n` +
		'<script src="/resources/testharness.js"></script>\n' +
		'<script src="/resources/testharnessreport.js"></script>\n' +
		`${scriptTags}\n` +
		`<script src="/${relJsPath}"></script>\n`
	);
}

function mimeFor(path) {
	return MIME[extname(path).toLowerCase()] || "application/octet-stream";
}

function serveAnyHtml(pathname, res) {
	const rel = pathname.slice(1, -5); // strip leading "/" and ".html"
	const jsPath = join(wptRoot, `${rel}.js`);
	if (!jsPath.startsWith(wptRoot)) {
		res.writeHead(403).end();
		return;
	}
	let source;
	try {
		source = readFileSync(jsPath, "utf8");
	} catch (_err) {
		res.writeHead(404).end();
		return;
	}
	const wrapper = anyWrapperFor(`${rel}.js`, source);
	res.writeHead(200, { "Content-Type": "text/html" });
	res.end(wrapper);
}

function serveFile(pathname, res) {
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
}

function startServer() {
	return new Promise((resolveStart) => {
		const server = createServer((req, res) => {
			const parsed = new URL(req.url, "http://127.0.0.1");
			const pathname = parsed.pathname;
			if (pathname.endsWith(".any.html")) {
				serveAnyHtml(pathname, res);
				return;
			}
			serveFile(pathname, res);
		});
		server.listen(0, "127.0.0.1", () => {
			resolveStart(server);
		});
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
		args: ["--disable-dev-shm-usage", "--js-flags=--expose-gc"],
	});
	const context = await browser.newContext();
	const observations = {};
	try {
		for (const url of URLS) {
			observations[url] = await runOne(context, baseUrl, url);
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
			jsFlags: "--expose-gc",
		},
		playwright: { version: playwrightVersion },
		scope:
			"turbo-dom WPT batch 33 (3 URLs: live HTMLCollection over a detached GCed tree, Attr node identity across GC + iframe-realm adoption, WHATWG Observable GC crashtests). Chrome launched with --js-flags=--expose-gc so self.gc() resolves to real V8 GC (common/gc.js fallback path is bypassed). Harness + per-row status scraped from testharness-rendered #summary + table#results.",
		urls: URLS,
		observations,
	};
	writeFileSync(outPath, `${JSON.stringify(payload, null, 2)}\n`);
	console.log(`wrote ${outPath}`);
}

await main();
