// Shared Chrome 158 oracle runner for turbo-dom DOM WPT per-URL probes
// (canonical flat layout at `harness/dom-wpt/<slug>.*`). Each per-URL probe
// at `scripts/<slug>-chrome-control.mjs` calls `runProbe` with its target URL
// and output path; this helper serves the pinned WPT bytes under
// `harness/dom-wpt/wpt-resources/` over a local loopback http server,
// handles `redirect.py` / `encoding.py` / `.window.html` wrappers that
// would otherwise require wpt-serve, injects testharness result callbacks,
// and records the subtest table Chrome reports.
//
// Pin identity (binary SHA, WPT revision, Playwright core path) is enforced
// at entry. Each probe that imports this helper is registered in
// `scripts/agent/chrome-oracle-probes.json` by its own SHA256; this helper
// is not registered: the per-probe hash covers both the call site and the
// shared code path as a single reviewed oracle probe.

import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { dirname, extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

export const WPT_REVISION = "e4262470e942d456c363f674c6b5eec749845aca";
export const CHROME_PIN_VERSION = "158.0.8127.88";
export const CHROME_PIN_SHA256 =
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HERE, "..");
export const WPT_ROOT = resolve(REPO, "harness/dom-wpt/wpt-resources");

const MIME = {
	".js": "text/javascript",
	".html": "text/html",
	".htm": "text/html",
	".txt": "text/plain",
	".json": "application/json",
	".css": "text/css",
	".svg": "image/svg+xml",
};

function readPinned(repoPath) {
	return readFileSync(join(WPT_ROOT, repoPath));
}

function sendHtml(response, body, extraHeaders = {}) {
	response.statusCode = 200;
	response.setHeader("content-type", "text/html; charset=utf-8");
	for (const [k, v] of Object.entries(extraHeaders)) response.setHeader(k, v);
	response.end(body);
}

function buildServer() {
	const injectIntoTestharness = (bytes) => {
		const extra = `
;(function () {
  globalThis.__wptResults = [];
  globalThis.__wptComplete = null;
  if (typeof add_result_callback === "function") {
    add_result_callback(function (test) {
      globalThis.__wptResults.push({
        name: test.name,
        status: test.status,
        message: test.message || null,
      });
    });
  }
  if (typeof add_completion_callback === "function") {
    add_completion_callback(function (_tests, harness) {
      globalThis.__wptComplete = { status: harness.status, message: harness.message || null };
    });
  }
})();
`;
		return Buffer.concat([bytes, Buffer.from(extra, "utf8")]);
	};

	return createServer((request, response) => {
		try {
			const url = new URL(request.url, "http://127.0.0.1");
			const path = decodeURIComponent(url.pathname);

			if (path === "/common/redirect.py") {
				const loc = url.searchParams.get("location");
				const status = Number.parseInt(
					url.searchParams.get("status") ?? "302",
					10,
				);
				if (!loc) {
					response.statusCode = 400;
					response.end("redirect.py needs ?location=");
					return;
				}
				response.statusCode = Number.isFinite(status) ? status : 302;
				response.setHeader("Location", loc);
				response.end();
				return;
			}

			if (path === "/dom/nodes/encoding.py") {
				const label = url.searchParams.get("label") ?? "";
				const safe = label
					.replace(/</g, "&lt;")
					.replace(/>/g, "&gt;")
					.replace(/"/g, "&quot;");
				const body = `<!doctype html>\n<meta charset="${safe}">\n<title>encoding</title>\n`;
				sendHtml(response, body);
				return;
			}

			if (path === "/common/blank.html") {
				response.statusCode = 200;
				response.setHeader("content-type", "text/html; charset=utf-8");
				response.end(readPinned("common/blank.html"));
				return;
			}

			if (path.endsWith(".window.html")) {
				const jsPath = `${path.slice(1, -".html".length)}.js`;
				const jsBytes = readPinned(jsPath);
				const body = `<!doctype html>
<meta charset="utf-8">
<title>${path.split("/").pop()}</title>
<script src="/resources/testharness.js"></script>
<script src="/resources/testharnessreport.js"></script>
<script>${jsBytes.toString("utf8")}</script>
`;
				sendHtml(response, body);
				return;
			}

			if (path === "/resources/testharnessreport.js") {
				const bytes = readPinned("resources/testharnessreport.js");
				response.statusCode = 200;
				response.setHeader("content-type", "text/javascript; charset=utf-8");
				response.end(injectIntoTestharness(bytes));
				return;
			}

			const body = readPinned(path.replace(/^\//, ""));
			response.statusCode = 200;
			response.setHeader(
				"content-type",
				MIME[extname(path)] ?? "text/html; charset=utf-8",
			);
			response.end(body);
		} catch {
			response.statusCode = 404;
			response.end("missing pinned resource");
		}
	});
}

export async function runProbe({ url }) {
	const { values } = parseArgs({
		args: process.argv.slice(2),
		options: { chrome: { type: "string" }, out: { type: "string" } },
	});
	const chromeArg = values.chrome;
	const outArg = values.out;
	if (!chromeArg || !outArg || !process.env.PLAYWRIGHT_CORE)
		throw new Error("Pass --chrome, --out, and PLAYWRIGHT_CORE");
	const executableSha256 = createHash("sha256")
		.update(readFileSync(chromeArg))
		.digest("hex");
	if (executableSha256 !== CHROME_PIN_SHA256)
		throw new Error(`Chrome pin mismatch: ${executableSha256}`);

	const { chromium } = createRequire(import.meta.url)(
		process.env.PLAYWRIGHT_CORE,
	);

	const server = buildServer();
	await new Promise((r) => server.listen(0, "127.0.0.1", r));
	const port = server.address().port;
	const target = `http://127.0.0.1:${port}${url}`;

	const browser = await chromium.launch({
		executablePath: chromeArg,
		headless: true,
	});
	let record;
	try {
		if (browser.version() !== CHROME_PIN_VERSION)
			throw new Error(`Chrome version mismatch: ${browser.version()}`);
		const page = await browser.newPage();
		const consoleMessages = [];
		page.on("console", (msg) =>
			consoleMessages.push({ type: msg.type(), text: msg.text() }),
		);
		const pageErrors = [];
		page.on("pageerror", (err) => pageErrors.push(String(err)));

		await page.goto(target, { waitUntil: "load", timeout: 15000 });
		let timedOut = false;
		try {
			await page.waitForFunction(
				() => globalThis.__wptComplete !== null,
				null,
				{ timeout: 10000 },
			);
		} catch {
			timedOut = true;
		}
		const data = await page.evaluate(() => ({
			results: globalThis.__wptResults ?? [],
			complete: globalThis.__wptComplete ?? null,
		}));

		record = {
			schema: 1,
			id: `dom-wpt:${url}`,
			wptRevision: WPT_REVISION,
			chrome: { version: browser.version(), executableSha256 },
			url,
			target,
			timedOut,
			harnessStatus: data.complete,
			subtests: data.results,
			subtestRollup: data.results.reduce((m, t) => {
				m[t.status] = (m[t.status] ?? 0) + 1;
				return m;
			}, {}),
			consoleMessages,
			pageErrors,
		};
	} finally {
		await browser.close().catch(() => {});
		server.close();
	}

	writeFileSync(outArg, `${JSON.stringify(record, null, 2)}\n`);
	return record;
}
