// Capture Chrome 158's `<foreignObject>` content box geometry for
// turbo-dom-layout's `svg_foreign_object` accessor (turbo-dom#667). Each case
// builds an SVG tree with a foreignObject and reports:
//
//   - `x`, `y`, `width`, `height` — the foreignObject's own SVG length
//     attribute values Chrome resolves (`baseVal.value` each).
//   - `parentCtm` — the matrix Chrome reports for
//     `foreignObject.parentNode.getCTM()`, the parent-to-nearest-viewport CTM
//     an embedder multiplies `(x, y, width, height)` through to get the content
//     box in viewport user units.
//
// HTML inside the foreignObject lays out with CSS pixels at the local SVG
// scale the `parentCtm` encodes; the width/height in user units are the
// content box's own size, so the inner HTML's CSS-pixel extent is
// `(width, height)` before the CTM scale.
//
// Usage: CHROME_EXECUTABLE=… PLAYWRIGHT_CORE=… \
//   scripts/agent/record-chrome-control.sh svg-foreign-object <out.json>
import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw new Error("--chrome, --out and PLAYWRIGHT_CORE are required");

const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);

// Twelve Chrome 158 shapes. Each `markup` string is the body of the <svg> root
// that the page builds, with `<!--FO-->` naming the foreignObject whose
// geometry we read (always `querySelector("foreignObject[data-probe]")`).
const CASES = [
	{
		name: "origin",
		svgAttrs: 'width="400" height="300"',
		markup:
			'<foreignObject data-probe x="0" y="0" width="100" height="50"></foreignObject>',
	},
	{
		name: "offset",
		svgAttrs: 'width="400" height="300"',
		markup:
			'<foreignObject data-probe x="10" y="20" width="100" height="50"></foreignObject>',
	},
	{
		name: "fractional-offset",
		svgAttrs: 'width="400" height="300"',
		markup:
			'<foreignObject data-probe x="12.5" y="7.25" width="80.5" height="40.25"></foreignObject>',
	},
	{
		name: "rotated-svg",
		svgAttrs: 'width="400" height="300" style="transform:rotate(45deg)"',
		markup:
			'<foreignObject data-probe x="0" y="0" width="100" height="50"></foreignObject>',
	},
	{
		name: "scaled-svg",
		svgAttrs: 'width="200" height="100" viewBox="0 0 100 50"',
		markup:
			'<foreignObject data-probe x="0" y="0" width="50" height="25"></foreignObject>',
	},
	{
		name: "viewbox-nonzero-origin",
		svgAttrs: 'width="200" height="200" viewBox="10 20 100 100"',
		markup:
			'<foreignObject data-probe x="10" y="20" width="50" height="50"></foreignObject>',
	},
	{
		name: "g-translate-parent",
		svgAttrs: 'width="400" height="300"',
		markup:
			'<g transform="translate(5 7)"><foreignObject data-probe x="0" y="0" width="100" height="50"></foreignObject></g>',
	},
	{
		name: "g-rotate-parent",
		svgAttrs: 'width="400" height="300"',
		markup:
			'<g transform="rotate(30)"><foreignObject data-probe x="10" y="20" width="100" height="50"></foreignObject></g>',
	},
	{
		name: "g-scale-parent",
		svgAttrs: 'width="400" height="300"',
		markup:
			'<g transform="scale(2 3)"><foreignObject data-probe x="5" y="10" width="40" height="20"></foreignObject></g>',
	},
	{
		name: "nested-svg-parent",
		svgAttrs: 'width="400" height="300"',
		markup:
			'<svg x="20" y="30" width="200" height="200" viewBox="0 0 100 100"><foreignObject data-probe x="5" y="10" width="40" height="30"></foreignObject></svg>',
	},
	{
		name: "nested-foreign-object",
		svgAttrs: 'width="400" height="300"',
		// An outer foreignObject whose HTML content holds an inline SVG with
		// another foreignObject inside — the inner one is what we probe.
		// Chrome reports the inner fo's parentNode.getCTM() against the inner
		// <svg> viewport.
		markup:
			'<foreignObject x="10" y="20" width="200" height="200"><div xmlns="http://www.w3.org/1999/xhtml"><svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 50 50"><foreignObject data-probe x="5" y="7" width="20" height="15"></foreignObject></svg></div></foreignObject>',
	},
	{
		name: "html-paragraph-inside",
		svgAttrs: 'width="400" height="300"',
		markup:
			'<foreignObject data-probe x="5" y="10" width="200" height="100"><p xmlns="http://www.w3.org/1999/xhtml">hello world</p></foreignObject>',
	},
];

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage();
	await page.setContent("<!doctype html><div id=host></div>");
	const results = await page.evaluate((cases) => {
		const SVG_NS = "http://www.w3.org/2000/svg";
		const host = document.getElementById("host");
		const asArray = (m) => [m.a, m.b, m.c, m.d, m.e, m.f];
		const out = [];
		for (const spec of cases) {
			host.innerHTML = `<svg xmlns="${SVG_NS}" ${spec.svgAttrs}>${spec.markup}</svg>`;
			const fo = host.querySelector("foreignObject[data-probe]");
			if (!fo) throw new Error(`case ${spec.name}: no probe foreignObject`);
			const parent = fo.parentNode;
			const parentCtm =
				parent && parent.getCTM ? asArray(parent.getCTM()) : [1, 0, 0, 1, 0, 0];
			out.push({
				name: spec.name,
				x: fo.x.baseVal.value,
				y: fo.y.baseVal.value,
				width: fo.width.baseVal.value,
				height: fo.height.baseVal.value,
				parentCtm,
			});
		}
		return out;
	}, CASES);
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				about:
					"Chrome 158 `<foreignObject>` content box geometry controls for turbo-dom#667. Each case reports the fo's x/y/width/height SVG lengths and the parent-to-nearest-viewport CTM Chrome's `foreignObject.parentNode.getCTM()` returns. An embedder multiplies (x,y,width,height) through the CTM to get the rect in viewport user units.",
				browser: browser.version(),
				generatedBy: "scripts/svg-foreign-object-chrome-control.mjs",
				capturedAt: new Date().toISOString().slice(0, 10),
				cases: results,
			},
			null,
			2,
		)}\n`,
	);
} finally {
	await browser.close();
}
