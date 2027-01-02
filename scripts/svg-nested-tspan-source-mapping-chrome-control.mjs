// Chrome 158 control for bounded 2-level nested same-font
// `<text>A<tspan>B<tspan>C</tspan>D</tspan>E</text>` source mapping and
// geometry (turbo-dom#667 batch 4 bounded increment).
//
// Captures Chrome's per-character positions, extents and getBBox for root
// `<text>` and each `<tspan>` (outer and inner) under the pinned Chrome 158
// stable channel, using the repo's Liberation Serif fixture face loaded as a
// @font-face web font so nothing about the host install matters. Admission is
// widened to a single level of `<tspan>`-inside-`<tspan>` nesting when every
// descendant inherits the parent `<text>`'s certified font-family, font-size
// and run style, and when no positional, structural or visual override appears
// at any level. Deeper nesting (tspan > tspan > tspan) stays rejected, and a
// nested tspan overriding font-family or font-size stays rejected too.
//
// Usage: CHROME_EXECUTABLE=... PLAYWRIGHT_CORE=... \
//   scripts/agent/record-chrome-control.sh svg-nested-tspan-source-mapping <out.json>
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
		name: "nested-a-b-c-d-e",
		fragment:
			'<text id="t" x="10" y="30" font-size="20">A<tspan id="s1">B<tspan id="s2">C</tspan>D</tspan>E</text>',
		tspans: ["s1", "s2"],
		admissible: true,
	},
	{
		name: "nested-leading-inner",
		fragment:
			'<text id="t" x="10" y="30" font-size="20"><tspan id="s1"><tspan id="s2">AB</tspan>CD</tspan></text>',
		tspans: ["s1", "s2"],
		admissible: true,
	},
	{
		name: "nested-trailing-inner",
		fragment:
			'<text id="t" x="10" y="30" font-size="20"><tspan id="s1">AB<tspan id="s2">CD</tspan></tspan></text>',
		tspans: ["s1", "s2"],
		admissible: true,
	},
	{
		name: "nested-two-inner-siblings",
		fragment:
			'<text id="t" x="10" y="30" font-size="20"><tspan id="s1"><tspan id="s2">A</tspan><tspan id="s3">B</tspan></tspan></text>',
		tspans: ["s1", "s2", "s3"],
		admissible: true,
	},
	{
		name: "nested-font-size-16",
		fragment:
			'<text id="t" x="10" y="30" font-size="16">A<tspan id="s1">B<tspan id="s2">C</tspan>D</tspan>E</text>',
		tspans: ["s1", "s2"],
		admissible: true,
	},
	{
		name: "nested-only-inner",
		fragment:
			'<text id="t" x="10" y="30" font-size="20"><tspan id="s1"><tspan id="s2">AB</tspan></tspan></text>',
		tspans: ["s1", "s2"],
		admissible: true,
	},
	{
		name: "nested-inner-size-override-rejected",
		fragment:
			'<text id="t" x="10" y="30" font-size="20">A<tspan id="s1">B<tspan id="s2" font-size="14">C</tspan>D</tspan>E</text>',
		tspans: ["s1", "s2"],
		admissible: false,
	},
	{
		name: "nested-inner-family-override-rejected",
		fragment:
			'<text id="t" x="10" y="30" font-size="20">A<tspan id="s1">B<tspan id="s2" font-family="Courier New">C</tspan>D</tspan>E</text>',
		tspans: ["s1", "s2"],
		admissible: false,
	},
	{
		name: "nested-three-levels-rejected",
		fragment:
			'<text id="t" x="10" y="30" font-size="20">A<tspan id="s1">B<tspan id="s2">C<tspan id="s3">D</tspan></tspan></tspan>E</text>',
		tspans: ["s1", "s2", "s3"],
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
			return {
				numChars,
				computedTextLength: text.getComputedTextLength(),
				subStringLengthFull: text.getSubStringLength(0, numChars),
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
