import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

// Chrome 158 parity probe for ARIA `aria-hidden` subtree exclusion
// (miaskiewicz/turbo-dom#670 aria-hidden slice). The spec rule is the
// nearest-ancestor-or-self with `aria-hidden` set: if that element's value is
// `"true"` the subtree is excluded from the accessibility tree, otherwise the
// subtree is visible. `aria-hidden="false"` on a descendant does NOT bring a
// subtree back into the accessibility tree once an ancestor has hidden it; per
// ARIA 1.3, "applying aria-hidden to parent elements will hide all descendants
// regardless of their own aria-hidden value". The probe records BOTH the
// DOM-derived effective state (what the Rust walk needs to match) and Chrome's
// Accessibility.getFullAXTree observation for each `data-sid` element, so a
// future divergence between the spec and Chrome's live implementation would be
// visible side by side.

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw Error("Pass --chrome, --out and PLAYWRIGHT_CORE");

const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);
const hash = (x) => createHash("sha256").update(x).digest("hex");

const cases = [
	{
		id: "plain-no-aria",
		html: `<div data-sid="1"><button data-sid="2">ok</button></div>`,
	},
	{
		id: "self-aria-hidden-true",
		html: `<div data-sid="1" aria-hidden="true">x</div>`,
	},
	{
		id: "self-aria-hidden-false",
		html: `<div data-sid="1" aria-hidden="false">x</div>`,
	},
	{
		id: "parent-aria-hidden-propagates",
		html: `<section data-sid="1" aria-hidden="true"><button data-sid="2">x</button></section>`,
	},
	{
		id: "two-level-ancestor-propagates",
		html: `<section data-sid="1" aria-hidden="true"><div data-sid="2"><button data-sid="3">x</button></div></section>`,
	},
	{
		id: "three-level-deep-propagates",
		html: `<main data-sid="1" aria-hidden="true"><section data-sid="2"><div data-sid="3"><span data-sid="4">text</span></div></section></main>`,
	},
	{
		id: "aria-hidden-false-does-not-reset-middle",
		html: `<section data-sid="1" aria-hidden="true"><div data-sid="2" aria-hidden="false"><button data-sid="3">x</button></div></section>`,
	},
	{
		id: "aria-hidden-false-on-leaf-does-not-reset",
		html: `<section data-sid="1" aria-hidden="true"><button data-sid="2" aria-hidden="false">x</button></section>`,
	},
	{
		id: "aria-hidden-true-on-leaf-only",
		html: `<section data-sid="1"><button data-sid="2" aria-hidden="true">x</button></section>`,
	},
	{
		id: "aria-hidden-with-display-none",
		html: `<section data-sid="1" aria-hidden="true" style="display:none"><button data-sid="2">x</button></section>`,
	},
	{
		id: "aria-hidden-with-inert",
		html: `<section data-sid="1" aria-hidden="true" inert><button data-sid="2">x</button></section>`,
	},
	{
		id: "aria-hidden-on-sibling-only",
		html: `<header data-sid="1"><div data-sid="2">v</div></header><aside data-sid="3" aria-hidden="true"><button data-sid="4">x</button></aside>`,
	},
];

const browser = await chromium.launch({
	executablePath: values.chrome,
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
	const cdp = await context.newCDPSession(page);
	await cdp.send("Accessibility.enable");
	const rows = [];
	for (const input of cases) {
		await page.setContent(
			`<!doctype html><html><body>${input.html}</body></html>`,
		);
		const observed = await page.evaluate(() => {
			// Nearest-ancestor-or-self with `aria-hidden` set wins. The subtree
			// is hidden if that element's value is "true"; otherwise visible.
			// Descendant `aria-hidden="false"` cannot restore a hidden ancestor
			// (ARIA 1.3 §5.2.2).
			const nearest = (el) => {
				for (let n = el; n; n = n.parentElement) {
					if (n.hasAttribute("aria-hidden"))
						return { node: n, value: n.getAttribute("aria-hidden") };
				}
				return null;
			};
			const out = [];
			for (const el of document.querySelectorAll("[data-sid]")) {
				const sid = Number(el.getAttribute("data-sid"));
				const near = nearest(el);
				const self = el.hasAttribute("aria-hidden")
					? el.getAttribute("aria-hidden")
					: null;
				const hiddenByAria = near != null && near.value === "true";
				const ownerSid =
					hiddenByAria && near.node.hasAttribute("data-sid")
						? Number(near.node.getAttribute("data-sid"))
						: null;
				const propagated = hiddenByAria && near.node !== el;
				out.push({
					sid,
					tag: el.localName,
					selfAriaHidden: self,
					hiddenByAria,
					hiddenOwnerSid: ownerSid,
					propagated,
				});
			}
			return out;
		});
		const { nodes: axNodes } = await cdp.send(
			"Accessibility.getFullAXTree",
			{},
		);
		const axByBackend = new Map();
		for (const n of axNodes)
			if (n.backendDOMNodeId) axByBackend.set(n.backendDOMNodeId, n);
		const { root } = await cdp.send("DOM.getDocument", {
			depth: -1,
			pierce: true,
		});
		const ax = [];
		const walk = (node) => {
			if (node.attributes) {
				for (let i = 0; i < node.attributes.length; i += 2) {
					if (node.attributes[i] === "data-sid") {
						const sid = Number(node.attributes[i + 1]);
						const n = axByBackend.get(node.backendNodeId);
						const ignored = !n || n.ignored === true;
						const reasons =
							n && n.ignoredReasons
								? n.ignoredReasons.map((r) => r.name).sort()
								: [];
						ax.push({ sid, ignored, reasons });
						break;
					}
				}
			}
			if (node.children) for (const c of node.children) walk(c);
		};
		walk(root);
		rows.push({ id: input.id, observed, ax });
	}
	const casesPayload = JSON.stringify(
		cases.map(({ id, html }) => ({ id, html })),
	);
	const collectorBytes = readFileSync(fileURLToPath(import.meta.url));
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				browser: version,
				offline: true,
				casesSha256: hash(casesPayload),
				collectorSha256: hash(collectorBytes),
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
