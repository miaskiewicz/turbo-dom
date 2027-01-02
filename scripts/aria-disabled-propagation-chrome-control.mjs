import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

// Chrome 158 parity probe for ARIA `aria-disabled` subtree propagation
// (miaskiewicz/turbo-dom#670 aria-disabled slice). The rule matches
// `aria-hidden`'s nearest-ancestor-or-self form but — unlike `aria-hidden` —
// does NOT remove descendants from the accessibility tree; it only marks them
// as disabled. The DOM-derived state is: nearest-ancestor-or-self with
// `aria-disabled` set wins; `"true"` disables the subtree, `"false"` reinstates
// its subtree (acts as a reset for descendants), any other value is treated
// like a missing attribute per ARIA 1.3 §5.2.2. The probe also records the
// native HTML `disabled` attribute and Chrome's `Accessibility.getFullAXTree`
// observation (its `disabled` AX property and any `disabled` AX state) for
// each `data-sid` element, so a future divergence between the spec and
// Chrome's live implementation stays visible side by side.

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
		id: "self-aria-disabled-true",
		html: `<button data-sid="1" aria-disabled="true">x</button>`,
	},
	{
		id: "self-aria-disabled-false",
		html: `<button data-sid="1" aria-disabled="false">x</button>`,
	},
	{
		id: "parent-aria-disabled-propagates",
		html: `<section data-sid="1" aria-disabled="true"><button data-sid="2">x</button></section>`,
	},
	{
		id: "two-level-ancestor-propagates",
		html: `<section data-sid="1" aria-disabled="true"><div data-sid="2"><button data-sid="3">x</button></div></section>`,
	},
	{
		id: "three-level-deep-propagates",
		html: `<main data-sid="1" aria-disabled="true"><section data-sid="2"><div data-sid="3"><button data-sid="4">x</button></div></section></main>`,
	},
	{
		id: "aria-disabled-false-resets-middle",
		html: `<section data-sid="1" aria-disabled="true"><div data-sid="2" aria-disabled="false"><button data-sid="3">x</button></div></section>`,
	},
	{
		id: "aria-disabled-false-on-leaf-resets",
		html: `<section data-sid="1" aria-disabled="true"><button data-sid="2" aria-disabled="false">x</button></section>`,
	},
	{
		id: "aria-disabled-true-on-leaf-only",
		html: `<section data-sid="1"><button data-sid="2" aria-disabled="true">x</button></section>`,
	},
	{
		id: "group-role-with-aria-disabled",
		html: `<div data-sid="1" role="group" aria-disabled="true"><button data-sid="2">x</button><button data-sid="3">y</button></div>`,
	},
	{
		id: "toolbar-role-with-aria-disabled",
		html: `<div data-sid="1" role="toolbar" aria-disabled="true"><button data-sid="2">x</button><button data-sid="3">y</button></div>`,
	},
	{
		id: "alongside-disabled-attribute",
		html: `<fieldset data-sid="1" disabled><button data-sid="2">x</button><button data-sid="3" aria-disabled="true">y</button></fieldset>`,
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
			// Nearest-ancestor-or-self with `aria-disabled` set wins. The
			// subtree is marked disabled if that element's value is "true";
			// otherwise visible/enabled. Descendant `aria-disabled="false"`
			// resets its own subtree (DOM-level ARIA rule — the AX tree may
			// differ, we record Chrome's AX observation separately below).
			const nearest = (el) => {
				for (let n = el; n; n = n.parentElement) {
					if (n.hasAttribute("aria-disabled"))
						return { node: n, value: n.getAttribute("aria-disabled") };
				}
				return null;
			};
			const out = [];
			for (const el of document.querySelectorAll("[data-sid]")) {
				const sid = Number(el.getAttribute("data-sid"));
				const near = nearest(el);
				const self = el.hasAttribute("aria-disabled")
					? el.getAttribute("aria-disabled")
					: null;
				const disabledByAria = near != null && near.value === "true";
				const ownerSid =
					disabledByAria && near.node.hasAttribute("data-sid")
						? Number(near.node.getAttribute("data-sid"))
						: null;
				const propagated = disabledByAria && near.node !== el;
				const htmlDisabled = el.hasAttribute("disabled");
				out.push({
					sid,
					tag: el.localName,
					role: el.getAttribute("role"),
					selfAriaDisabled: self,
					disabledByAria,
					disabledOwnerSid: ownerSid,
					propagated,
					htmlDisabled,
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
						const axDisabled =
							n && n.properties
								? n.properties.find((p) => p.name === "disabled")
								: null;
						const disabled =
							axDisabled != null && axDisabled.value
								? Boolean(axDisabled.value.value)
								: false;
						ax.push({ sid, disabled });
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
