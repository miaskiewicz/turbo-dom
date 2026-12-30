import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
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

// Chrome 158's host-attested modal-dialog chronology for miaskiewicz/turbo-dom#670.
// Each case runs a scripted sequence of dialog operations and reports, after each
// step, which dialogs match `:modal` in their insertion order (this is Chrome's
// own top-layer order for modal dialogs), plus the `open` IDL and `matches(':open')`.
// turbo-dom's `modal_dialog_stack` is the native-side record of the same order.
const cases = [
	{
		name: "single-show-modal",
		html: "<dialog id=a></dialog>",
		steps: [{ id: "a", op: "showModal" }],
	},
	{
		name: "two-dialogs-nested",
		html: "<dialog id=a></dialog><dialog id=b></dialog>",
		steps: [
			{ id: "a", op: "showModal" },
			{ id: "b", op: "showModal" },
		],
	},
	{
		name: "close-earlier-keeps-later",
		html: "<dialog id=a></dialog><dialog id=b></dialog>",
		steps: [
			{ id: "a", op: "showModal" },
			{ id: "b", op: "showModal" },
			{ id: "a", op: "close" },
		],
	},
	{
		name: "reopen-after-close-gets-higher-order",
		html: "<dialog id=a></dialog><dialog id=b></dialog><dialog id=c></dialog>",
		steps: [
			{ id: "a", op: "showModal" },
			{ id: "b", op: "showModal" },
			{ id: "a", op: "close" },
			{ id: "c", op: "showModal" },
		],
	},
	{
		name: "show-modal-twice-throws",
		html: "<dialog id=a></dialog>",
		steps: [
			{ id: "a", op: "showModal" },
			{ id: "a", op: "showModal" },
		],
	},
	{
		name: "non-modal-show-stays-out",
		html: "<dialog id=a></dialog><dialog id=b></dialog>",
		steps: [
			{ id: "a", op: "show" },
			{ id: "b", op: "showModal" },
		],
	},
	{
		name: "popover-stays-out-of-modal-stack",
		html: "<div id=p popover=auto></div><dialog id=a></dialog>",
		steps: [
			{ id: "p", op: "showPopover" },
			{ id: "a", op: "showModal" },
		],
	},
	{
		name: "remove-pops-from-stack",
		html: "<dialog id=a></dialog><dialog id=b></dialog>",
		steps: [
			{ id: "a", op: "showModal" },
			{ id: "b", op: "showModal" },
			{ id: "a", op: "remove" },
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
						case "showModal":
							el.showModal();
							break;
						case "show":
							el.show();
							break;
						case "close":
							el.close();
							break;
						case "remove":
							el.remove();
							break;
						case "showPopover":
							el.showPopover();
							break;
						default:
							throw new Error(`unknown op ${step.op}`);
					}
				} catch (e) {
					error = e && e.name ? e.name : String(e);
				}
				// Chrome walks :modal in top-layer insertion order (bottom first).
				const modal = Array.from(document.querySelectorAll(":modal")).map(
					(node) => node.id,
				);
				const connected = step.op !== "remove" || document.contains(el);
				observed.push({
					id: step.id,
					op: step.op,
					error,
					modalStack: modal,
					targetOpen: connected ? Boolean(el.open) : null,
					targetMatchesModal: connected ? el.matches(":modal") : null,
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
				"../crates/turbo-dom/tests/fixtures/dialog_modal_top_layer_chrome158.json",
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
