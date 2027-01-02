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

// Chrome 158's host-attested popover chronology for miaskiewicz/turbo-dom#670.
// Each case runs a scripted sequence of popover operations and reports, after
// each step, the open popover ids in Chrome's own top-layer insertion order
// (walked by `:popover-open` whose match order IS the top-layer order), plus the
// target's IDL matches state. turbo-dom's `popover_stack` is the native-side
// record of the same order.
//
// Scope is the `showPopover()` / `hidePopover()` / `remove()` lifecycle plus the
// DOM-ancestor light-dismiss chain. Invoker buttons, `[popovertarget]`, CSS
// `@position-anchor` and focus management are deliberately NOT exercised — they
// stay the embedder's concern per the bounded increment #670 wave 4.
const cases = [
	{
		name: "single-show-popover-auto",
		html: "<div id=a popover=auto></div>",
		steps: [{ id: "a", op: "showPopover" }],
	},
	{
		name: "two-unrelated-autos-light-dismiss",
		html: "<div id=a popover=auto></div><div id=b popover=auto></div>",
		steps: [
			{ id: "a", op: "showPopover" },
			{ id: "b", op: "showPopover" },
		],
	},
	{
		name: "nested-auto-popovers-coexist",
		html: "<div id=outer popover=auto><div id=inner popover=auto></div></div>",
		steps: [
			{ id: "outer", op: "showPopover" },
			{ id: "inner", op: "showPopover" },
		],
	},
	{
		name: "manual-coexists-with-auto",
		html: "<div id=m popover=manual></div><div id=a popover=auto></div>",
		steps: [
			{ id: "m", op: "showPopover" },
			{ id: "a", op: "showPopover" },
		],
	},
	{
		name: "manual-not-dismissed-by-new-auto",
		html: "<div id=m popover=manual></div><div id=a popover=auto></div><div id=b popover=auto></div>",
		steps: [
			{ id: "m", op: "showPopover" },
			{ id: "a", op: "showPopover" },
			{ id: "b", op: "showPopover" },
		],
	},
	{
		name: "hide-popover-pops-stack",
		html: "<div id=a popover=auto></div>",
		steps: [
			{ id: "a", op: "showPopover" },
			{ id: "a", op: "hidePopover" },
		],
	},
	{
		name: "remove-pops-from-stack",
		html: "<div id=a popover=auto></div><div id=b popover=manual></div>",
		steps: [
			{ id: "a", op: "showPopover" },
			{ id: "b", op: "showPopover" },
			{ id: "a", op: "remove" },
		],
	},
	{
		name: "show-popover-twice-throws",
		html: "<div id=a popover=auto></div>",
		steps: [
			{ id: "a", op: "showPopover" },
			{ id: "a", op: "showPopover" },
		],
	},
	{
		name: "hide-popover-not-open-throws",
		html: "<div id=a popover=auto></div>",
		steps: [{ id: "a", op: "hidePopover" }],
	},
	{
		name: "modal-dialog-and-popover-coexist",
		html: "<div id=p popover=auto></div><dialog id=d></dialog>",
		steps: [
			{ id: "p", op: "showPopover" },
			{ id: "d", op: "showModal" },
		],
	},
	{
		name: "reopen-after-hide-gets-higher-sequence",
		html: "<div id=a popover=auto></div><div id=b popover=auto></div>",
		steps: [
			{ id: "a", op: "showPopover" },
			{ id: "a", op: "hidePopover" },
			{ id: "b", op: "showPopover" },
			{ id: "a", op: "showPopover" },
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
	const page = await browser.newPage({
		viewport: { width: 800, height: 600 },
	});
	const results = [];
	for (const c of cases) {
		await page.setContent(c.html);
		const run = await page.evaluate((cc) => {
			const observed = [];
			for (const step of cc.steps) {
				const el = document.getElementById(step.id);
				let error = null;
				try {
					switch (step.op) {
						case "showPopover":
							el.showPopover();
							break;
						case "hidePopover":
							el.hidePopover();
							break;
						case "showModal":
							el.showModal();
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
				// `:popover-open` walks open popovers in top-layer insertion order
				// (bottom first); each still open popover carries its mode via
				// `popover` attribute.
				const popovers = Array.from(
					document.querySelectorAll(":popover-open"),
				).map((node) => ({
					id: node.id,
					mode:
						node.getAttribute("popover") === "" ||
						node.getAttribute("popover")?.toLowerCase() === "auto"
							? "auto"
							: node.getAttribute("popover")?.toLowerCase() === "hint"
								? "hint"
								: "manual",
				}));
				const connected = step.op !== "remove" || document.contains(el);
				const targetMatchesPopoverOpen = connected
					? el.matches(":popover-open")
					: null;
				observed.push({
					id: step.id,
					op: step.op,
					error,
					popoverStack: popovers,
					targetMatchesPopoverOpen,
					targetIsConnected: connected ? el.isConnected : null,
				});
			}
			return observed;
		}, c);
		results.push({ name: c.name, steps: run });
	}
	writeFileSync(
		values.out ||
			new URL(
				"../crates/turbo-dom/tests/fixtures/popover_top_layer_chrome158.json",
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
