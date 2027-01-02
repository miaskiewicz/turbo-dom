// Capture Chrome 158's `SVGPathElement.getTotalLength()` for the bounded
// `d`-attribute shapes turbo-dom-layout admits (turbo-dom#667). Each case
// names an SVG path `d` attribute; the probe builds an SVG, appends the
// `<path>` and reads `path.getTotalLength()`. The reviewed cases cover the
// straight-line, quadratic, cubic, smooth-cubic, smooth-quadratic and
// elliptical-arc segments the analytical length integrator must match to
// Blink's 1e-6 relative precision.
//
// Usage: CHROME_EXECUTABLE=… PLAYWRIGHT_CORE=… \
//   scripts/agent/record-chrome-control.sh svg-path-length <out.json>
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
	{ name: "straight-horizontal", d: "M 0 0 L 100 0" },
	{ name: "straight-vertical", d: "M 0 0 L 0 50" },
	{ name: "straight-diagonal-3-4-5", d: "M 10 10 L 40 50" },
	{ name: "two-segments-l", d: "M 0 0 L 100 0 L 100 50" },
	{ name: "hv-chain", d: "M 0 0 H 20 V 30 H -10 V 0" },
	{ name: "closed-triangle", d: "M 0 0 L 30 0 L 0 40 Z" },
	{ name: "relative-move-and-line", d: "m 10 10 l 20 0 l 0 20" },
	{ name: "implicit-line-after-move", d: "M 0 0 10 0 10 10" },
	{ name: "cubic-symmetric-arch", d: "M 0 0 C 0 10 10 10 10 0" },
	{ name: "cubic-long-s-curve", d: "M 0 0 C 50 0 50 100 100 100" },
	{ name: "cubic-chained", d: "M 0 0 C 0 10 10 10 10 0 C 10 -10 20 -10 20 0" },
	{ name: "smooth-cubic-after-c", d: "M 0 0 C 0 10 10 10 10 0 S 20 -10 20 0" },
	{ name: "quadratic-symmetric", d: "M 0 0 Q 1 1 2 0" },
	{ name: "quadratic-tall", d: "M 0 0 Q 5 20 10 0" },
	{ name: "smooth-quadratic-chain", d: "M 0 0 Q 5 10 10 0 T 20 0" },
	{ name: "arc-quarter-unit", d: "M 1 0 A 1 1 0 0 1 0 1" },
	{ name: "arc-180-sweep", d: "M 100 100 A 50 50 0 1 1 100 101" },
	{
		name: "arc-full-ellipse-two-halves",
		d: "M 3 0 A 3 4 0 0 1 -3 0 A 3 4 0 0 1 3 0",
	},
	{ name: "arc-45deg-rotated-ellipse", d: "M 0 0 A 30 20 45 0 1 60 40" },
	{ name: "arc-large-sweep-ellipse", d: "M 10 10 A 40 30 0 1 0 80 10" },
	{ name: "arc-small-sweep0", d: "M 100 100 A 100 100 0 0 0 200 200" },
	{
		name: "letter-u-like",
		d: "M 0 0 L 0 80 Q 0 100 20 100 L 60 100 Q 80 100 80 80 L 80 0",
	},
	{
		name: "mixed-curves",
		d: "M 0 0 L 50 0 C 50 20 70 20 70 40 A 10 10 0 0 1 80 50 Z",
	},
	{ name: "move-only-is-zero", d: "M 100 100" },
	{ name: "empty-is-zero", d: "" },
];

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage();
	await page.setContent(
		'<!doctype html><svg xmlns="http://www.w3.org/2000/svg" width="500" height="500"></svg>',
	);
	const results = await page.evaluate((cases) => {
		const svg = document.querySelector("svg");
		const out = [];
		for (const spec of cases) {
			while (svg.firstChild) svg.removeChild(svg.firstChild);
			const p = document.createElementNS("http://www.w3.org/2000/svg", "path");
			p.setAttribute("d", spec.d);
			svg.appendChild(p);
			const length = p.getTotalLength();
			out.push({ name: spec.name, d: spec.d, length });
		}
		return out;
	}, CASES);
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				about:
					"Chrome 158 SVGPathElement.getTotalLength() parity controls for turbo-dom#667. Each case names a path `d` attribute and Chrome's returned total length in user units.",
				browser: browser.version(),
				generatedBy: "scripts/svg-path-length-chrome-control.mjs",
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
