// Chrome 158 control for the bounded `<textPath>` admission (turbo-dom#667
// batch 6). This slice admits ONLY a straight-line path (a single `M…L…`
// segment with an optional `Z` close) referenced from a `<textPath>` whose
// text content is same-font simple ASCII and whose attributes are limited to
// `href` / `xlink:href`, `startOffset` (number or percent), `method="align"`
// (the default) and `spacing="auto"` (the default); any other combination
// stays rejected in this slice. The fixture also records a few explicit
// negative cases (`method="stretch"`, broken href, nested `<tspan>` inside
// `<textPath>`, cubic path and arc path, multi-subpath path) so follow-up
// batches can widen the admission against the same oracle.
//
// Chrome places each glyph with its advance midpoint on the path, rotated by
// the path tangent at that midpoint. For a straight single-segment path the
// tangent is constant (θ = atan2(d.y - b.y, d.x - a.x)), so the whole run
// is equivalent to a rotated horizontal text placed at `P0 + tangent *
// startOffset`. The fixture records Chrome's per-character
// `getStartPositionOfChar` / `getEndPositionOfChar` / `getExtentOfChar`, the
// text's `getBBox()` / `getBoundingClientRect()` and `getNumberOfChars()`,
// against the repo's Liberation Serif fixture face loaded as a `@font-face`
// web font (so the host install does not matter), at the pinned Chrome 158
// stable channel.
//
// Usage: CHROME_EXECUTABLE=… PLAYWRIGHT_CORE=… \
//   scripts/agent/record-chrome-control.sh svg-textpath <out.json>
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
		name: "straight-horizontal",
		fragment:
			'<defs><path id="p" d="M 10 50 L 400 50"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p">ABC</textPath></text>',
		admissible: true,
	},
	{
		name: "straight-horizontal-xlink",
		fragment:
			'<defs><path id="p" d="M 10 50 L 400 50"/></defs>' +
			'<text id="t" font-size="20"><textPath xlink:href="#p">ABC</textPath></text>',
		admissible: true,
	},
	{
		name: "straight-angled",
		fragment:
			'<defs><path id="p" d="M 10 100 L 310 40"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p">ABC</textPath></text>',
		admissible: true,
	},
	{
		name: "straight-vertical-down",
		fragment:
			'<defs><path id="p" d="M 100 10 L 100 300"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p">ABC</textPath></text>',
		admissible: true,
	},
	{
		name: "straight-with-start-offset-number",
		fragment:
			'<defs><path id="p" d="M 10 50 L 400 50"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p" startOffset="30">ABC</textPath></text>',
		admissible: true,
	},
	{
		name: "straight-with-start-offset-percent",
		fragment:
			'<defs><path id="p" d="M 10 50 L 410 50"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p" startOffset="25%">ABC</textPath></text>',
		admissible: true,
	},
	{
		name: "straight-with-z-close",
		fragment:
			'<defs><path id="p" d="M 10 50 L 400 50 Z"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p">ABC</textPath></text>',
		admissible: true,
	},
	{
		name: "method-stretch-rejected",
		fragment:
			'<defs><path id="p" d="M 10 50 L 400 50"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p" method="stretch">ABC</textPath></text>',
		admissible: false,
	},
	{
		name: "broken-href-rejected",
		fragment:
			'<defs><path id="p" d="M 10 50 L 400 50"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#missing">ABC</textPath></text>',
		admissible: false,
	},
	{
		name: "nested-tspan-in-textpath-rejected",
		fragment:
			'<defs><path id="p" d="M 10 50 L 400 50"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p">A<tspan>B</tspan>C</textPath></text>',
		admissible: false,
	},
	{
		name: "cubic-path-rejected",
		fragment:
			'<defs><path id="p" d="M 10 50 C 100 10 300 10 400 50"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p">ABC</textPath></text>',
		admissible: false,
	},
	{
		name: "arc-path-rejected",
		fragment:
			'<defs><path id="p" d="M 10 100 A 100 100 0 0 1 210 100"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p">ABC</textPath></text>',
		admissible: false,
	},
	{
		name: "multi-subpath-rejected",
		fragment:
			'<defs><path id="p" d="M 10 50 L 100 50 M 200 100 L 400 100"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p">ABC</textPath></text>',
		admissible: false,
	},
	{
		name: "text-length-rejected",
		fragment:
			'<defs><path id="p" d="M 10 50 L 400 50"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p" textLength="100">ABC</textPath></text>',
		admissible: false,
	},
];

const htmlPage = (fragment) =>
	`<!doctype html><html><head><meta charset="utf-8"><style>@font-face{font-family:probe;src:url(data:font/ttf;base64,${fontB64})}svg{font-family:probe}</style></head><body><svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="500" height="400">${fragment}</svg></body></html>`;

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
		const captured = await page.evaluate(() => {
			const text = document.getElementById("t");
			const numChars = text.getNumberOfChars();
			const chars = [];
			for (let i = 0; i < numChars; i++) {
				try {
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
				} catch (_) {
					chars.push(null);
				}
			}
			let computedTextLength = null;
			try {
				computedTextLength = text.getComputedTextLength();
			} catch (_) {}
			const bbox = text.getBBox();
			const ctm = text.getCTM();
			const ctmArr = ctm ? [ctm.a, ctm.b, ctm.c, ctm.d, ctm.e, ctm.f] : null;
			const crect = text.getBoundingClientRect();
			return {
				numChars,
				computedTextLength,
				bbox: [bbox.x, bbox.y, bbox.width, bbox.height],
				ctm: ctmArr,
				clientRect: [crect.x, crect.y, crect.width, crect.height],
				chars,
			};
		});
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
