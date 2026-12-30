// Chrome 158 control for bounded `<text>` positioning parity
// ([miaskiewicz/turbo-dom#667]): `text-anchor` (start / middle / end),
// per-character `x` and `y` lists, and `textLength` paired with
// `lengthAdjust` (`spacing` and `spacingAndGlyphs`). The probe appends a
// `<text id="t">HELLO</text>` under a fixed Liberation Serif `@font-face`
// web font so the host install does not matter, then records Chrome's
// `getBBox()` rectangle for each case.
//
// Usage: CHROME_EXECUTABLE=… PLAYWRIGHT_CORE=… \
//   scripts/agent/record-chrome-control.sh svg-text-anchor-extremes <out.json>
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

const TEXT = "HELLO";
const FONT_SIZE = 20;
const BASELINE_Y = 60;

const CASES = [
	// text-anchor × x-list sizes (1, 3, 5) — 9 cases.
	{
		name: "anchor-start-x1",
		anchor: "start",
		x: "20",
		y: String(BASELINE_Y),
	},
	{
		name: "anchor-start-x3",
		anchor: "start",
		x: "20 50 80",
		y: String(BASELINE_Y),
	},
	{
		name: "anchor-start-x5",
		anchor: "start",
		x: "20 40 60 80 100",
		y: String(BASELINE_Y),
	},
	{
		name: "anchor-middle-x1",
		anchor: "middle",
		x: "150",
		y: String(BASELINE_Y),
	},
	{
		name: "anchor-middle-x3",
		anchor: "middle",
		x: "120 150 180",
		y: String(BASELINE_Y),
	},
	{
		name: "anchor-middle-x5",
		anchor: "middle",
		x: "100 125 150 175 200",
		y: String(BASELINE_Y),
	},
	{
		name: "anchor-end-x1",
		anchor: "end",
		x: "280",
		y: String(BASELINE_Y),
	},
	{
		name: "anchor-end-x3",
		anchor: "end",
		x: "220 250 280",
		y: String(BASELINE_Y),
	},
	{
		name: "anchor-end-x5",
		anchor: "end",
		x: "200 220 240 260 280",
		y: String(BASELINE_Y),
	},
	// y-list and combined per-char positioning (2 cases).
	{
		name: "anchor-start-y5",
		anchor: "start",
		x: "20",
		y: "40 50 60 70 80",
	},
	{
		name: "anchor-start-xy3",
		anchor: "start",
		x: "20 50 80",
		y: "40 60 80",
	},
	// textLength × lengthAdjust (4 cases) with anchor=start, x=20.
	{
		name: "anchor-start-tl-short-spacing",
		anchor: "start",
		x: "20",
		y: String(BASELINE_Y),
		textLength: 40,
		lengthAdjust: "spacing",
	},
	{
		name: "anchor-start-tl-long-spacing",
		anchor: "start",
		x: "20",
		y: String(BASELINE_Y),
		textLength: 120,
		lengthAdjust: "spacing",
	},
	{
		name: "anchor-start-tl-short-glyphs",
		anchor: "start",
		x: "20",
		y: String(BASELINE_Y),
		textLength: 40,
		lengthAdjust: "spacingAndGlyphs",
	},
	{
		name: "anchor-start-tl-long-glyphs",
		anchor: "start",
		x: "20",
		y: String(BASELINE_Y),
		textLength: 120,
		lengthAdjust: "spacingAndGlyphs",
	},
	// Combined anchor=middle with textLength.
	{
		name: "anchor-middle-tl-spacing",
		anchor: "middle",
		x: "150",
		y: String(BASELINE_Y),
		textLength: 80,
		lengthAdjust: "spacing",
	},
];

if (CASES.length !== 16)
	throw new Error(`expected 16 cases, got ${CASES.length}`);

const fragment = (c) => {
	const attrs = [
		`id="t"`,
		`x="${c.x}"`,
		`y="${c.y}"`,
		`font-size="${FONT_SIZE}"`,
		`text-anchor="${c.anchor}"`,
	];
	if (c.textLength !== undefined) {
		attrs.push(`textLength="${c.textLength}"`);
		attrs.push(`lengthAdjust="${c.lengthAdjust}"`);
	}
	return `<text ${attrs.join(" ")}>${TEXT}</text>`;
};

const htmlPage = (frag) =>
	`<!doctype html><html><head><meta charset="utf-8"><style>@font-face{font-family:probe;src:url(data:font/ttf;base64,${fontB64})}svg{font-family:probe}</style></head><body><svg xmlns="http://www.w3.org/2000/svg" width="500" height="200">${frag}</svg></body></html>`;

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage();
	const cases = [];
	for (const c of CASES) {
		await page.setContent(htmlPage(fragment(c)), { waitUntil: "load" });
		await page.evaluate(() => document.fonts.ready);
		const captured = await page.evaluate(() => {
			const text = document.getElementById("t");
			const bbox = text.getBBox();
			const computed = text.getComputedTextLength();
			return {
				bbox: [bbox.x, bbox.y, bbox.width, bbox.height],
				computedTextLength: computed,
			};
		});
		cases.push({
			name: c.name,
			text: TEXT,
			fontSize: FONT_SIZE,
			anchor: c.anchor,
			x: c.x,
			y: c.y,
			textLength: c.textLength ?? null,
			lengthAdjust: c.lengthAdjust ?? null,
			...captured,
		});
	}
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				about:
					"Chrome 158 parity for turbo-dom-layout's `svg_text_anchor_rect` admission (turbo-dom#667): text-anchor, per-char x/y lists, and textLength + lengthAdjust. Each case records Chrome's `<text>` getBBox() rectangle and getComputedTextLength().",
				browser: browser.version(),
				fontSha256,
				generatedBy: "scripts/svg-text-anchor-extremes-chrome-control.mjs",
				capturedAt: new Date().toISOString().slice(0, 10),
				cases,
			},
			null,
			2,
		)}\n`,
	);
} finally {
	await browser.close();
}
