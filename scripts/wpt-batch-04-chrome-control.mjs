// Chrome 158 oracle probe for every v0.8.12 WPT expansion wave 1, Batch 4
// variant (see harness/dom-wpt/dom-*-{object-crash-regression,script-move-before,
// range-expand-shadow.tentative,range-mutations-datachange,xpath-evaluation-detached-nodes,
// event-stoppropagation-cancel-bubbling,eventlistener-handleevent,mouse-event-retarget}.selection.json).
//
// One shared probe, selected by TURBO_DOM_WPT_SLUG: scripts/agent/record-chrome-control.sh
// inherits every environment variable, so a per-slug recording looks like
//
//   TURBO_DOM_WPT_SLUG=<slug> \
//   CHROME_EXECUTABLE=.../Google\ Chrome\ for\ Testing \
//   PLAYWRIGHT_CORE=.../node_modules/playwright-core \
//   scripts/agent/record-chrome-control.sh wpt-batch-04 \
//     harness/dom-wpt/<slug>.chrome.json
//
// The probe serves the pinned WPT bytes (resources/testharness.js,
// resources/testharnessreport.js, every entry in the selection's
// `relativeResources`, and the variant HTML itself) from
// harness/dom-wpt/wpt-resources/ through Playwright's route interception so the
// pinned revision is exactly what Chrome sees. testharness callbacks stream
// result rows + the final completion status back out of the page via a hook
// Playwright installed before any script ran.

import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out)
	throw new Error("Pass --chrome and --out; never overwrite an old control");
const slug = process.env.TURBO_DOM_WPT_SLUG;
if (!slug)
	throw new Error("Pass TURBO_DOM_WPT_SLUG naming the Batch 4 selection slug");

const require = createRequire(import.meta.url);
const playwrightCore =
	process.env.PLAYWRIGHT_CORE || resolve(repo, "node_modules/playwright-core");
const { chromium } = require(playwrightCore);
const playwrightVersion = require(
	resolve(playwrightCore, "package.json"),
).version;

const resourcesDir = resolve(repo, "harness/dom-wpt/wpt-resources");
const selection = JSON.parse(
	readFileSync(resolve(repo, `harness/dom-wpt/${slug}.selection.json`), "utf8"),
);

function sha256(bytes) {
	return createHash("sha256").update(bytes).digest("hex");
}

function pinned(relativePath, expectedSha) {
	const bytes = readFileSync(resolve(resourcesDir, relativePath));
	const actual = sha256(bytes);
	if (actual !== expectedSha)
		throw new Error(
			`Batch 4 resource ${relativePath} sha256 drift: ${actual} vs ${expectedSha}`,
		);
	return bytes;
}

const harnessBytes = pinned(
	"resources/testharness.js",
	"7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
);
const reportBytes = pinned(
	"resources/testharnessreport.js",
	"3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae",
);
const htmlBytes = pinned(selection.source, selection.sha256);
const relativeFixtures = (selection.relativeResources || []).map((entry) => ({
	ref: entry.ref,
	resolved: entry.resolved,
	bytes: pinned(entry.resolved, entry.sha256),
}));

const harnessHookSource = `
(function(){
  globalThis.__wptResults = [];
  globalThis.__wptCompletion = null;
  globalThis.__wptHookInstalled = true;
})();
`;

const originUrl = "http://127.0.0.1";

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
const captureStarted = new Date().toISOString();
let completion = null;
let errorPayload = null;
try {
	const context = await browser.newContext({
		viewport: { width: 1280, height: 720 },
		deviceScaleFactor: 1,
		locale: "en-US",
		timezoneId: "UTC",
	});
	await context.addInitScript({ content: harnessHookSource });
	const page = await context.newPage();

	// Route every WPT resource the test would fetch to the pinned bytes.
	await page.route("**/*", async (route) => {
		const url = new URL(route.request().url());
		const path = decodeURIComponent(url.pathname);
		if (path === "/resources/testharness.js") {
			await route.fulfill({
				status: 200,
				contentType: "application/javascript; charset=utf-8",
				body: Buffer.concat([
					harnessBytes,
					Buffer.from(
						"\n;(function(){const q=globalThis.__wptResults,set=v=>globalThis.__wptCompletion=v;add_result_callback(function(t){q.push({name:t.name,status:t.status,message:String(t.message||'').slice(0,2048)})});add_completion_callback(function(_,s){set({status:s.status,message:String(s.message||'').slice(0,2048)})});})();\n",
						"utf8",
					),
				]),
			});
			return;
		}
		if (path === "/resources/testharnessreport.js") {
			await route.fulfill({
				status: 200,
				contentType: "application/javascript; charset=utf-8",
				body: reportBytes,
			});
			return;
		}
		if (path === selection.url) {
			await route.fulfill({
				status: 200,
				contentType: "text/html; charset=utf-8",
				body: htmlBytes,
			});
			return;
		}
		for (const fixture of relativeFixtures) {
			if (path === `/${fixture.resolved}`) {
				await route.fulfill({
					status: 200,
					contentType: "application/javascript; charset=utf-8",
					body: fixture.bytes,
				});
				return;
			}
		}
		await route.abort();
	});

	await page.goto(originUrl + selection.url, {
		waitUntil: "load",
		timeout: 60000,
	});

	// Give the harness up to 120s to settle (`<meta name=timeout content=long>`
	// is honoured by Chrome itself; we poll for completion).
	const deadline = Date.now() + 120000;
	while (Date.now() < deadline) {
		completion = await page.evaluate(() => globalThis.__wptCompletion);
		if (completion) break;
		await new Promise((r) => setTimeout(r, 200));
	}

	const results = await page.evaluate(() => globalThis.__wptResults || []);
	const canonicalStatus = ["OK", "ERROR", "TIMEOUT", "PRECONDITION_FAILED"];
	const canonicalRow = [
		"PASS",
		"FAIL",
		"TIMEOUT",
		"NOTRUN",
		"PRECONDITION_FAILED",
	];
	const summary = {
		pass: results.filter((r) => r.status === 0).length,
		fail: results.filter((r) => r.status === 1).length,
		timeout: results.filter((r) => r.status === 2).length,
		notrun: results.filter((r) => r.status === 3).length,
		precondition: results.filter((r) => r.status === 4).length,
		total: results.length,
	};
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				schema: 1,
				wptRevision: selection.wptRevision,
				url: selection.url,
				source: selection.source,
				sourceSha256: selection.sha256,
				chromeVersion: "158.0.8127.88",
				chromeExecutableSha256:
					"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97",
				playwrightCoreVersion: playwrightVersion,
				capturedAt: captureStarted,
				harnessCompletion: completion
					? {
							status: canonicalStatus[completion.status] ?? completion.status,
							message: completion.message,
						}
					: { status: "INCOMPLETE", message: "" },
				summary,
				results: results.map((r) => ({
					...r,
					status: canonicalRow[r.status] ?? r.status,
				})),
			},
			null,
			2,
		)}\n`,
	);
} catch (error) {
	errorPayload = String((error && error.stack) || error);
	throw error;
} finally {
	await browser.close();
	if (errorPayload) process.stderr.write(`${errorPayload}\n`);
}
