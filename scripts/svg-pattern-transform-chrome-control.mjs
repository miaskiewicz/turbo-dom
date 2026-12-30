// Capture Chrome 158's resolved `<pattern patternTransform=...>` matrix for
// turbo-dom-layout's `svg_pattern_transform` accessor (turbo-dom#667). Each
// case names a `patternTransform` attribute, the pattern's `patternUnits` and
// `patternContentUnits`, and — for the `objectBoundingBox` cases — a chosen
// bbox. Chrome reports two signals:
//
//   1. `patternTransform.baseVal.consolidate().matrix` — Chrome's own parse of
//      the attribute into one `SVGMatrix`.
//   2. The composed pattern-to-user-space matrix turbo-dom-layout exposes:
//      `userSpaceOnUse` → the consolidated patternTransform; `objectBoundingBox`
//      → `translate(bbox_x, bbox_y) · scale(bbox_w, bbox_h) · consolidated`.
//
// Both are captured so the Rust test can byte-check our parse against
// Chrome and our composition against the JS-computed expected matrix.
//
// Usage: CHROME_EXECUTABLE=… PLAYWRIGHT_CORE=… \
//   scripts/agent/record-chrome-control.sh svg-pattern-transform <out.json>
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

const CASES = [
	{
		name: "userSpaceOnUse-identity",
		patternTransform: "",
		patternUnits: "userSpaceOnUse",
		patternContentUnits: "userSpaceOnUse",
		bbox: [0, 0, 100, 50],
	},
	{
		name: "userSpaceOnUse-matrix",
		patternTransform: "matrix(1 0 0 1 10 20)",
		patternUnits: "userSpaceOnUse",
		patternContentUnits: "userSpaceOnUse",
		bbox: [0, 0, 100, 50],
	},
	{
		name: "userSpaceOnUse-translate",
		patternTransform: "translate(5 7)",
		patternUnits: "userSpaceOnUse",
		patternContentUnits: "userSpaceOnUse",
		bbox: [0, 0, 100, 50],
	},
	{
		name: "userSpaceOnUse-rotate",
		patternTransform: "rotate(30)",
		patternUnits: "userSpaceOnUse",
		patternContentUnits: "userSpaceOnUse",
		bbox: [0, 0, 100, 50],
	},
	{
		name: "userSpaceOnUse-scale-xy",
		patternTransform: "scale(2 3)",
		patternUnits: "userSpaceOnUse",
		patternContentUnits: "userSpaceOnUse",
		bbox: [0, 0, 100, 50],
	},
	{
		name: "userSpaceOnUse-composed",
		patternTransform: "translate(10 20) rotate(45) scale(2)",
		patternUnits: "userSpaceOnUse",
		patternContentUnits: "userSpaceOnUse",
		bbox: [0, 0, 100, 50],
	},
	{
		name: "objectBoundingBox-identity",
		patternTransform: "",
		patternUnits: "objectBoundingBox",
		patternContentUnits: "userSpaceOnUse",
		bbox: [0, 0, 100, 50],
	},
	{
		name: "objectBoundingBox-translate",
		patternTransform: "translate(0.5 0.5)",
		patternUnits: "objectBoundingBox",
		patternContentUnits: "userSpaceOnUse",
		bbox: [10, 20, 100, 50],
	},
	{
		name: "objectBoundingBox-rotate",
		patternTransform: "rotate(90)",
		patternUnits: "objectBoundingBox",
		patternContentUnits: "objectBoundingBox",
		bbox: [0, 0, 100, 100],
	},
	{
		name: "objectBoundingBox-scale",
		patternTransform: "scale(0.5)",
		patternUnits: "objectBoundingBox",
		patternContentUnits: "userSpaceOnUse",
		bbox: [0, 0, 200, 100],
	},
	{
		name: "objectBoundingBox-matrix",
		patternTransform: "matrix(2 0 0 2 0.1 0.1)",
		patternUnits: "objectBoundingBox",
		patternContentUnits: "objectBoundingBox",
		bbox: [0, 0, 80, 60],
	},
	{
		name: "objectBoundingBox-composed",
		patternTransform: "translate(0.25 0.25) rotate(30)",
		patternUnits: "objectBoundingBox",
		patternContentUnits: "objectBoundingBox",
		bbox: [50, 50, 200, 200],
	},
];

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage();
	await page.setContent(
		'<!doctype html><svg xmlns="http://www.w3.org/2000/svg" width="500" height="500"><defs></defs></svg>',
	);
	const results = await page.evaluate((cases) => {
		const SVG_NS = "http://www.w3.org/2000/svg";
		const svg = document.querySelector("svg");
		const defs = svg.querySelector("defs");
		const asArray = (m) => [m.a, m.b, m.c, m.d, m.e, m.f];
		// Row-major 2D affine multiply `(a·b)`.
		const mul = (a, b) => [
			a[0] * b[0] + a[2] * b[1],
			a[1] * b[0] + a[3] * b[1],
			a[0] * b[2] + a[2] * b[3],
			a[1] * b[2] + a[3] * b[3],
			a[0] * b[4] + a[2] * b[5] + a[4],
			a[1] * b[4] + a[3] * b[5] + a[5],
		];
		const out = [];
		for (const spec of cases) {
			while (defs.firstChild) defs.removeChild(defs.firstChild);
			const pat = document.createElementNS(SVG_NS, "pattern");
			pat.setAttribute("id", "p");
			pat.setAttribute("patternUnits", spec.patternUnits);
			pat.setAttribute("patternContentUnits", spec.patternContentUnits);
			if (spec.patternTransform)
				pat.setAttribute("patternTransform", spec.patternTransform);
			defs.appendChild(pat);
			// Chrome's own parse of the attribute (identity when attribute absent
			// or resolves to a no-op list).
			const list = pat.patternTransform.baseVal;
			const consolidated =
				list.numberOfItems === 0
					? [1, 0, 0, 1, 0, 0]
					: asArray(list.consolidate().matrix);
			// Compose per the pattern-to-user-space mapping the task specifies.
			const [bx, by, bw, bh] = spec.bbox;
			const composed =
				spec.patternUnits === "objectBoundingBox"
					? mul(mul([1, 0, 0, 1, bx, by], [bw, 0, 0, bh, 0, 0]), consolidated)
					: consolidated;
			out.push({
				name: spec.name,
				patternTransform: spec.patternTransform,
				patternUnits: spec.patternUnits,
				patternContentUnits: spec.patternContentUnits,
				bbox: spec.bbox,
				consolidated,
				composed,
			});
		}
		return out;
	}, CASES);
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				about:
					"Chrome 158 `<pattern patternTransform=...>` parity controls for turbo-dom#667. For each case Chrome reports the consolidated patternTransform matrix (its own parse) and the pattern-to-user-space matrix composed per patternUnits.",
				browser: browser.version(),
				generatedBy: "scripts/svg-pattern-transform-chrome-control.mjs",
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
