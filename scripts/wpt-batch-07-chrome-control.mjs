// Chrome 158 control for WPT expansion batch 07 (handoff-wpt-expansion-plan,
// rev `e4262470e942d456c363f674c6b5eec749845aca`). Serves the eight batch-07
// URLs' vendored WPT source bytes from `harness/dom-wpt/wpt-resources/` and
// `resources/testharness.js` + a minimal collector `testharnessreport.js`
// over a loopback HTTP server, drives Chrome for Testing 158.0.8127.88, and
// records each page's testharness.js rows.
//
// Collected per URL: contentType the Chrome rendered the page as, the ordered
// list of test rows `{name, status, message, stack, index}`, the `done` row
// `{status, message, stack}`, and the elapsed wall-clock millis. `status`
// values are testharness.js's: 0 PASS, 1 FAIL, 2 TIMEOUT, 3 NOTRUN, 4
// PRECONDITION_FAILED; `done.status` is 0 OK, 1 ERROR, 2 TIMEOUT.
//
// Usage: node scripts/wpt-batch-07-chrome-control.mjs [--chrome PATH] [--out PATH]
//   --chrome defaults to the Playwright-cached Chrome for Testing;
//   --out    defaults to harness/dom-wpt/wpt-batch-07.chrome.json.
// Needs playwright-core: PLAYWRIGHT_CORE=/path/to/node_modules/playwright-core
// (default: a sibling payroll-app checkout's node_modules/playwright-core).
import {
	createReadStream,
	readFileSync,
	writeFileSync,
	existsSync,
	statSync,
} from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { dirname, join, resolve, extname } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "..");
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
const chromePath =
	values.chrome ||
	resolve(
		repo,
		".evidence/release-0.8.12/chrome158/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing",
	);
const out = resolve(
	values.out || join(repo, "harness/dom-wpt/wpt-batch-07.chrome.json"),
);
const playwrightCore =
	process.env.PLAYWRIGHT_CORE ||
	resolve(repo, "../../payroll-app/node_modules/playwright-core");
const require = createRequire(import.meta.url);
const { chromium } = require(playwrightCore);

const WPT_REV = "e4262470e942d456c363f674c6b5eec749845aca";
const URLS = [
	"/dom/nodes/Element-firstElementChild-entity.svg",
	"/dom/nodes/Element-firstElementChild-svg.svg",
	"/dom/nodes/Element-lastElementChild-svg.svg",
	"/dom/nodes/Element-nextElementSibling-svg.svg",
	"/dom/nodes/Element-previousElementSibling-svg.svg",
	"/dom/nodes/Element-siblingElement-null-svg.svg",
	"/dom/nodes/MutationObserver-xml-parser.xhtml",
	"/dom/nodes/ProcessingInstruction-escapes-1.xhtml",
];

const RESOURCE_ROOT = join(repo, "harness/dom-wpt/wpt-resources");
const MIME = {
	".svg": "image/svg+xml",
	".xhtml": "application/xhtml+xml",
	".xml": "application/xml",
	".js": "text/javascript",
	".html": "text/html",
};

// The vendored upstream `testharnessreport.js` writes its results into the
// same page's DOM; replace it with a tiny collector that stashes rows on
// `window.__wptResults` so playwright can read them back.
const COLLECTOR = `
(function () {
	const rows = [];
	window.__wptResults = { rows: rows, done: null };
	add_result_callback(function (test) {
		rows.push({
			index: rows.length,
			name: test.name,
			status: test.status,
			message: test.message,
			stack: test.stack,
		});
	});
	add_completion_callback(function (_tests, status) {
		window.__wptResults.done = {
			status: status.status,
			message: status.message,
			stack: status.stack,
		};
	});
})();
`;

function mimeFor(path) {
	return MIME[extname(path)] || "application/octet-stream";
}

function startServer() {
	return new Promise((good, bad) => {
		const server = createServer((req, res) => {
			try {
				let urlPath = req.url.split("?")[0];
				if (urlPath === "/resources/testharnessreport.js") {
					const body = COLLECTOR;
					res.writeHead(200, {
						"content-type": "text/javascript",
						"content-length": Buffer.byteLength(body),
					});
					res.end(body);
					return;
				}
				const fsPath = join(RESOURCE_ROOT, urlPath.replace(/^\/+/, ""));
				if (
					!fsPath.startsWith(RESOURCE_ROOT) ||
					!existsSync(fsPath) ||
					!statSync(fsPath).isFile()
				) {
					res.writeHead(404);
					res.end();
					return;
				}
				res.writeHead(200, { "content-type": mimeFor(fsPath) });
				createReadStream(fsPath).pipe(res);
			} catch (error) {
				res.writeHead(500);
				res.end(String(error));
			}
		});
		server.listen(0, "127.0.0.1", () => good(server));
		server.on("error", bad);
	});
}

async function run() {
	const server = await startServer();
	const { port } = server.address();
	const origin = `http://127.0.0.1:${port}`;
	const browser = await chromium.launch({
		executablePath: chromePath,
		args: ["--force-device-scale-factor=1"],
	});
	const version = await browser.version();
	const started = Date.now();
	const urlResults = [];
	try {
		const ctx = await browser.newContext({
			viewport: { width: 1280, height: 800 },
			deviceScaleFactor: 1,
		});
		const page = await ctx.newPage();
		for (const url of URLS) {
			const t0 = Date.now();
			const target = origin + url;
			const response = await page.goto(target, {
				waitUntil: "domcontentloaded",
				timeout: 15000,
			});
			const contentType =
				(response && response.headers()["content-type"]) || null;
			let result;
			try {
				result = await page.waitForFunction(
					"window.__wptResults && window.__wptResults.done !== null",
					null,
					{ timeout: 10000 },
				);
				result = await page.evaluate("window.__wptResults");
			} catch (_timeout) {
				const partial = await page
					.evaluate("window.__wptResults || null")
					.catch(() => null);
				result = {
					rows: (partial && partial.rows) || [],
					done: { status: 2, message: "wait timeout" },
				};
			}
			urlResults.push({
				url: url,
				contentType: contentType,
				elapsedMs: Date.now() - t0,
				rows: result.rows,
				done: result.done,
			});
		}
	} finally {
		await browser.close().catch(() => {});
		server.close();
	}
	const chromeExecutableSha256 =
		readFileSync(chromePath).length > 0 ? null : null; // sha done in wrapper
	const payload = {
		schema: 1,
		batch: 7,
		wptRevision: WPT_REV,
		chrome158: {
			executablePath: chromePath,
			browserVersion: version,
			playwrightVersion: require(join(playwrightCore, "package.json")).version,
			viewport: { width: 1280, height: 800, deviceScaleFactor: 1 },
			forceDeviceScaleFactor: 1,
		},
		captureStatus: "CAPTURED",
		elapsedTotalMs: Date.now() - started,
		urls: urlResults,
	};
	writeFileSync(out, `${JSON.stringify(payload, null, 2)}\n`);
	console.log(`wrote ${out}`);
}

await run();
