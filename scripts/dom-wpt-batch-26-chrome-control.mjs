// Chrome 158 control for turbo-dom WPT expansion wave 3 — Batch 26.
//
// Eight pinned WPT URLs: three `/dom/events/handler-count.html?{document,
// element,window}` variants (same HTML, distinct `?variant` query), one
// `.window.html` wrapper around `change-event.window.js` under
// `/dom/nodes/insertion-removing-steps/`, and four `/dom/nodes/moveBefore/*`
// URLs (active-style-update, pointer-events, role-updates-after-move,
// selection-preserve). Every URL leans on `testdriver.js` for user-input
// simulation (pointer actions, send_keys, get_computed_role); the probe's
// static server does not serve testdriver, so Chrome 158's honest observation
// is recorded here (tests that reference `test_driver` fail without the
// WebDriver bridge). Capture is still the real Chrome oracle at the pinned
// revision — `xfailInOracle` is set per URL where the failure is expected
// because of the probe's missing wptserve testdriver bridge rather than a
// real Chrome regression.
//
// Serves the pinned WPT bytes under harness/dom-wpt/wpt-resources/ from a
// MIME-aware static server on 127.0.0.1 and drives the pinned Chrome 158 via
// playwright-core. For the one `.window.html` URL (generated from the pinned
// `.window.js`), the server synthesizes the standard WPT testharness wrapper
// on the fly. For each URL it waits for testharness.js to render its
// `#summary` section plus the `table#results` rows, and records harness
// status + each subtest row (name, status, message).
//
// Usage: node scripts/dom-wpt-batch-26-chrome-control.mjs [--chrome PATH] [--out PATH]
//   --chrome defaults to the playwright-cached Chrome for Testing 158 (the
//            wrapper record-chrome-control.sh overrides it with the pinned
//            binary at .evidence/release-0.8.12/chrome158/...).
//   --out    defaults to harness/dom-wpt/dom-wpt-batch-26.chrome158.json.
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
	values.out || join(repo, "harness/dom-wpt/dom-wpt-batch-26.chrome158.json"),
);
const playwrightCore =
	process.env.PLAYWRIGHT_CORE ||
	resolve(repo, "../../../../payroll-app/node_modules/playwright-core");
const require = createRequire(import.meta.url);
const { chromium } = require(playwrightCore);
const playwrightVersion = require(join(playwrightCore, "package.json")).version;

const URLS = [
	"/dom/events/handler-count.html?document",
	"/dom/events/handler-count.html?element",
	"/dom/events/handler-count.html?window",
	"/dom/nodes/insertion-removing-steps/change-event.window.html",
	"/dom/nodes/moveBefore/active-style-update.html",
	"/dom/nodes/moveBefore/pointer-events.html",
	"/dom/nodes/moveBefore/role-updates-after-move.html",
	"/dom/nodes/moveBefore/selection-preserve.html",
];

const MIME = {
	".html": "text/html",
	".xhtml": "application/xhtml+xml",
	".svg": "image/svg+xml",
	".js": "text/javascript",
	".css": "text/css",
};

// WPT generates `.window.html` wrappers for `.window.js` sources at serve
// time. Reproduce the standard WPT wrapper here so the pinned `.js` source
// stays byte-accurate against the manifest while Chrome still gets a loadable
// top-level HTML document.
function windowWrapperFor(relJsPath) {
	return (
		"<!doctype html>\n" +
		"<meta charset=utf-8>\n" +
		`<title>${relJsPath}</title>\n` +
		'<script src="/resources/testharness.js"></script>\n' +
		'<script src="/resources/testharnessreport.js"></script>\n' +
		`<script src="/${relJsPath}"></script>\n`
	);
}

function mimeFor(path) {
	return MIME[extname(path).toLowerCase()] || "application/octet-stream";
}

function startServer() {
	return new Promise((resolve) => {
		const server = createServer((req, res) => {
			const parsed = new URL(req.url, "http://127.0.0.1");
			const pathname = parsed.pathname;
			// Map a `.window.html` request to the pinned `.window.js` source
			// by synthesizing the WPT testharness wrapper inline.
			if (pathname.endsWith(".window.html")) {
				const rel = pathname.slice(1, -5); // strip leading "/" and ".html"
				const jsPath = join(wptRoot, `${rel}.js`);
				if (!jsPath.startsWith(wptRoot)) {
					res.writeHead(403).end();
					return;
				}
				try {
					readFileSync(jsPath); // existence + path-safety check
				} catch (_err) {
					res.writeHead(404).end();
					return;
				}
				const wrapper = windowWrapperFor(`${rel}.js`);
				res.writeHead(200, { "Content-Type": "text/html" });
				res.end(wrapper);
				return;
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
		server.listen(0, "127.0.0.1", () => {
			resolve(server);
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

const PAGE_TIMEOUT = 15000;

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
		},
		playwright: { version: playwrightVersion },
		scope:
			"turbo-dom WPT batch 26 (8 URLs: three handler-count ? variants, one change-event.window wrapper, four moveBefore URLs — active-style-update, pointer-events, role-updates-after-move, selection-preserve). Harness + per-row status scraped from testharness-rendered #summary + table#results. Every URL references `test_driver` for WebDriver input; the probe's static server does not ship a testdriver bridge so Chrome's honest observation is recorded as-is.",
		urls: URLS,
		observations,
	};
	writeFileSync(outPath, `${JSON.stringify(payload, null, 2)}\n`);
	console.log(`wrote ${outPath}`);
}

await main();
