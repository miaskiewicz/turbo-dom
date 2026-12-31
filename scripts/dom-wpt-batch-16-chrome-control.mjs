// Chrome 158 control for turbo-dom WPT expansion wave 2 — Batch 16.
//
// Eight pinned WPT URLs under dom/traversal and dom/nodes exercising
// cross-realm NodeFilter, iframe-realm TreeWalker, parser-driven
// MutationObserver on document, document.cloneNode(document) + declarative
// shadow roots, and post-insertion step ordering for script/form/meta/custom
// element in a DocumentFragment. All four runtime lanes land as
// UNSUPPORTED; this probe records the real Chrome 158 observation to pin
// against.
//
// Serves the pinned WPT bytes under harness/dom-wpt/wpt-resources/ from a
// MIME-aware static server on 127.0.0.1 and drives the pinned Chrome 158 via
// playwright-core. For the one `.window.html` URL (generated from the pinned
// `.window.js`) the server synthesizes the standard WPT testharness wrapper
// on the fly. For each URL it waits for testharness.js to render its
// `#summary` section plus the `table#results` rows, and records harness
// status + each subtest row (name, status, message).
//
// Usage: node scripts/dom-wpt-batch-16-chrome-control.mjs [--chrome PATH] [--out PATH]
//   --chrome defaults to the playwright-cached Chrome for Testing 158 (as the
//            other 158-era probes do; the wrapper overrides it with the
//            reviewed binary path).
//   --out    defaults to harness/dom-wpt/dom-wpt-batch-16.chrome158.json.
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
	values.out || join(repo, "harness/dom-wpt/dom-wpt-batch-16.chrome158.json"),
);
const playwrightCore =
	process.env.PLAYWRIGHT_CORE ||
	resolve(repo, "../../../../payroll-app/node_modules/playwright-core");
const require = createRequire(import.meta.url);
const { chromium } = require(playwrightCore);
const playwrightVersion = require(join(playwrightCore, "package.json")).version;

const URLS = [
	"/dom/traversal/TreeWalker-acceptNode-filter-cross-realm.html",
	"/dom/traversal/TreeWalker-realm.html",
	"/dom/nodes/MutationObserver-document.html",
	"/dom/nodes/Node-cloneNode-document-allow-declarative-shadow-roots.window.html",
	"/dom/nodes/insertion-removing-steps/Node-append-form-and-script-from-fragment.html",
	"/dom/nodes/insertion-removing-steps/Node-append-meta-referrer-and-script-from-fragment.html",
	"/dom/nodes/insertion-removing-steps/Node-appendChild-script-and-button-from-div.html",
	"/dom/nodes/insertion-removing-steps/Node-appendChild-script-and-custom-from-fragment.html",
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
			let pathname = parsed.pathname;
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
			"turbo-dom WPT batch 16 (8 URLs: cross-realm TreeWalker, parser-driven MutationObserver on document, document.cloneNode + declarative shadow roots, post-insertion script/form/meta/custom from fragment). Harness + per-row status scraped from testharness-rendered #summary + table#results.",
		urls: URLS,
		observations,
	};
	writeFileSync(outPath, `${JSON.stringify(payload, null, 2)}\n`);
	console.log(`wrote ${outPath}`);
}

await main();
