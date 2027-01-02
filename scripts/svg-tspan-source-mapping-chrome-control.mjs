// Chrome 158 control for same-font `<svg><text>AB<tspan>CD</tspan></text></svg>`
// source mapping and geometry (turbo-dom#667, batch 2 bounded increment).
//
// Captures Chrome's per-character positions, extents and getBBox for root
// `<text>` and each `<tspan>` under the pinned Chrome 158 stable channel, using
// the repo's Liberation Serif fixture face loaded as a @font-face web font so
// nothing about the host install matters. One guarded admission case (same
// typeface across `<text>` and tspan, no transform / rotate / x-array /
// textLength, no nested tspan, no SMIL / textPath / dy-rotate per-glyph lists,
// no CSS filter) plus one negative (differing font family on tspan) so the
// admission can be driven red-then-green.
//
// Usage: CHROME_EXECUTABLE=... PLAYWRIGHT_CORE=... \
//   scripts/agent/record-chrome-control.sh svg-tspan-source-mapping <out.json>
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
		name: "baseline-ab-tspan-cd",
		fragment:
			'<text id="t" x="10" y="30" font-size="20">AB<tspan id="s1">CD</tspan></text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "text-origin-shift",
		fragment:
			'<text id="t" x="50" y="100" font-size="20">AB<tspan id="s1">CD</tspan></text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "font-size-16",
		fragment:
			'<text id="t" x="10" y="30" font-size="16">AB<tspan id="s1">CD</tspan></text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "multi-tspan",
		fragment:
			'<text id="t" x="10" y="30" font-size="20">A<tspan id="s1">B</tspan>C<tspan id="s2">D</tspan></text>',
		tspans: ["s1", "s2"],
		admissible: true,
	},
	{
		name: "tspan-only-single-child",
		fragment:
			'<text id="t" x="10" y="30" font-size="20"><tspan id="s1">ABCD</tspan></text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "baseline-ab-tspan-cd-size-10",
		fragment:
			'<text id="t" x="10" y="30" font-size="10">AB<tspan id="s1">CD</tspan></text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "trailing-text-after-tspan",
		fragment:
			'<text id="t" x="10" y="30" font-size="20">A<tspan id="s1">B</tspan>CD</text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "leading-tspan-trailing-text",
		fragment:
			'<text id="t" x="10" y="30" font-size="20"><tspan id="s1">AB</tspan>CD</text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "text-only-no-tspan",
		fragment: '<text id="t" x="10" y="30" font-size="20">ABCD</text>',
		tspans: [],
		admissible: true,
	},
	{
		name: "differing-font-family-rejected",
		fragment:
			'<text id="t" x="10" y="30" font-size="20">A<tspan id="s1" font-family="Courier New">B</tspan></text>',
		tspans: ["s1"],
		admissible: false,
	},
];

const htmlPage = (fragment) =>
	`<!doctype html><html><head><meta charset="utf-8"><style>@font-face{font-family:probe;src:url(data:font/ttf;base64,${fontB64})}svg{font-family:probe}</style></head><body><svg xmlns="http://www.w3.org/2000/svg" width="500" height="200">${fragment}</svg></body></html>`;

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
			const tspans = tspanIds.map((id) => {
				const node = document.getElementById(id);
				const tb = node.getBBox();
				return {
					id,
					bbox: [tb.x, tb.y, tb.width, tb.height],
					numChars: node.getNumberOfChars(),
				};
			});
			const subStringFull = text.getSubStringLength(0, numChars);
			let subStringFirstTwo = null;
			let subStringAcrossBoundary = null;
			if (numChars >= 2) subStringFirstTwo = text.getSubStringLength(0, 2);
			if (numChars >= 4)
				subStringAcrossBoundary = text.getSubStringLength(1, 2);
			return {
				numChars,
				computedTextLength: text.getComputedTextLength(),
				subStringLengthFull: subStringFull,
				subStringLengthFirstTwo: subStringFirstTwo,
				subStringLengthAcrossBoundary: subStringAcrossBoundary,
				bbox: [bbox.x, bbox.y, bbox.width, bbox.height],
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
