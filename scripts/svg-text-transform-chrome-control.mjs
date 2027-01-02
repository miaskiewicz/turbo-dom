// Chrome 158 control for the bounded `<text transform="…">AB<tspan>CD</tspan></text>`
// admission (turbo-dom#667 batch 5). Records Chrome's per-character positions,
// per-tspan geometry, `getBBox()` (local, pre-transform), `getCTM()` matrix
// and `getBoundingClientRect()` (post-transform) under the pinned Chrome 158
// stable channel, using the repo's Liberation Serif fixture face loaded as a
// @font-face web font so the host install does not matter. The admission is
// widened to a `transform` attribute on the ROOT `<text>` only, carrying a
// single `translate(…)`, pure `rotate(…)` or pure-rotation `matrix(…)`
// (orthonormal 2x2 with det=1). Blink re-shapes `scale(…)` and non-rotation
// `matrix(…)` at the effective device-zoom size, so those stay rejected in
// this slice (see batch-notes in the admit path); `<tspan transform>`,
// `translate3d(…)` and `skewX(…)` stay rejected too.
//
// Usage: CHROME_EXECUTABLE=… PLAYWRIGHT_CORE=… \
//   scripts/agent/record-chrome-control.sh svg-text-transform <out.json>
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "..");
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw new Error("--chrome, --out and PLAYWRIGHT_CORE are required");
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);

const fontPath = join(
	repo,
	"crates/turbo-dom-layout/assets/fonts/liberation-serif/LiberationSerif-Regular.ttf",
);
const fontBytes = readFileSync(fontPath);
const fontB64 = fontBytes.toString("base64");
const fontSha256 = createHash("sha256").update(fontBytes).digest("hex");

const CASES = [
	{
		name: "translate-x-only",
		fragment:
			'<text id="t" x="10" y="30" font-size="20" transform="translate(7)">AB<tspan id="s1">CD</tspan></text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "translate-x-y",
		fragment:
			'<text id="t" x="10" y="30" font-size="20" transform="translate(7, 5)">AB<tspan id="s1">CD</tspan></text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "scale-uniform",
		fragment:
			'<text id="t" x="10" y="30" font-size="20" transform="scale(2)">AB<tspan id="s1">CD</tspan></text>',
		tspans: ["s1"],
		admissible: false,
	},
	{
		name: "scale-non-uniform",
		fragment:
			'<text id="t" x="10" y="30" font-size="20" transform="scale(2 3)">AB<tspan id="s1">CD</tspan></text>',
		tspans: ["s1"],
		admissible: false,
	},
	{
		name: "scale-identity",
		fragment:
			'<text id="t" x="10" y="30" font-size="20" transform="scale(1)">AB<tspan id="s1">CD</tspan></text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "rotate-90",
		fragment:
			'<text id="t" x="10" y="30" font-size="20" transform="rotate(90)">AB<tspan id="s1">CD</tspan></text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "matrix-pure-rotation",
		fragment:
			'<text id="t" x="10" y="30" font-size="20" transform="matrix(0 1 -1 0 25 40)">AB<tspan id="s1">CD</tspan></text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "rotate-45",
		fragment:
			'<text id="t" x="10" y="30" font-size="20" transform="rotate(45)">AB<tspan id="s1">CD</tspan></text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "rotate-45-origin",
		fragment:
			'<text id="t" x="10" y="30" font-size="20" transform="rotate(45 50 50)">AB<tspan id="s1">CD</tspan></text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "matrix-identity-translate",
		fragment:
			'<text id="t" x="10" y="30" font-size="20" transform="matrix(1 0 0 1 10 20)">AB<tspan id="s1">CD</tspan></text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "matrix-scale-translate",
		fragment:
			'<text id="t" x="10" y="30" font-size="20" transform="matrix(2 0 0 2 3 4)">AB<tspan id="s1">CD</tspan></text>',
		tspans: ["s1"],
		admissible: false,
	},
	{
		name: "plain-text-translate",
		fragment:
			'<text id="t" x="10" y="30" font-size="20" transform="translate(12 3)">ABCD</text>',
		tspans: [],
		admissible: true,
	},
	{
		name: "tspan-transform-rejected",
		fragment:
			'<text id="t" x="10" y="30" font-size="20">A<tspan id="s1" transform="translate(5)">B</tspan></text>',
		tspans: ["s1"],
		admissible: false,
	},
	{
		name: "skew-x-rejected",
		fragment:
			'<text id="t" x="10" y="30" font-size="20" transform="skewX(30)">ABCD</text>',
		tspans: [],
		admissible: false,
	},
	{
		name: "translate-3d-rejected",
		fragment:
			'<text id="t" x="10" y="30" font-size="20" transform="translate3d(5, 6, 0)">ABCD</text>',
		tspans: [],
		admissible: false,
	},
];

const htmlPage = (fragment) =>
	`<!doctype html><html><head><meta charset="utf-8"><style>@font-face{font-family:probe;src:url(data:font/ttf;base64,${fontB64})}svg{font-family:probe}</style></head><body><svg xmlns="http://www.w3.org/2000/svg" width="500" height="300">${fragment}</svg></body></html>`;

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage();
	const cases = [];
	for (const def of CASES) {
		await page.setContent(htmlPage(def.fragment), { waitUntil: "load" });
		await page.evaluate(() => document.fonts.ready);
		const captured = await page.evaluate((tspanIds) => {
			const text = document.getElementById("t");
			const numChars = text.getNumberOfChars();
			const chars = [];
			for (let i = 0; i < numChars; i++) {
				const s = text.getStartPositionOfChar(i);
				const e = text.getEndPositionOfChar(i);
				const r = text.getExtentOfChar(i);
				chars.push({
					startX: s.x,
					startY: s.y,
					endX: e.x,
					endY: e.y,
					extentX: r.x,
					extentY: r.y,
					extentWidth: r.width,
					extentHeight: r.height,
				});
			}
			const bbox = text.getBBox();
			const ctm = text.getCTM();
			const ctmArr = ctm ? [ctm.a, ctm.b, ctm.c, ctm.d, ctm.e, ctm.f] : null;
			const crect = text.getBoundingClientRect();
			const tspans = tspanIds.map((id) => {
				const node = document.getElementById(id);
				const tb = node.getBBox();
				return {
					id,
					bbox: [tb.x, tb.y, tb.width, tb.height],
					numChars: node.getNumberOfChars(),
				};
			});
			return {
				numChars,
				computedTextLength: text.getComputedTextLength(),
				bbox: [bbox.x, bbox.y, bbox.width, bbox.height],
				ctm: ctmArr,
				clientRect: [crect.x, crect.y, crect.width, crect.height],
				chars,
				tspans,
			};
		}, def.tspans);
		cases.push({
			name: def.name,
			admissible: def.admissible,
			...captured,
		});
	}
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{ browser: browser.version(), fontSha256, cases },
			null,
			2,
		)}\n`,
	);
} finally {
	await browser.close();
}
