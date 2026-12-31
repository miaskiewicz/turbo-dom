// Independent WPT batch 15 Chrome 158 oracle. Serves the sealed WPT source
// tree at harness/dom-wpt/wpt-resources/ over a single localhost origin
// and runs each URL in Chrome 158 via Playwright, capturing testharness
// completion events. URLs that require wptserve multi-origin substitution
// or .window.js synthesis are honestly recorded as
// UNSUPPORTED_PENDING_WPTSERVE (the batch does not provision wptserve).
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

// The 8 batch-15 URLs. All are plain-HTML testharness pages that need no
// wptserve substitution or .window.js wrapping.
const URLS = [
	{
		url: "/dom/nodes/remove-and-adopt-thcrash.html",
		slug: "dom-nodes-remove-and-adopt-thcrash",
		needsWptserve: false,
	},
	{
		url: "/dom/ranges/Range-cloneContents.html",
		slug: "dom-ranges-range-clonecontents",
		needsWptserve: false,
	},
	{
		url: "/dom/ranges/Range-deleteContents.html",
		slug: "dom-ranges-range-deletecontents",
		needsWptserve: false,
	},
	{
		url: "/dom/ranges/Range-extractContents-dynamic-end.html",
		slug: "dom-ranges-range-extractcontents-dynamic-end",
		needsWptserve: false,
	},
	{
		url: "/dom/ranges/Range-extractContents.html",
		slug: "dom-ranges-range-extractcontents",
		needsWptserve: false,
	},
	{
		url: "/dom/ranges/Range-insertNode.html",
		slug: "dom-ranges-range-insertnode",
		needsWptserve: false,
	},
	{
		url: "/dom/ranges/Range-surroundContents.html",
		slug: "dom-ranges-range-surroundcontents",
		needsWptserve: false,
	},
	{
		url: "/dom/traversal/TreeWalker-acceptNode-filter-cross-realm-null-browsing-context.html",
		slug: "dom-traversal-treewalker-acceptnode-filter-cross-realm-null-browsing-context",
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
// it arms before testharness.js loads. The timeout is generous because
// Range-* suites emit hundreds of subtests.
const HARNESS_HOOK = `
(() => {
  window.__wptResult = new Promise((resolve) => {
    window.addEventListener('load', () => {
      let settled = false;
      const done = (payload) => { if (!settled) { settled = true; resolve(payload); } };
      if (typeof add_completion_callback === 'function') {
        add_completion_callback((tests, status) => {
          done({ ok: true, tests: tests.map(t => ({ name: t.name, status: t.status, message: t.message })), status: { status: status.status, message: status.message }});
        });
      }
      setTimeout(() => done({ ok: false, timeout: true, note: 'no completion callback fired within 180s' }), 180000);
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
		let crashed = false;
		page.on("crash", () => {
			crashed = true;
		});
		let navError = null;
		try {
			await page.goto(origin + entry.url, { waitUntil: "load" });
		} catch (e) {
			navError = String(e?.message || e);
		}
		if (navError || crashed) {
			perUrl[entry.slug] = {
				url: entry.url,
				status: crashed ? "CRASH" : "ERROR",
				note: crashed ? "renderer crashed" : `Navigation failed: ${navError}`,
				console: consoleLines.slice(0, 20),
			};
			await context.close();
			continue;
		}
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
			const subFailed = subtests.some((t) => t.status !== 0);
			const harnessFailed = harnessStatus != null && harnessStatus.status !== 0;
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
			batch: 15,
			wptRevision: "e4262470e942d456c363f674c6b5eec749845aca",
			chrome: {
				version: pin.version,
				executableSha256: pin.executable_sha256,
			},
			wptserveBindingProvisioned: false,
			wptserveBindingNote:
				"Single-origin localhost HTTP server; .sub.html multi-origin substitution and .window.js synthesis are NOT performed. URLs needing them stay UNSUPPORTED_PENDING_WPTSERVE.",
			perUrl,
		},
		null,
		2,
	)}\n`,
);
console.log(values.out);
