// Chrome 158 control for multi-font `<svg><text font-family=A>AB<tspan
// font-family=B>CD</tspan>EF</text></svg>` admission (turbo-dom#667, multi-font
// batch). Captures Chrome's per-character positions, extents and getBBox for
// the root `<text>` and each `<tspan>` under the pinned Chrome 158 stable
// channel, using three repo fixture fonts (Liberation Serif / Inter / Fira
// Code) loaded as `@font-face` web fonts so nothing about the host install
// matters.
//
// The admission accepts a `<tspan>` whose `font-family` resolves to a
// certified fixture face different from the enclosing `<text>`'s, keeps the
// cursor advancing by each run's own shaped width with no cross-font kerning
// gap, and still rejects a `<tspan>` whose `font-family` names an unknown
// face or whose `font-size` differs from the parent `<text>` (still out of
// scope for this slice).
//
// Usage: CHROME_EXECUTABLE=... PLAYWRIGHT_CORE=... \
//   scripts/agent/record-chrome-control.sh svg-multi-font-tspan <out.json>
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

const fontDir = join(repo, "crates/turbo-dom-layout/assets/fonts");
const faceFiles = {
	"probe-serif": join(fontDir, "liberation-serif/LiberationSerif-Regular.ttf"),
	"probe-sans": join(fontDir, "inter/Inter-Regular.otf"),
	"probe-mono": join(fontDir, "fira-code/FiraCode-Regular.ttf"),
};
const faces = {};
const fontSha256 = {};
for (const [family, path] of Object.entries(faceFiles)) {
	const bytes = readFileSync(path);
	faces[family] = bytes.toString("base64");
	fontSha256[family] = createHash("sha256").update(bytes).digest("hex");
}

const CASES = [
	{
		name: "serif-text-sans-tspan",
		fragment:
			'<text id="t" x="10" y="30" font-family="probe-serif" font-size="20">AB<tspan id="s1" font-family="probe-sans">CD</tspan>EF</text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "sans-text-mono-tspan",
		fragment:
			'<text id="t" x="10" y="30" font-family="probe-sans" font-size="20">AB<tspan id="s1" font-family="probe-mono">CD</tspan>EF</text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "serif-text-mono-tspan-leading",
		fragment:
			'<text id="t" x="10" y="30" font-family="probe-serif" font-size="20"><tspan id="s1" font-family="probe-mono">AB</tspan>CD</text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "serif-text-sans-tspan-trailing",
		fragment:
			'<text id="t" x="10" y="30" font-family="probe-serif" font-size="20">ABCD<tspan id="s1" font-family="probe-sans">EF</tspan></text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "two-switches-sans-serif-sans",
		fragment:
			'<text id="t" x="10" y="30" font-family="probe-sans" font-size="20">A<tspan id="s1" font-family="probe-serif">B</tspan>C<tspan id="s2" font-family="probe-serif">D</tspan>E</text>',
		tspans: ["s1", "s2"],
		admissible: true,
	},
	{
		name: "two-switches-serif-sans-mono",
		fragment:
			'<text id="t" x="10" y="30" font-family="probe-serif" font-size="20">A<tspan id="s1" font-family="probe-sans">B</tspan>C<tspan id="s2" font-family="probe-mono">D</tspan>E</text>',
		tspans: ["s1", "s2"],
		admissible: true,
	},
	{
		name: "same-font-still-admits",
		fragment:
			'<text id="t" x="10" y="30" font-family="probe-serif" font-size="20">AB<tspan id="s1" font-family="probe-serif">CD</tspan></text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "shifted-origin-multi-font",
		fragment:
			'<text id="t" x="50" y="100" font-family="probe-serif" font-size="20">AB<tspan id="s1" font-family="probe-sans">CD</tspan></text>',
		tspans: ["s1"],
		admissible: true,
	},
	{
		name: "unknown-family-rejected",
		fragment:
			'<text id="t" x="10" y="30" font-family="probe-serif" font-size="20">A<tspan id="s1" font-family="does-not-exist-family">B</tspan></text>',
		tspans: ["s1"],
		admissible: false,
	},
	{
		name: "tspan-font-size-override-rejected",
		fragment:
			'<text id="t" x="10" y="30" font-family="probe-serif" font-size="20">A<tspan id="s1" font-family="probe-sans" font-size="14">B</tspan></text>',
		tspans: ["s1"],
		admissible: false,
	},
];

const faceRules = Object.entries(faces)
	.map(
		([family, b64]) =>
			`@font-face{font-family:${family};src:url(data:font/ttf;base64,${b64})}`,
	)
	.join("");

const htmlPage = (fragment) =>
	`<!doctype html><html><head><meta charset="utf-8"><style>${faceRules}</style></head><body><svg xmlns="http://www.w3.org/2000/svg" width="500" height="200">${fragment}</svg></body></html>`;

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
				bbox: [bbox.x, bbox.y, bbox.width, bbox.height],
				chars,
				tspans,
			};
		}, def.tspans);
		cases.push({ name: def.name, admissible: def.admissible, ...captured });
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
