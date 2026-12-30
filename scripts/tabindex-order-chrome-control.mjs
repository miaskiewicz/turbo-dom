// Chrome 158 control for turbo-dom-layout's `LayoutSnapshot::tab_order`
// (miaskiewicz/turbo-dom#670): for each case document, record the actual
// Tab-key traversal sequence Chrome walks under keyboard focus. Each stop
// is reported as the focused element's `data-sid`, so the Rust integration
// test replays the same cases and asserts `LayoutSnapshot::tab_order()`
// returns the same sids in the same order.
//
// Chrome's sequential focus navigation order (HTML spec, implemented in
// Blink's `FocusController`): positive-tabindex elements first, sorted by
// ascending tabindex and then by document order, then zero-tabindex and
// naturally focusable elements in document order. `tabindex=-1` is
// excluded (reachable only programmatically, never by Tab). Disabled and
// inert elements are excluded. Hidden inputs are not focusable.
//
// Each case is one offline document (viewport 1024x768, device scale
// factor 1). The document supplied to Chrome is
// `<!doctype html><html><body>${html}</body></html>` verbatim; its payload
// sha256 is recorded in the fixture so the Rust test can rebuild the same
// bytes without re-trusting the probe source after a review.
//
// Usage: node scripts/tabindex-order-chrome-control.mjs \
//          --chrome /path/to/Google\ Chrome\ for\ Testing \
//          --out    crates/turbo-dom-layout/tests/fixtures/tabindex_order_chrome158.json
//
// PLAYWRIGHT_CORE picks a playwright-core install; defaults to the
// payroll-app sibling.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const here = fileURLToPath(new URL("./", import.meta.url));
const repo = resolve(here, "..");
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
const chromePath = values.chrome || process.env.CHROME_EXECUTABLE;
if (!chromePath) {
	throw new Error(
		"pass --chrome /path/to/Chrome 158 (or set CHROME_EXECUTABLE)",
	);
}
const out = resolve(
	values.out ||
		resolve(
			repo,
			"crates/turbo-dom-layout/tests/fixtures/tabindex_order_chrome158.json",
		),
);
const playwrightCore =
	process.env.PLAYWRIGHT_CORE ||
	resolve(repo, "../payroll-app/node_modules/playwright-core");
const require = createRequire(import.meta.url);
const { chromium } = require(playwrightCore);
const playwrightVersion = require(`${playwrightCore}/package.json`).version;

const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");

// Cases must stay self-contained plain HTML (no scripts, no external
// resources). `data-sid=<n>` is the stable identity the Rust snapshot's
// `SourceIdentity.id` also carries.
const cases = [
	{
		id: "positive-ascending-tabindex",
		html:
			`<button data-sid="1" tabindex="3">a</button>` +
			`<button data-sid="2" tabindex="1">b</button>` +
			`<button data-sid="3" tabindex="2">c</button>`,
	},
	{
		id: "tabindex-equal-doc-order-tiebreak",
		html:
			`<button data-sid="1" tabindex="1">a</button>` +
			`<button data-sid="2" tabindex="1">b</button>` +
			`<button data-sid="3" tabindex="1">c</button>`,
	},
	{
		id: "zero-tabindex-doc-order",
		html:
			`<button data-sid="1">a</button>` +
			`<button data-sid="2" tabindex="0">b</button>` +
			`<button data-sid="3">c</button>`,
	},
	{
		id: "positive-then-zero",
		html:
			`<button data-sid="1">first-in-doc</button>` +
			`<button data-sid="2" tabindex="1">positive</button>` +
			`<button data-sid="3">third-in-doc</button>`,
	},
	{
		id: "tabindex-negative-excluded",
		html:
			`<button data-sid="1">a</button>` +
			`<button data-sid="2" tabindex="-1">skip</button>` +
			`<button data-sid="3">c</button>`,
	},
	{
		id: "naturally-focusable-mix",
		html:
			`<a data-sid="1" href="#x">link</a>` +
			`<button data-sid="2">btn</button>` +
			`<input data-sid="3">` +
			`<select data-sid="4"><option>o</option></select>` +
			`<textarea data-sid="5"></textarea>`,
	},
	{
		id: "disabled-controls-excluded",
		html:
			`<button data-sid="1">ok</button>` +
			`<button data-sid="2" disabled>skip</button>` +
			`<input data-sid="3" disabled>` +
			`<button data-sid="4">end</button>`,
	},
	{
		id: "inert-section-excluded",
		html:
			`<button data-sid="1">before</button>` +
			`<section inert>` +
			`<button data-sid="2">skip-a</button>` +
			`<input data-sid="3">` +
			`</section>` +
			`<button data-sid="4">after</button>`,
	},
	{
		id: "details-summary-focusable",
		html:
			`<button data-sid="1">before</button>` +
			`<details data-sid="2"><summary data-sid="3">summary</summary><p>body</p></details>` +
			`<button data-sid="4">after</button>`,
	},
	{
		id: "contenteditable-focusable",
		html:
			`<button data-sid="1">before</button>` +
			`<div data-sid="2" contenteditable="true">edit</div>` +
			`<div data-sid="3" contenteditable="false">static</div>` +
			`<button data-sid="4">after</button>`,
	},
	{
		id: "audio-video-with-controls",
		html:
			`<button data-sid="1">before</button>` +
			`<audio data-sid="2" controls></audio>` +
			`<video data-sid="3" controls></video>` +
			`<audio data-sid="4"></audio>` +
			`<button data-sid="5">after</button>`,
	},
	{
		id: "anchor-without-href-not-focusable",
		html:
			`<a data-sid="1">no-href</a>` +
			`<a data-sid="2" href="#y">with-href</a>` +
			`<input data-sid="3" type="hidden">` +
			`<button data-sid="4">end</button>`,
	},
];

const casesPayload = JSON.stringify(cases);
const browser = await chromium.launch({
	executablePath: chromePath,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const version = browser.version();
	if (!version.startsWith("158.")) {
		throw new Error(`Expected Chromium 158.x, got ${version}`);
	}
	const context = await browser.newContext({
		viewport: { width: 1024, height: 768 },
		deviceScaleFactor: 1,
	});
	await context.setOffline(true);
	const page = await context.newPage();
	const rows = [];
	for (const input of cases) {
		const document = `<!doctype html><html><body>${input.html}</body></html>`;
		await page.setContent(document);
		// Blur any initial focus and tab through the document. Each Tab moves to
		// the next focusable, following Chrome's Tab/Shift-Tab order. A stop may
		// land inside a UA shadow root (audio/video controls); we walk up to find
		// the host element's `data-sid` and dedupe consecutive hits. The walk
		// terminates when focus wraps back to `<body>`/`<html>` (end of
		// document's focus cycle) or after a cap of 200 presses.
		await page.evaluate(() => {
			if (document.activeElement && document.activeElement !== document.body) {
				document.activeElement.blur();
			}
		});
		const sids = [];
		let lastSid = null;
		for (let step = 0; step < 200; step += 1) {
			await page.keyboard.press("Tab");
			const info = await page.evaluate(() => {
				const el = document.activeElement;
				if (!el || el === document.body || el === document.documentElement) {
					return { sid: null, wrapped: true };
				}
				// Walk up out of any (user-agent) shadow root to the hosting element
				// with `data-sid`; `getRootNode()?.host` steps past a shadow root.
				for (
					let cur = el;
					cur;
					cur = cur.parentElement ?? cur.getRootNode?.()?.host
				) {
					if (!cur.getAttribute) continue;
					const value = cur.getAttribute("data-sid");
					if (value !== null && value !== undefined) {
						return { sid: Number(value), wrapped: false };
					}
				}
				return { sid: null, wrapped: false };
			});
			if (info.wrapped) break;
			if (info.sid === null) continue;
			if (info.sid === lastSid) continue;
			if (sids.includes(info.sid)) break;
			sids.push(info.sid);
			lastSid = info.sid;
		}
		rows.push({ id: input.id, sids });
	}
	const fixture = {
		generator: "scripts/tabindex-order-chrome-control.mjs",
		browser: version,
		playwrightCore: playwrightVersion,
		viewport: [1024, 768],
		offline: true,
		casesSha256: hash(casesPayload),
		collectorSha256: hash(readFileSync(fileURLToPath(import.meta.url))),
		cases: cases.map(({ id, html }) => ({ id, html })),
		rows,
	};
	writeFileSync(out, `${JSON.stringify(fixture, null, 2)}\n`);
	console.log(JSON.stringify({ version, cases: rows.length, out }));
} finally {
	await browser.close();
}
