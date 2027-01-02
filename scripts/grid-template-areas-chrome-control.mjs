import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out) throw new Error("Pass --chrome and --out");
const hash = (data) => createHash("sha256").update(data).digest("hex");
const executable = hash(readFileSync(values.chrome));
if (
	executable !==
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
)
	throw new Error("Chrome pin mismatch");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
});
try {
	const version = browser.version();
	if (version !== "158.0.8127.88") throw new Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 1200, height: 800 },
		deviceScaleFactor: 1,
	});
	const specs = [
		{
			id: "simple-2x2-full",
			areas: ['"a a"', '"a a"'],
			rows: 2,
			cols: 2,
			query: "a",
		},
		{
			id: "simple-column-rect",
			areas: ['"a"', '"a"'],
			rows: 2,
			cols: 1,
			query: "a",
		},
		{
			id: "three-cols-a",
			areas: ['"a b c"'],
			rows: 1,
			cols: 3,
			query: "a",
		},
		{
			id: "three-cols-b",
			areas: ['"a b c"'],
			rows: 1,
			cols: 3,
			query: "b",
		},
		{
			id: "three-cols-c",
			areas: ['"a b c"'],
			rows: 1,
			cols: 3,
			query: "c",
		},
		{
			id: "holy-grail-header",
			areas: ['"h h h"', '"n m s"', '"f f f"'],
			rows: 3,
			cols: 3,
			query: "h",
		},
		{
			id: "holy-grail-nav",
			areas: ['"h h h"', '"n m s"', '"f f f"'],
			rows: 3,
			cols: 3,
			query: "n",
		},
		{
			id: "holy-grail-main-wide",
			areas: ['"h h h"', '"n m m"', '"f f f"'],
			rows: 3,
			cols: 3,
			query: "m",
		},
		{
			id: "holy-grail-foot",
			areas: ['"h h h"', '"n m m"', '"f f f"'],
			rows: 3,
			cols: 3,
			query: "f",
		},
		{
			id: "all-same-3x3",
			areas: ['"a a a"', '"a a a"', '"a a a"'],
			rows: 3,
			cols: 3,
			query: "a",
		},
		{
			id: "multi-row-with-dots",
			areas: ['"a ."', '"a ."'],
			rows: 2,
			cols: 2,
			query: "a",
		},
		{
			id: "non-rectangular-L",
			areas: ['"a a"', '"a b"'],
			rows: 2,
			cols: 2,
			query: "a",
		},
	];
	const cases = [];
	const cell = 100;
	const row = 50;
	for (const spec of specs) {
		await page.setContent(
			`<style>body{margin:0}#g{display:grid;grid-template-areas:${spec.areas.join(" ")};grid-template-columns:repeat(${spec.cols},${cell}px);grid-template-rows:repeat(${spec.rows},${row}px);gap:0}#c{grid-area:${spec.query};background:red}</style><div id=g><div id=c></div></div>`,
		);
		const measured = await page.evaluate(() => {
			const g = document.getElementById("g");
			const c = document.getElementById("c");
			const gr = g.getBoundingClientRect();
			const cr = c.getBoundingClientRect();
			return {
				gridTemplateAreas: getComputedStyle(g).gridTemplateAreas,
				x: cr.left - gr.left,
				y: cr.top - gr.top,
				w: cr.width,
				h: cr.height,
			};
		});
		const chromeRejectedAreas = measured.gridTemplateAreas === "none";
		let expectedLines = null;
		if (!chromeRejectedAreas) {
			expectedLines = {
				columnStart: Math.round(measured.x / cell) + 1,
				columnEnd: Math.round((measured.x + measured.w) / cell) + 1,
				rowStart: Math.round(measured.y / row) + 1,
				rowEnd: Math.round((measured.y + measured.h) / row) + 1,
			};
		}
		cases.push({
			...spec,
			chromeGridTemplateAreasValid: !chromeRejectedAreas,
			expectedLines,
		});
	}
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				browser: `Chrome/${version}`,
				executableSha256: executable,
				probeSha256: hash(readFileSync(new URL(import.meta.url))),
				cases,
			},
			null,
			2,
		)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
