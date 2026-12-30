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
		viewport: { width: 400, height: 400 },
		deviceScaleFactor: 1,
	});
	const square = (n) => Array.from({ length: n }, (_, i) => `${20 + i}px`);
	const pxCols3 = [30, 40, 50];
	const pxCols4 = [25, 25, 25, 25];
	const pxRows3 = [20, 25, 30];
	const grid = (r, c) =>
		Array.from({ length: r * c }, (_, i) => [
			(i % c) + 1,
			(i % c) + 2,
			Math.floor(i / c) + 1,
			Math.floor(i / c) + 2,
		]);
	const cases = [
		// two columns, one row
		{
			w: 100,
			h: 30,
			cols: ["50px", "50px"],
			rows: ["30px"],
			cg: 0,
			rg: 0,
			items: [
				[1, 2, 1, 2],
				[2, 3, 1, 2],
			],
			owner: 0,
		},
		// one column, two rows
		{
			w: 60,
			h: 70,
			cols: ["60px"],
			rows: ["30px", "40px"],
			cg: 0,
			rg: 0,
			items: [
				[1, 2, 1, 2],
				[1, 2, 2, 3],
			],
			owner: 1,
		},
		// 2x2 full, no gap
		{
			w: 100,
			h: 60,
			cols: ["50px", "50px"],
			rows: ["30px", "30px"],
			cg: 0,
			rg: 0,
			items: grid(2, 2),
			owner: 0,
		},
		// 2x2 with gaps
		{
			w: 108,
			h: 68,
			cols: ["50px", "50px"],
			rows: ["30px", "30px"],
			cg: 8,
			rg: 8,
			items: grid(2, 2),
			owner: 3,
		},
		// column span: first item spans cols 1..3
		{
			w: 120,
			h: 40,
			cols: ["30px", "40px", "50px"],
			rows: ["40px"],
			cg: 0,
			rg: 0,
			items: [
				[1, 3, 1, 2],
				[3, 4, 1, 2],
			],
			owner: 0,
		},
		// row span: first item spans rows 1..3
		{
			w: 50,
			h: 90,
			cols: ["50px"],
			rows: ["20px", "30px", "40px"],
			cg: 0,
			rg: 0,
			items: [
				[1, 2, 1, 3],
				[1, 2, 3, 4],
			],
			owner: 0,
		},
		// 3 columns, 2 rows, fixed gaps (4x4)
		{
			w: 128,
			h: 64,
			cols: pxCols3.map((n) => `${n}px`),
			rows: ["30px", "30px"],
			cg: 4,
			rg: 4,
			items: [
				[1, 2, 1, 2],
				[2, 3, 1, 2],
				[3, 4, 1, 2],
				[1, 2, 2, 3],
				[2, 4, 2, 3],
			],
			owner: 4,
		},
		// 6 items in 3x2 grid
		{
			w: 120,
			h: 60,
			cols: ["40px", "40px", "40px"],
			rows: ["30px", "30px"],
			cg: 0,
			rg: 0,
			items: grid(2, 3),
			owner: 2,
		},
		// 8 items in 4x2 grid with column gap
		{
			w: 115,
			h: 60,
			cols: pxCols4.map((n) => `${n}px`),
			rows: ["30px", "30px"],
			cg: 5,
			rg: 0,
			items: grid(2, 4),
			owner: 5,
		},
		// 9 items in 3x3 grid, small gaps
		{
			w: 104,
			h: 94,
			cols: ["33px", "33px", "34px"],
			rows: ["30px", "30px", "30px"],
			cg: 2,
			rg: 2,
			items: grid(3, 3),
			owner: 4,
		},
		// 12 items in 3x4 grid
		{
			w: 120,
			h: 60,
			cols: ["30px", "30px", "30px", "30px"],
			rows: ["20px", "20px", "20px"],
			cg: 0,
			rg: 0,
			items: grid(3, 4),
			owner: 7,
		},
		// fr tracks, 1fr 1fr columns, one row
		{
			w: 100,
			h: 40,
			cols: ["1fr", "1fr"],
			rows: ["40px"],
			cg: 0,
			rg: 0,
			items: [
				[1, 2, 1, 2],
				[2, 3, 1, 2],
			],
			owner: 1,
		},
		// fr tracks, 1fr 2fr columns
		{
			w: 150,
			h: 30,
			cols: ["1fr", "2fr"],
			rows: ["30px"],
			cg: 0,
			rg: 0,
			items: [
				[1, 2, 1, 2],
				[2, 3, 1, 2],
			],
			owner: 0,
		},
		// mixed px + fr: 40px 1fr columns
		{
			w: 120,
			h: 30,
			cols: ["40px", "1fr"],
			rows: ["30px"],
			cg: 0,
			rg: 0,
			items: [
				[1, 2, 1, 2],
				[2, 3, 1, 2],
			],
			owner: 0,
		},
		// mixed px + fr + fr with column gap
		{
			w: 216,
			h: 30,
			cols: ["40px", "1fr", "1fr"],
			rows: ["30px"],
			cg: 8,
			rg: 0,
			items: [
				[1, 2, 1, 2],
				[2, 3, 1, 2],
				[3, 4, 1, 2],
			],
			owner: 1,
		},
		// larger gaps, 2x2
		{
			w: 96,
			h: 76,
			cols: ["40px", "40px"],
			rows: ["30px", "30px"],
			cg: 16,
			rg: 16,
			items: grid(2, 2),
			owner: 2,
		},
		// 3x4 explicit, 12 items spanning two rows
		{
			w: 146,
			h: 79,
			cols: ["20px", "30px", "40px", "50px"],
			rows: pxRows3.map((n) => `${n}px`),
			cg: 2,
			rg: 2,
			items: grid(3, 4),
			owner: 11,
		},
		// owner spans 2x2 within 3x3, siblings fill the L-shape
		{
			w: 90,
			h: 75,
			cols: ["30px", "30px", "30px"],
			rows: ["25px", "25px", "25px"],
			cg: 0,
			rg: 0,
			items: [
				[1, 3, 1, 3],
				[3, 4, 1, 2],
				[3, 4, 2, 3],
				[1, 2, 3, 4],
				[2, 3, 3, 4],
				[3, 4, 3, 4],
			],
			owner: 0,
		},
		// uneven tracks + col gap, three siblings
		{
			w: 98,
			h: 40,
			cols: square(4).slice(0, 4),
			rows: ["40px"],
			cg: 4,
			rg: 0,
			items: [
				[1, 2, 1, 2],
				[2, 3, 1, 2],
				[3, 5, 1, 2],
			],
			owner: 2,
		},
		// min and max case together: 12 items over 4 cols x 3 rows with small col/row gaps
		{
			w: 109,
			h: 64,
			cols: pxCols4.map((n) => `${n}px`),
			rows: ["15px", "20px", "25px"],
			cg: 3,
			rg: 2,
			items: grid(3, 4),
			owner: 7,
		},
	];
	const results = [];
	for (const c of cases) {
		const items = c.items
			.map((p, i) => {
				const ownerExtra =
					i === c.owner ? ";overflow:hidden;transform:translate(1px,0)" : "";
				const fixed =
					i === c.owner
						? '<div id="f" style="position:fixed;left:2px;top:3px;width:10px;height:8px"></div>'
						: "";
				return `<div id="c${i}" style="grid-column:${p[0]}/${p[1]};grid-row:${p[2]}/${p[3]}${ownerExtra}">${fixed}</div>`;
			})
			.join("");
		const html = `<style>body{margin:0;height:800px}#w{position:absolute;left:40px;top:30px}#g{display:grid;width:${c.w}px;height:${c.h}px;grid-template-columns:${c.cols.join(" ")};grid-template-rows:${c.rows.join(" ")};column-gap:${c.cg}px;row-gap:${c.rg}px}</style><body id=u><div id=w><div id=g>${items}</div></div></body>`;
		await page.setContent(html);
		const measured = await page.evaluate((count) => {
			const read = (id) => {
				const el = document.getElementById(id);
				if (!el) return null;
				const r = el.getBoundingClientRect();
				return [r.x, r.y, r.width, r.height];
			};
			const children = [];
			for (let i = 0; i < count; i++) children.push(read(`c${i}`));
			return { g: read("g"), children, f: read("f") };
		}, c.items.length);
		results.push({ ...c, measured });
	}
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				browser: `Chrome/${version}`,
				executableSha256: executable,
				probeSha256: hash(readFileSync(new URL(import.meta.url))),
				cases: results,
			},
			null,
			2,
		)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
