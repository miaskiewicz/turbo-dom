import { createHash } from "node:crypto";
import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { homedir } from "node:os";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
const require = createRequire(import.meta.url);
const { chromium } = require(
	process.env.PLAYWRIGHT_CORE ||
		resolve(
			dirname(fileURLToPath(import.meta.url)),
			"../../turbo-surf/node_modules/playwright-core",
		),
);

// Chrome 158's host-attested fullscreen top-layer chronology for
// miaskiewicz/turbo-dom#670. Each case runs a scripted sequence of
// `requestFullscreen` / `exitFullscreen` / `remove` (plus a modal-dialog and
// popover coexistence probe) and reports, after each step, Chrome's
// `document.fullscreenElement` id along with the modal `:modal` and popover
// `:popover-open` lists so cross-surface chronology stays provable. turbo-dom's
// `fullscreen_top_layer` entry is the native-side record of the same slot.
//
// Chrome's document-level fullscreen is strictly zero or one element: a nested
// `requestFullscreen()` on a different element REPLACES the previous entry, so
// the fixture asserts the single-slot replace contract rather than a stack.
// Invoker buttons, keyboard activation, and the `:fullscreen` /
// `:-webkit-full-screen-ancestor` selectors stay the embedder's concern per
// this bounded increment.
//
// Chrome refuses `requestFullscreen` without (1) transient user activation
// AND (2) a Permissions-Policy that enables `fullscreen` for the origin. The
// probe serves each case over `page.route()` from `http://chrome-oracle.test/`
// with `Permissions-Policy: fullscreen=*`, then drives the lifecycle through
// a trusted CDP key event (`page.keyboard.press`) whose window-level `keydown`
// handler runs the step. Each step waits for the handler's completion flag
// before issuing the next key.
const cases = [
	{
		name: "single-request-fullscreen",
		html: "<div id=a></div>",
		steps: [{ id: "a", op: "requestFullscreen" }],
	},
	{
		name: "request-fullscreen-on-second-replaces-first",
		html: "<div id=a></div><div id=b></div>",
		steps: [
			{ id: "a", op: "requestFullscreen" },
			{ id: "b", op: "requestFullscreen" },
		],
	},
	{
		name: "exit-fullscreen-clears-entry",
		html: "<div id=a></div>",
		steps: [
			{ id: "a", op: "requestFullscreen" },
			{ id: "a", op: "exitFullscreen" },
		],
	},
	{
		name: "exit-fullscreen-without-entry",
		html: "<div id=a></div>",
		steps: [{ id: "a", op: "exitFullscreen" }],
	},
	{
		name: "remove-element-clears-entry",
		html: "<div id=a></div>",
		steps: [
			{ id: "a", op: "requestFullscreen" },
			{ id: "a", op: "remove" },
		],
	},
	{
		name: "request-same-element-is-no-op",
		html: "<div id=a></div>",
		steps: [
			{ id: "a", op: "requestFullscreen" },
			{ id: "a", op: "requestFullscreen" },
		],
	},
	{
		name: "reopen-after-exit-gets-higher-sequence",
		html: "<div id=a></div><div id=b></div>",
		steps: [
			{ id: "a", op: "requestFullscreen" },
			{ id: "a", op: "exitFullscreen" },
			{ id: "b", op: "requestFullscreen" },
			{ id: "b", op: "exitFullscreen" },
			{ id: "a", op: "requestFullscreen" },
		],
	},
	{
		name: "fullscreen-coexists-with-modal-dialog-and-popover",
		html: "<div id=f></div><div id=p popover=auto></div><dialog id=d></dialog>",
		steps: [
			{ id: "f", op: "requestFullscreen" },
			{ id: "p", op: "showPopover" },
			{ id: "d", op: "showModal" },
			{ id: "f", op: "exitFullscreen" },
		],
	},
];

const source = JSON.stringify(cases);
const browser = await chromium.launch({
	executablePath:
		values.chrome ||
		resolve(
			homedir(),
			".cache/turbo-consolidation/chrome158/chrome-headless-shell-mac-arm64/chrome-headless-shell",
		),
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const context = await browser.newContext({
		viewport: { width: 800, height: 600 },
	});
	const page = await context.newPage();
	// Serve every URL from one synthetic http origin so the response's
	// Permissions-Policy header actually takes effect — a `data:` URL has an
	// opaque origin and cannot opt into fullscreen.
	let bodyForCase = "";
	await page.route("**/*", (route) => {
		route.fulfill({
			status: 200,
			contentType: "text/html",
			headers: { "Permissions-Policy": "fullscreen=*" },
			body: `<!doctype html><html><body>${bodyForCase}</body></html>`,
		});
	});
	const results = [];
	for (const c of cases) {
		bodyForCase = c.html;
		await page.goto("http://chrome-oracle.test/");
		await page.evaluate((steps) => {
			window.__results = [];
			window.__pending = 0;
			window.__completed = 0;
			window.addEventListener("keydown", async (event) => {
				if (event.key !== " ") return;
				const step = steps[window.__pending++];
				const el = document.getElementById(step.id);
				let error = null;
				try {
					switch (step.op) {
						case "requestFullscreen":
							await el.requestFullscreen();
							break;
						case "exitFullscreen":
							await document.exitFullscreen();
							break;
						case "showModal":
							el.showModal();
							break;
						case "showPopover":
							el.showPopover();
							break;
						case "remove":
							el.remove();
							break;
						default:
							throw new Error(`unknown op ${step.op}`);
					}
				} catch (e) {
					error = e && e.name ? e.name : String(e);
				}
				const fsEl = document.fullscreenElement;
				const modal = Array.from(document.querySelectorAll(":modal")).map(
					(node) => node.id,
				);
				const popovers = Array.from(
					document.querySelectorAll(":popover-open"),
				).map((node) => node.id);
				const connected = step.op !== "remove" || document.contains(el);
				window.__results.push({
					id: step.id,
					op: step.op,
					error,
					fullscreenElementId: fsEl ? fsEl.id : null,
					modalStack: modal,
					popoverStack: popovers,
					targetIsConnected: connected ? el.isConnected : null,
				});
				window.__completed++;
			});
		}, c.steps);
		for (let i = 0; i < c.steps.length; i++) {
			await page.keyboard.press(" ");
			await page.waitForFunction(
				(expected) => window.__completed >= expected,
				i + 1,
				{ timeout: 5000 },
			);
		}
		const run = await page.evaluate(() => window.__results);
		results.push({ name: c.name, steps: run });
	}
	writeFileSync(
		values.out ||
			new URL(
				"../crates/turbo-dom/tests/fixtures/fullscreen_top_layer_chrome158.json",
				import.meta.url,
			),
		`${JSON.stringify(
			{
				browser: await browser.version(),
				sourceSha256: createHash("sha256").update(source).digest("hex"),
				cases: results,
			},
			null,
			2,
		)}\n`,
	);
} finally {
	await browser.close();
}
