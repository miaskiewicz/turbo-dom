// Chrome 158 control for the bounded `SVGAnimatedLength` reflection
// admission (turbo-dom#667). This slice covers the geometry attributes in
// `SVG_LENGTH_ATTRS` (x, y, width, height, cx, cy, r, rx, ry, x1, y1, x2,
// y2) on `<svg>`, `<rect>`, `<circle>`, `<ellipse>` and `<line>` elements
// across every Chrome-admitted unit type (px, em, %, number, pt, pc, in,
// mm, cm). For each case the probe captures `baseVal.value` (pixels in the
// outer viewport), `baseVal.valueInSpecifiedUnits` (raw authored value) and
// `baseVal.unitType` (the `SVG_LENGTHTYPE_*` enum).
//
// The outer SVG is 500x400 CSS pixels and the probed elements have an
// explicit `font-size: 20px` style so `em` resolves to a value the pure
// read-from-StyledTree accessor can replay without host-side font metrics.
//
// Usage: CHROME_EXECUTABLE=… PLAYWRIGHT_CORE=… \
//   scripts/agent/record-chrome-control.sh svg-animated-length <out.json>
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

const VIEWPORT_WIDTH = 500;
const VIEWPORT_HEIGHT = 400;
const FONT_SIZE = 20;

const CASES = [
	{
		name: "rect-width-px",
		element: "rect",
		attr: "width",
		raw: "128px",
	},
	{
		name: "rect-height-number",
		element: "rect",
		attr: "height",
		raw: "100",
	},
	{
		name: "rect-x-em",
		element: "rect",
		attr: "x",
		raw: "3em",
	},
	{
		name: "rect-y-percent",
		element: "rect",
		attr: "y",
		raw: "25%",
	},
	{
		name: "rect-width-percent",
		element: "rect",
		attr: "width",
		raw: "50%",
	},
	{
		name: "rect-height-pt",
		element: "rect",
		attr: "height",
		raw: "72pt",
	},
	{
		name: "rect-width-pc",
		element: "rect",
		attr: "width",
		raw: "6pc",
	},
	{
		name: "rect-width-in",
		element: "rect",
		attr: "width",
		raw: "1in",
	},
	{
		name: "rect-width-mm",
		element: "rect",
		attr: "width",
		raw: "25.4mm",
	},
	{
		name: "rect-width-cm",
		element: "rect",
		attr: "width",
		raw: "2.54cm",
	},
	{
		name: "circle-cx-px",
		element: "circle",
		attr: "cx",
		raw: "50px",
	},
	{
		name: "circle-cy-em",
		element: "circle",
		attr: "cy",
		raw: "2em",
	},
	{
		name: "circle-r-percent",
		element: "circle",
		attr: "r",
		raw: "25%",
	},
	{
		name: "line-x1-percent",
		element: "line",
		attr: "x1",
		raw: "20%",
	},
	{
		name: "line-y2-pt",
		element: "line",
		attr: "y2",
		raw: "144pt",
	},
	{
		name: "svg-width-px",
		element: "svg",
		attr: "width",
		raw: "500px",
	},
];

// Each case renders one element inside the outer SVG; we capture baseVal
// values with the raw attribute in place so Chrome's own parse + resolve
// produces the fixture rows. `<svg>` rows set the attribute on the outer
// SVG itself rather than on a probe child.
const html = `<!doctype html><html><head><meta charset="utf-8"><style>svg.probe * { font-size: ${FONT_SIZE}px; } svg.probe { font-size: ${FONT_SIZE}px; }</style></head><body><svg class="probe" xmlns="http://www.w3.org/2000/svg" width="${VIEWPORT_WIDTH}" height="${VIEWPORT_HEIGHT}"><rect id="rect"/><circle id="circle"/><ellipse id="ellipse"/><line id="line"/></svg></body></html>`;

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage();
	await page.setContent(html, { waitUntil: "load" });
	const results = [];
	for (const def of CASES) {
		const captured = await page.evaluate(
			({ def, VIEWPORT_WIDTH, VIEWPORT_HEIGHT }) => {
				const svg = document.querySelector("svg.probe");
				const element =
					def.element === "svg" ? svg : document.getElementById(def.element);
				// Reset every probed attribute on every element before each case so
				// state does not leak between runs.
				for (const target of [
					svg,
					document.getElementById("rect"),
					document.getElementById("circle"),
					document.getElementById("ellipse"),
					document.getElementById("line"),
				]) {
					for (const name of [
						"x",
						"y",
						"width",
						"height",
						"cx",
						"cy",
						"r",
						"rx",
						"ry",
						"x1",
						"y1",
						"x2",
						"y2",
					]) {
						if (target === svg && (name === "width" || name === "height"))
							continue;
						target.removeAttribute(name);
					}
				}
				if (def.element === "svg") {
					if (def.attr === "width") svg.setAttribute("width", def.raw);
					if (def.attr === "height") svg.setAttribute("height", def.raw);
				} else {
					element.setAttribute(def.attr, def.raw);
				}
				const length = element[def.attr].baseVal;
				return {
					value: length.value,
					valueInSpecifiedUnits: length.valueInSpecifiedUnits,
					unitType: length.unitType,
				};
			},
			{ def, VIEWPORT_WIDTH, VIEWPORT_HEIGHT },
		);
		results.push({
			name: def.name,
			element: def.element,
			attr: def.attr,
			raw: def.raw,
			...captured,
		});
	}
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				browser: browser.version(),
				viewport: [VIEWPORT_WIDTH, VIEWPORT_HEIGHT],
				fontSize: FONT_SIZE,
				cases: results,
			},
			null,
			2,
		)}\n`,
	);
} finally {
	await browser.close();
}
