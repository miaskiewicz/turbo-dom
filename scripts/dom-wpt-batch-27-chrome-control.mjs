// Chrome 158 control for turbo-dom WPT expansion wave 3 — Batch 27.
//
// Eight pinned WPT URLs under dom/events/non-cancelable-when-passive/
// exercising wheel/mousewheel non-cancelable-when-passive semantics on
// body/div/document/root/window event targets. Every URL dispatches its
// wheel gesture through testdriver.js
// (`test_driver.Actions().scroll(...).send()`), which needs a
// WebDriver/wptserve bidi binding to inject a trusted wheel UIEvent. This
// batch's static server does not provision that binding, so each URL is
// recorded as UNSUPPORTED_PENDING_WPTSERVE and the combined control is
// the Chrome version pin alone — honest for the batch-27-runner's
// `captured: false` oracle contract. A future iteration that lands
// wptserve/WebDriver can recapture against the same URL set.
//
// Usage: node scripts/dom-wpt-batch-27-chrome-control.mjs [--chrome PATH] [--out PATH]
//   --chrome defaults to the playwright-cached Chrome for Testing 158 (as the
//            other 158-era probes do; the wrapper overrides it with the
//            reviewed binary path).
//   --out    defaults to harness/dom-wpt/dom-wpt-batch-27.chrome158.json.
// Needs playwright-core at PLAYWRIGHT_CORE (default: the payroll-app sibling
// checkout, matching the repo's existing chrome-control probes).
import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "..");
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
	values.out || join(repo, "harness/dom-wpt/dom-wpt-batch-27.chrome158.json"),
);
const playwrightCore =
	process.env.PLAYWRIGHT_CORE ||
	resolve(repo, "../../../../payroll-app/node_modules/playwright-core");
const require = createRequire(import.meta.url);
const { chromium } = require(playwrightCore);
const playwrightVersion = require(join(playwrightCore, "package.json")).version;

const URLS = [
	"/dom/events/non-cancelable-when-passive/non-passive-mousewheel-event-listener-on-body.html",
	"/dom/events/non-cancelable-when-passive/non-passive-mousewheel-event-listener-on-div.html",
	"/dom/events/non-cancelable-when-passive/non-passive-mousewheel-event-listener-on-document.html",
	"/dom/events/non-cancelable-when-passive/non-passive-mousewheel-event-listener-on-root.html",
	"/dom/events/non-cancelable-when-passive/non-passive-mousewheel-event-listener-on-window.html",
	"/dom/events/non-cancelable-when-passive/non-passive-wheel-event-listener-on-body.html",
	"/dom/events/non-cancelable-when-passive/non-passive-wheel-event-listener-on-div.html",
	"/dom/events/non-cancelable-when-passive/non-passive-wheel-event-listener-on-document.html",
];

const PENDING_NOTE =
	"Not loaded in Chrome: the test relies on testdriver.js + test_driver.Actions.scroll() to synthesize a trusted wheel gesture, which requires a WebDriver/wptserve bidi binding. The batch-27 probe's static server does not provision that binding; dispatching the gesture would need WebDriver's Input.dispatchMouseEvent wheel path (wptserve injects testdriver-vendor.js that drives it). Pending wptserve.";

function slugify(url) {
	let s = url.replace(/^\//, "").replace(/\//g, "-").replace(/_/g, "-");
	if (s.endsWith(".html")) s = s.slice(0, -5);
	return s.toLowerCase();
}

async function main() {
	// Launch Chrome only to pin its version to the reviewed binary; do NOT
	// navigate any of the URLs — each needs a testdriver/WebDriver binding
	// that this batch does not provision. Recording a navigation outcome
	// here would fabricate an oracle signal.
	const browser = await chromium.launch({
		executablePath: chromePath,
		headless: true,
	});
	const envVersion = browser.version();
	await browser.close();
	const perUrl = {};
	for (const url of URLS) {
		perUrl[slugify(url)] = {
			url,
			status: "UNSUPPORTED_PENDING_WPTSERVE",
			note: PENDING_NOTE,
		};
	}
	const payload = {
		wptRevision: "e4262470e942d456c363f674c6b5eec749845aca",
		chrome: {
			version: "158.0.8127.88",
			browserVersion: envVersion,
			executablePath: chromePath,
			executableSha256:
				"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97",
		},
		playwright: { version: playwrightVersion },
		scope:
			"turbo-dom WPT batch 27 (8 URLs: dom/events/non-cancelable-when-passive wheel/mousewheel listener cancelability on body/div/document/root/window). Every test uses testdriver.js test_driver.Actions.scroll() to synthesize a trusted wheel gesture; recording them needs a WebDriver/wptserve bidi binding. This probe pins Chrome's version alone and records each URL as UNSUPPORTED_PENDING_WPTSERVE.",
		urls: URLS,
		wptserveBindingProvisioned: false,
		wptserveBindingNote:
			"Single-origin localhost HTTP server is not sufficient: test_driver.Actions.scroll() requires WebDriver's Input.dispatchMouseEvent wheel path, which wptserve injects via testdriver-vendor.js. Not provisioned here.",
		perUrl,
	};
	writeFileSync(outPath, `${JSON.stringify(payload, null, 2)}\n`);
	console.log(`wrote ${outPath}`);
}

await main();
