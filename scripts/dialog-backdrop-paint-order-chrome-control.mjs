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

// Chrome 158's observable paint order for modal-dialog `::backdrop` fragments
// (miaskiewicz/turbo-dom#670, backdrop interleave follow-up). Chrome paints each
// modal dialog's `::backdrop` immediately before its owning dialog box, so a
// stack `[A, B]` paints `[backdrop_A, A, backdrop_B, B]` — dialog A gets
// covered by backdrop B at pixels outside dialog B's rect.
//
// The probe uses per-dialog `::backdrop` colours and non-overlapping dialog
// positions so the pixel sampled inside each dialog's content rectangle, plus
// the pixel sampled inside an earlier dialog's rect but outside later ones,
// reveal the back-to-front paint schedule without depending on DevTools
// internals. Popover and fullscreen top-layer entries are deliberately absent
// from the modal-only cases so the fix stays scoped to modal dialogs.
const cases = [
	{
		name: "single-modal",
		html: `
			<style>
				body { margin: 0 }
				#a::backdrop { background: rgb(255, 0, 0); }
				#a { position: fixed; left: 40px; top: 40px; width: 80px; height: 80px;
				     margin: 0; padding: 0; border: 0; background: rgb(0, 0, 255); }
			</style>
			<dialog id="a"></dialog>
		`,
		steps: [{ id: "a", op: "showModal" }],
		samples: [
			{ label: "inside-dialog-a", x: 80, y: 80 },
			{ label: "backdrop-only", x: 200, y: 200 },
		],
	},
	{
		name: "two-modals",
		html: `
			<style>
				body { margin: 0 }
				#a::backdrop { background: rgb(255, 0, 0); }
				#b::backdrop { background: rgb(0, 255, 0); }
				dialog { position: fixed; margin: 0; padding: 0; border: 0;
				         width: 80px; height: 80px; }
				#a { left: 40px; top: 40px; background: rgb(0, 0, 255); }
				#b { left: 160px; top: 40px; background: rgb(255, 255, 0); }
			</style>
			<dialog id="a"></dialog><dialog id="b"></dialog>
		`,
		steps: [
			{ id: "a", op: "showModal" },
			{ id: "b", op: "showModal" },
		],
		samples: [
			{ label: "inside-dialog-a-not-b", x: 80, y: 80 },
			{ label: "inside-dialog-b-not-a", x: 200, y: 80 },
			{ label: "outside-both-dialogs", x: 400, y: 300 },
		],
	},
	{
		name: "three-modals",
		html: `
			<style>
				body { margin: 0 }
				#a::backdrop { background: rgb(255, 0, 0); }
				#b::backdrop { background: rgb(0, 255, 0); }
				#c::backdrop { background: rgb(0, 128, 255); }
				dialog { position: fixed; margin: 0; padding: 0; border: 0;
				         width: 60px; height: 60px; }
				#a { left: 20px; top: 40px; background: rgb(0, 0, 255); }
				#b { left: 120px; top: 40px; background: rgb(255, 255, 0); }
				#c { left: 220px; top: 40px; background: rgb(255, 0, 255); }
			</style>
			<dialog id="a"></dialog><dialog id="b"></dialog><dialog id="c"></dialog>
		`,
		steps: [
			{ id: "a", op: "showModal" },
			{ id: "b", op: "showModal" },
			{ id: "c", op: "showModal" },
		],
		samples: [
			{ label: "inside-dialog-a-only", x: 50, y: 70 },
			{ label: "inside-dialog-b-only", x: 150, y: 70 },
			{ label: "inside-dialog-c-only", x: 250, y: 70 },
			{ label: "outside-all-dialogs", x: 400, y: 300 },
		],
	},
	{
		name: "two-modals-reversed-order",
		html: `
			<style>
				body { margin: 0 }
				#a::backdrop { background: rgb(255, 0, 0); }
				#b::backdrop { background: rgb(0, 255, 0); }
				dialog { position: fixed; margin: 0; padding: 0; border: 0;
				         width: 80px; height: 80px; }
				#a { left: 40px; top: 40px; background: rgb(0, 0, 255); }
				#b { left: 160px; top: 40px; background: rgb(255, 255, 0); }
			</style>
			<dialog id="a"></dialog><dialog id="b"></dialog>
		`,
		steps: [
			{ id: "b", op: "showModal" },
			{ id: "a", op: "showModal" },
		],
		samples: [
			{ label: "inside-dialog-a-not-b", x: 80, y: 80 },
			{ label: "inside-dialog-b-not-a", x: 200, y: 80 },
		],
	},
	{
		name: "modal-plus-popover",
		// Popover and its `::backdrop` are not part of the modal-dialog chain:
		// their relative paint order stays whatever the painter already picked and
		// must not be perturbed when the modal interleave takes effect.
		html: `
			<style>
				body { margin: 0 }
				#a::backdrop { background: rgb(255, 0, 0); }
				#p::backdrop { background: rgb(128, 128, 128); }
				#a { position: fixed; left: 40px; top: 40px; width: 80px; height: 80px;
				     margin: 0; padding: 0; border: 0; background: rgb(0, 0, 255); }
				#p { position: fixed; left: 160px; top: 40px; width: 80px; height: 80px;
				     margin: 0; padding: 0; border: 0; background: rgb(255, 255, 0); }
			</style>
			<dialog id="a"></dialog><div id="p" popover="auto"></div>
		`,
		steps: [
			{ id: "p", op: "showPopover" },
			{ id: "a", op: "showModal" },
		],
		samples: [
			{ label: "inside-dialog-a", x: 80, y: 80 },
			{ label: "inside-popover-p", x: 200, y: 80 },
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
		viewport: { width: 640, height: 480 },
	});
	const results = [];
	for (const c of cases) {
		await page.setContent(c.html);
		await page.evaluate((cc) => {
			for (const step of cc.steps) {
				const el = document.getElementById(step.id);
				if (step.op === "showModal") el.showModal();
				else if (step.op === "showPopover") el.showPopover();
			}
		}, c);
		// Give the painter one animation frame after the last showModal / showPopover.
		await page.evaluate(
			() => new Promise((resolve) => requestAnimationFrame(() => resolve())),
		);
		const png = await page.screenshot({ type: "png" });
		const sampled = await page.evaluate(
			async ({ data, samples }) => {
				const bitmap = await createImageBitmap(
					new Blob([new Uint8Array(data)], { type: "image/png" }),
				);
				const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
				const ctx = canvas.getContext("2d");
				ctx.drawImage(bitmap, 0, 0);
				return samples.map((sample) => {
					const px = ctx.getImageData(sample.x, sample.y, 1, 1).data;
					return {
						label: sample.label,
						x: sample.x,
						y: sample.y,
						rgba: [px[0], px[1], px[2], px[3]],
					};
				});
			},
			{ data: Array.from(png), samples: c.samples },
		);
		results.push({ name: c.name, samples: sampled });
	}
	writeFileSync(
		values.out ||
			new URL(
				"../crates/turbo-dom-layout/tests/fixtures/dialog_backdrop_paint_order_chrome158.json",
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
