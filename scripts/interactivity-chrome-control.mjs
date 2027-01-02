import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const require = createRequire(import.meta.url);
const { chromium } = require(
	process.env.PLAYWRIGHT_CORE ||
		resolve(root, "../turbo-surf/node_modules/playwright-core"),
);
const executablePath = process.env.CHROME_EXECUTABLE;
if (!executablePath)
	throw Error("Set CHROME_EXECUTABLE to reviewed Chromium 158");

const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");

// Each case is a self-contained document plus an "after" script that opens
// dialogs via showModal() when needed. Every element we care about carries a
// `data-sid=<n>` so the probe can report a map keyed by source id (matching
// the Rust-side SourceIdentity.id scheme).
const cases = [
	{
		id: "plain-form-no-flags",
		html: `<form><button data-sid="1">ok</button><input data-sid="2"><select data-sid="3"></select></form>`,
	},
	{
		id: "inert-on-section",
		html: `<section inert data-sid="1"><button data-sid="2">x</button><p data-sid="3">text</p></section>`,
	},
	{
		id: "disabled-button-on-self",
		html: `<button data-sid="1" disabled>x</button>`,
	},
	{
		id: "disabled-attribute-on-plain-div-ignored",
		html: `<div data-sid="1" disabled>plain</div>`,
	},
	{
		id: "disabled-fieldset-with-legend-escape",
		html: `<fieldset data-sid="1" disabled>
			<legend data-sid="2"><button data-sid="3">legend ok</button></legend>
			<input data-sid="4">
			<div data-sid="5"><select data-sid="6"></select></div>
		</fieldset>`,
	},
	{
		id: "nested-fieldset-disabled-inner",
		html: `<fieldset data-sid="1">
			<legend><button data-sid="2">outer legend</button></legend>
			<fieldset data-sid="3" disabled>
				<legend data-sid="4"><button data-sid="5">inner legend</button></legend>
				<input data-sid="6">
			</fieldset>
			<input data-sid="7">
		</fieldset>`,
	},
	{
		id: "non-modal-dialog-does-not-inert-siblings",
		html: `<header data-sid="1">top</header>
			<dialog data-sid="2" open>hi</dialog>
			<footer data-sid="3">bot</footer>`,
	},
	{
		id: "modal-dialog-inerts-everything-outside",
		html: `<header data-sid="1">top</header>
			<dialog data-sid="2"><button data-sid="3">in</button></dialog>
			<footer data-sid="4"><button data-sid="5">out</button></footer>`,
		after: () => document.querySelector(`[data-sid="2"]`).showModal(),
	},
	{
		id: "inert-outranks-disabled",
		html: `<div data-sid="1" inert><button data-sid="2" disabled>x</button></div>`,
	},
	{
		id: "select-disabled-does-not-propagate-to-options",
		html: `<select data-sid="1" disabled><optgroup data-sid="2"><option data-sid="3">o</option></optgroup></select>`,
	},
];

const browser = await chromium.launch({
	executablePath,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const version = browser.version();
	if (!version.startsWith("158."))
		throw Error(`Expected Chromium 158.x, got ${version}`);
	const context = await browser.newContext({
		viewport: { width: 1024, height: 768 },
		deviceScaleFactor: 1,
	});
	await context.setOffline(true);
	const page = await context.newPage();
	const rows = [];
	for (const input of cases) {
		await page.setContent(`<!doctype html><html><body>${input.html}</body></html>`);
		if (input.after) await page.evaluate(input.after);
		const observed = await page.evaluate(() => {
			// Compute spec-effective inertness: an element is effectively inert
			// if it or any ancestor carries the `inert` attribute, OR a modal
			// dialog is open and this element is not a descendant of any
			// top-layer element. Chrome's `el.inert` reflects ONLY the element's
			// own `inert` attribute, so we recompute effective state.
			const topLayer = [...document.querySelectorAll(":modal")];
			const insideTopLayer = (el) =>
				topLayer.some(
					(root) => root === el || root.contains(el),
				);
			const anyInertAttributeAncestor = (el) => {
				for (let node = el; node; node = node.parentElement)
					if (node.hasAttribute("inert")) return true;
				return false;
			};
			const out = [];
			for (const el of document.querySelectorAll("[data-sid]")) {
				const sid = Number(el.getAttribute("data-sid"));
				const inertAttr = anyInertAttributeAncestor(el);
				const outsideModal = topLayer.length > 0 && !insideTopLayer(el);
				out.push({
					sid,
					tag: el.localName,
					hasDisabledAttr: el.hasAttribute("disabled"),
					hasInertAttr: el.hasAttribute("inert"),
					selfInert: el.inert,
					effectiveInert: inertAttr || outsideModal,
					effectiveDisabled: el.matches(":disabled"),
					matchesModal: el.matches ? el.matches(":modal") : false,
				});
			}
			return out;
		});
		rows.push({ id: input.id, observed });
	}
	const casesPayload = JSON.stringify(cases.map(({ id, html }) => ({ id, html })));
	writeFileSync(
		resolve(
			root,
			"crates/turbo-dom-layout/tests/fixtures/interactivity_chrome158.json",
		),
		`${JSON.stringify(
			{
				browser: version,
				offline: true,
				casesSha256: hash(casesPayload),
				collectorSha256: hash(readFileSync(fileURLToPath(import.meta.url))),
				rows,
			},
			null,
			2,
		)}\n`,
	);
	console.log(JSON.stringify({ version, cases: rows.length }));
} finally {
	await browser.close();
}
