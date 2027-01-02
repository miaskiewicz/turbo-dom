// Chrome 158 control for the bounded curved `<textPath>` admission
// (turbo-dom#667 batch 7). This slice widens the straight-path admission
// (`svg-textpath-chrome-control.mjs`) to a single cubic Bezier `M a b C c1
// c2 c3 c4 c5 c6 [Z]` segment and a single elliptic arc `M a b A rx ry rot
// large sweep ex ey [Z]` segment. Multi-segment paths, mixed command
// sequences, degenerate arcs (rx=0 or ry=0) and nested tspan children stay
// rejected. The admitted `<textPath>` attribute shape is unchanged
// (`href` / `xlink:href`, `startOffset`, `method="align"`, `spacing="auto"`).
//
// Chrome places each glyph with its advance midpoint on the path, rotated
// by the tangent at that midpoint; for a curve the tangent varies per
// glyph, so each character admits its own 2D affine instead of a single
// run-level matrix. The fixture captures per-character
// `getStartPositionOfChar` / `getEndPositionOfChar` / `getExtentOfChar`,
// the text's `getBBox()` / `getBoundingClientRect()` and
// `getNumberOfChars()`, against the repo's Liberation Serif fixture face
// loaded as a `@font-face` web font (so the host install does not matter),
// at the pinned Chrome 158 stable channel.
//
// Usage: CHROME_EXECUTABLE=… PLAYWRIGHT_CORE=… \
//   scripts/agent/record-chrome-control.sh svg-textpath-curves <out.json>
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
		name: "cubic-shallow",
		fragment:
			'<defs><path id="p" d="M 20 100 C 100 20 300 20 380 100"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p">ABC</textPath></text>',
		admissible: true,
	},
	{
		name: "cubic-inflection",
		fragment:
			'<defs><path id="p" d="M 20 100 C 150 20 250 180 380 100"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p">ABC</textPath></text>',
		admissible: true,
	},
	{
		name: "cubic-with-start-offset-number",
		fragment:
			'<defs><path id="p" d="M 20 100 C 100 20 300 20 380 100"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p" startOffset="40">ABC</textPath></text>',
		admissible: true,
	},
	{
		name: "cubic-with-start-offset-percent",
		fragment:
			'<defs><path id="p" d="M 20 100 C 100 20 300 20 380 100"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p" startOffset="20%">ABC</textPath></text>',
		admissible: true,
	},
	{
		name: "arc-quarter-circle",
		fragment:
			'<defs><path id="p" d="M 100 100 A 100 100 0 0 1 200 200"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p">ABC</textPath></text>',
		admissible: true,
	},
	{
		name: "arc-large-sweep1",
		fragment:
			'<defs><path id="p" d="M 60 150 A 90 90 0 1 1 240 150"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p">ABC</textPath></text>',
		admissible: true,
	},
	{
		name: "arc-sweep0",
		fragment:
			'<defs><path id="p" d="M 100 100 A 100 100 0 0 0 200 200"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p">ABC</textPath></text>',
		admissible: true,
	},
	{
		name: "arc-with-start-offset-percent",
		fragment:
			'<defs><path id="p" d="M 100 100 A 100 100 0 0 1 200 200"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p" startOffset="25%">ABC</textPath></text>',
		admissible: true,
	},
	{
		name: "arc-with-z-close",
		fragment:
			'<defs><path id="p" d="M 100 100 A 100 100 0 0 1 200 200 Z"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p">ABC</textPath></text>',
		admissible: true,
	},
	{
		name: "cubic-multi-segment-rejected",
		fragment:
			'<defs><path id="p" d="M 20 100 L 100 100 C 150 20 250 20 300 100"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p">ABC</textPath></text>',
		admissible: false,
	},
	{
		name: "arc-degenerate-rx-rejected",
		fragment:
			'<defs><path id="p" d="M 100 100 A 0 100 0 0 1 200 200"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p">ABC</textPath></text>',
		admissible: false,
	},
	{
		name: "cubic-nested-tspan-rejected",
		fragment:
			'<defs><path id="p" d="M 20 100 C 100 20 300 20 380 100"/></defs>' +
			'<text id="t" font-size="20"><textPath href="#p">A<tspan>B</tspan>C</textPath></text>',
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
					const rot = text.getRotationOfChar(i);
					chars.push({
						startX: s.x,
						startY: s.y,
						endX: e.x,
						endY: e.y,
						extentX: r.x,
						extentY: r.y,
						extentWidth: r.width,
						extentHeight: r.height,
						rotation: rot,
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
