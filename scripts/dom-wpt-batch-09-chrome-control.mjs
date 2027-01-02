// Independent WPT batch 9 Chrome 158 oracle. Serves the sealed WPT source
// tree at harness/dom-wpt/wpt-resources/ over a single localhost origin
// and runs each URL in Chrome 158 via Playwright, capturing testharness
// completion events. URLs that require wptserve multi-origin substitution
// or .window.js synthesis are honestly recorded as UNSUPPORTED_PENDING_WPTSERVE
// (the batch does not provision wptserve).
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { extname, join, resolve as presolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw Error("Pass --chrome, --out, PLAYWRIGHT_CORE");

const repo = presolve(fileURLToPath(import.meta.url), "../..");
const pin = JSON.parse(
	readFileSync(join(repo, "scripts/agent/chrome-oracle-pin.json")),
);
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
if (sha256(readFileSync(values.chrome)) !== pin.executable_sha256)
	throw Error("Chrome hash differs");

const wptRoot = join(repo, "harness/dom-wpt/wpt-resources");

// The 8 batch-9 URLs. Each knows whether wptserve is required (multi-origin
// .sub.html substitution or .window.js meta-harness synthesis).
const URLS = [
	{
		url: "/dom/events/EventListener-handleEvent-cross-realm.html",
		slug: "dom-events-eventlistener-handleevent-cross-realm",
		needsWptserve: false,
	},
	{
		url: "/dom/events/EventListener-incumbent-global-1.sub.html",
		slug: "dom-events-eventlistener-incumbent-global-1.sub",
		needsWptserve: true,
		reason:
			"wptserve multi-origin substitution ({{domains[www1|www2]}}, {{ports[http][0]}}) + document.domain relaxation",
	},
	{
		url: "/dom/events/EventListener-incumbent-global-2.sub.html",
		slug: "dom-events-eventlistener-incumbent-global-2.sub",
		needsWptserve: true,
		reason: "same multi-origin provisioning as -1.sub.html",
	},
	{
		url: "/dom/events/event-global-extra.window.html",
		slug: "dom-events-event-global-extra.window",
		needsWptserve: true,
		reason:
			".window.js -> .window.html meta-harness synthesis (wptserve wraps the JS in testharness.js + <script>)",
	},
	{
		url: "/dom/events/event-global-is-still-set-when-coercing-beforeunload-result.html",
		slug: "dom-events-event-global-is-still-set-when-coercing-beforeunload-result",
		needsWptserve: false,
	},
	{
		url: "/dom/events/event-global-is-still-set-when-reporting-exception-onerror.html",
		slug: "dom-events-event-global-is-still-set-when-reporting-exception-onerror",
		needsWptserve: false,
	},
	{
		url: "/dom/events/event-listener-not-fully-active-adopted-node.html",
		slug: "dom-events-event-listener-not-fully-active-adopted-node",
		needsWptserve: false,
	},
	{
		url: "/dom/events/event-listener-not-fully-active-callback.html",
		slug: "dom-events-event-listener-not-fully-active-callback",
		needsWptserve: false,
	},
];

const MIME = {
	".html": "text/html; charset=utf-8",
	".js": "application/javascript; charset=utf-8",
	".json": "application/json",
	".css": "text/css; charset=utf-8",
};

// Capture testharness completion. Injected into every page as init script so
// it arms before testharness.js loads.
const HARNESS_HOOK = `
(() => {
  window.__wptResult = new Promise((resolve) => {
    window.addEventListener('load', () => {
      let settled = false;
      const done = (payload) => { if (!settled) { settled = true; resolve(payload); } };
      // testharness emits add_completion_callback on the top page.
      if (typeof add_completion_callback === 'function') {
        add_completion_callback((tests, status) => {
          done({ ok: true, tests: tests.map(t => ({ name: t.name, status: t.status, message: t.message })), status: { status: status.status, message: status.message }});
        });
      }
      // Fallback: wait up to 10s for completion.
      setTimeout(() => done({ ok: false, timeout: true, note: 'no completion callback fired within 10s' }), 10000);
    }, { once: true });
  });
})();
`;

const server = createServer((req, res) => {
	let path = decodeURIComponent((req.url || "/").split("?")[0]);
	if (path === "/") path = "/index.html";
	const abs = join(wptRoot, path);
	if (!abs.startsWith(wptRoot)) {
		res.writeHead(403);
		res.end("forbidden");
		return;
	}
	try {
		const buf = readFileSync(abs);
		res.writeHead(200, {
			"content-type": MIME[extname(abs)] || "application/octet-stream",
		});
		res.end(buf);
	} catch {
		res.writeHead(404);
		res.end("not found");
	}
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const port = server.address().port;
const origin = `http://127.0.0.1:${port}`;

const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
let browser;
const perUrl = {};
try {
	browser = await chromium.launch({
		executablePath: values.chrome,
		headless: true,
		args: ["--use-mock-keychain", "--password-store=basic"],
	});
	if (browser.version() !== pin.version) throw Error("Chrome version differs");

	for (const entry of URLS) {
		if (entry.needsWptserve) {
			perUrl[entry.slug] = {
				url: entry.url,
				status: "UNSUPPORTED_PENDING_WPTSERVE",
				note: `Not loaded in Chrome: ${entry.reason}. wptserve binding is not provisioned by this batch.`,
			};
			continue;
		}
		const context = await browser.newContext();
		await context.addInitScript(HARNESS_HOOK);
		const page = await context.newPage();
		const consoleLines = [];
		page.on("console", (m) => consoleLines.push(`${m.type()}: ${m.text()}`));
		let navError = null;
		try {
			await page.goto(origin + entry.url, { waitUntil: "load" });
		} catch (e) {
			navError = String(e?.message || e);
		}
		if (navError) {
			perUrl[entry.slug] = {
				url: entry.url,
				status: "ERROR",
				note: `Navigation failed: ${navError}`,
				console: consoleLines.slice(0, 20),
			};
		} else {
			let result = null;
			try {
				result = await page.evaluate(() => window.__wptResult);
			} catch (e) {
				result = { ok: false, note: `evaluate failed: ${e?.message || e}` };
			}
			let status;
			let subtests = [];
			let harnessStatus = null;
			if (result?.ok) {
				subtests = result.tests || [];
				harnessStatus = result.status || null;
				// Map raw testharness statuses: all 0 -> PASS, any non-0 -> FAIL,
				// harness-level non-0 -> ERROR, 0 subtests + harness 0 -> PASS.
				const subFailed = subtests.some((t) => t.status !== 0);
				const harnessFailed =
					harnessStatus != null && harnessStatus.status !== 0;
				if (harnessFailed) status = "ERROR";
				else if (subFailed) status = "FAIL";
				else status = "PASS";
			} else {
				status = result?.timeout ? "TIMEOUT" : "ERROR";
			}
			perUrl[entry.slug] = {
				url: entry.url,
				status,
				subtests,
				harnessStatus,
				console: consoleLines.slice(0, 20),
			};
		}
		await context.close();
	}
} finally {
	await browser?.close();
	await new Promise((resolve) => server.close(resolve));
}

writeFileSync(
	values.out,
	`${JSON.stringify(
		{
			schema: "dom-wpt/chrome-oracle/1",
			batch: 9,
			wptRevision: "e4262470e942d456c363f674c6b5eec749845aca",
			chrome: {
				version: browser ? "158.0.8127.88" : null,
				executableSha256: pin.executable_sha256,
			},
			wptserveBindingProvisioned: false,
			wptserveBindingNote:
				"Single-origin localhost HTTP server; .sub.html multi-origin substitution + .window.js synthesis are NOT performed. URLs needing wptserve stay UNSUPPORTED_PENDING_WPTSERVE.",
			perUrl,
		},
		null,
		2,
	)}\n`,
);
console.log(values.out);
