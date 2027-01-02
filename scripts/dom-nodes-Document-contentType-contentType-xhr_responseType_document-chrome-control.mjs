import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { extname } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

// WPT batch 5 Chrome 158 oracle probe for /dom-nodes-Document-contentType-contentType-xhr_responseType_document/.
// Hashed by scripts/agent/chrome-oracle-probes.json. Runs the pinned
// Chrome 158 (sha256 61c256bd…) through playwright-core against the
// sealed wpt-resources tree and captures testharness status + tests.

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw new Error("Pass --chrome, --out, and PLAYWRIGHT_CORE");
const hash = (data) => createHash("sha256").update(data).digest("hex");
const executableSha256 = hash(readFileSync(values.chrome));
if (
	executableSha256 !==
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
)
	throw new Error("Chrome pin mismatch");

const REPO = fileURLToPath(new URL("..", import.meta.url));
const WPT = `${REPO}harness/dom-wpt/wpt-resources`;
const URL_PATH =
	"/dom/nodes/Document-contentType/contentType/xhr_responseType_document.html";
const SLUG =
	"dom-nodes-Document-contentType-contentType-xhr_responseType_document";
const EXTRA_DEPS = [
	"dom/nodes/Document-contentType/contentType/xhr_responseType_document.html",
	"dom/nodes/Document-contentType/resources/blob.xml",
];
const TIMEOUT_MS = 30000;

// Deps the test shell always loads.
const SHARED_DEPS = [
	"resources/testharness.js",
	"resources/testharnessreport.js",
];

const MIME = {
	".html": "text/html; charset=utf-8",
	".js": "application/javascript; charset=utf-8",
	".xml": "application/xml; charset=utf-8",
	".css": "text/css; charset=utf-8",
	".png": "image/png",
};

function mapServedPath(path) {
	// URL_PATH -> the test source file. Deps are served by their WPT path.
	if (path === URL_PATH) return EXTRA_DEPS[0];
	const stripped = path.replace(/^\//, "");
	if ([...SHARED_DEPS, ...EXTRA_DEPS].includes(stripped)) return stripped;
	// XHR from Document-contentType/contentType/xhr_responseType_document.html
	// resolves "../resources/blob.xml" against the test URL path. Serve it
	// from the test's sibling resources/ dir.
	if (path === "/dom/nodes/Document-contentType/resources/blob.xml")
		return "dom/nodes/Document-contentType/resources/blob.xml";
	return null;
}

async function serveResources() {
	const server = createServer((req, res) => {
		const u = new URL(req.url, "http://localhost");
		const rel = mapServedPath(u.pathname);
		if (!rel) {
			res.statusCode = 404;
			res.end(`not sealed: ${u.pathname}`);
			return;
		}
		try {
			const bytes = readFileSync(`${WPT}/${rel}`);
			res.setHeader(
				"Content-Type",
				MIME[extname(rel)] ?? "application/octet-stream",
			);
			res.setHeader("Cache-Control", "no-store");
			res.end(bytes);
		} catch (e) {
			res.statusCode = 500;
			res.end(String(e));
		}
	});
	await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
	return server;
}

const require_ = createRequire(import.meta.url);
const { chromium } = require_(process.env.PLAYWRIGHT_CORE);
if (chromium.name?.() && chromium.name() !== "chromium")
	throw new Error("not chromium");

const server = await serveResources();
const port = server.address().port;
const origin = `http://127.0.0.1:${port}`;

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
});
if (browser.version() !== "158.0.8127.88")
	throw new Error(`Chrome version mismatch: ${browser.version()}`);

let outcome;
try {
	const context = await browser.newContext();
	const page = await context.newPage();
	const log = [];
	page.on("console", (m) => log.push(`[console.${m.type()}] ${m.text()}`));
	page.on("pageerror", (e) => log.push(`[pageerror] ${e.stack ?? e.message}`));
	page.on("request", (r) => log.push(`[request] ${r.method()} ${r.url()}`));
	page.on("response", (r) => log.push(`[response] ${r.status()} ${r.url()}`));

	await context.addInitScript(() => {
		const w = window;
		w.__turbo_dom_batch05_result__ = null;
		const install = () => {
			if (!w.add_completion_callback) return false;
			w.add_completion_callback((tests, harness) => {
				w.__turbo_dom_batch05_result__ = {
					harness: { status: harness.status, message: harness.message ?? null },
					tests: tests.map((t) => ({
						name: t.name,
						status: t.status,
						message: t.message ?? null,
						stack: t.stack ?? null,
					})),
				};
			});
			return true;
		};
		if (!install()) {
			const t = setInterval(() => {
				if (install()) clearInterval(t);
			}, 10);
			setTimeout(() => clearInterval(t), 5000);
		}
	});

	try {
		await page.goto(`${origin}${URL_PATH}`, {
			waitUntil: "load",
			timeout: TIMEOUT_MS,
		});
		const result = await page.waitForFunction(
			() => window.__turbo_dom_batch05_result__,
			null,
			{ timeout: TIMEOUT_MS },
		);
		outcome = await result.jsonValue();
	} catch (e) {
		outcome = { error: String(e), log };
	}

	const HARNESS = {
		0: "OK",
		1: "ERROR",
		2: "TIMEOUT",
		3: "PRECONDITION_FAILED",
	};
	const TEST = {
		0: "PASS",
		1: "FAIL",
		2: "TIMEOUT",
		3: "NOTRUN",
		4: "PRECONDITION_FAILED",
	};

	let status = "ERROR";
	let harnessOut = null;
	let testsOut = [];
	if (outcome && outcome.harness) {
		harnessOut = {
			status: outcome.harness.status,
			message: outcome.harness.message,
			label: HARNESS[outcome.harness.status] ?? String(outcome.harness.status),
		};
		status = harnessOut.label;
		testsOut = outcome.tests.map((t) => ({
			name: t.name,
			status: t.status,
			statusLabel: TEST[t.status] ?? String(t.status),
			message: t.message,
			stack: t.stack,
		}));
	}

	const body = {
		schema: "dom-wpt/chrome/1",
		slug: SLUG,
		url: URL_PATH,
		wptRevision: "e4262470e942d456c363f674c6b5eec749845aca",
		capturedAt: new Date().toISOString(),
		chrome: {
			version: "158.0.8127.88",
			executable: values.chrome,
			executableSha256,
			pinOracleProbes: "scripts/agent/chrome-oracle-probes.json",
			pinnedMetadata: "scripts/agent/chrome-oracle-pin.json",
		},
		wptserveBindingProvisioned: false,
		status,
		harness: harnessOut,
		tests: testsOut,
		note:
			outcome?.error ??
			"testharness status captured via add_completion_callback over a localhost httpd serving the sealed wpt-resources tree",
	};
	writeFileSync(values.out, `${JSON.stringify(body, null, 2)}\n`);
} finally {
	await browser.close();
	server.close();
}
