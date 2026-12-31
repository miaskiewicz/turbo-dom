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
			id: "auto-two-rows-equal",
			rows: ["auto", "auto"],
			gap: 0,
			children: [
				{ row: 0, height: 30 },
				{ row: 1, height: 30 },
			],
		},
		{
			id: "auto-two-rows-different",
			rows: ["auto", "auto"],
			gap: 0,
			children: [
				{ row: 0, height: 20 },
				{ row: 1, height: 50 },
			],
		},
		{
			id: "auto-three-rows-mixed-with-image",
			rows: ["auto", "auto", "auto"],
			gap: 0,
			children: [
				{ row: 0, height: 25 },
				{ row: 1, height: 40, image: true },
				{ row: 2, height: 15 },
			],
		},
		{
			id: "auto-three-rows-tall-image",
			rows: ["auto", "auto", "auto"],
			gap: 0,
			children: [
				{ row: 0, height: 18 },
				{ row: 1, height: 90, image: true },
				{ row: 2, height: 22 },
			],
		},
		{
			id: "minmax-min-wins",
			rows: ["minmax(80px, auto)"],
			gap: 0,
			children: [{ row: 0, height: 30 }],
		},
		{
			id: "minmax-content-wins",
			rows: ["minmax(30px, auto)"],
			gap: 0,
			children: [{ row: 0, height: 80 }],
		},
		{
			id: "minmax-equal",
			rows: ["minmax(40px, auto)"],
			gap: 0,
			children: [{ row: 0, height: 40 }],
		},
		{
			id: "two-minmax-mixed",
			rows: ["minmax(50px, auto)", "minmax(10px, auto)"],
			gap: 0,
			children: [
				{ row: 0, height: 30 },
				{ row: 1, height: 25 },
			],
		},
		{
			id: "mixed-auto-px-rows",
			rows: ["auto", "100px", "auto"],
			gap: 0,
			children: [
				{ row: 0, height: 30 },
				{ row: 2, height: 20 },
			],
		},
		{
			id: "mixed-px-minmax-nested-grid",
			rows: ["50px", "minmax(20px, auto)"],
			gap: 0,
			children: [{ row: 1, height: 36, nestedGrid: true }],
		},
		{
			id: "auto-rows-with-gap",
			rows: ["auto", "auto"],
			gap: 10,
			children: [
				{ row: 0, height: 25 },
				{ row: 1, height: 25 },
			],
		},
		{
			id: "two-children-same-row-max",
			rows: ["auto"],
			gap: 0,
			children: [
				{ row: 0, height: 20 },
				{ row: 0, height: 60 },
			],
		},
	];
	const cases = [];
	for (const spec of specs) {
		const rows = spec.rows.join(" ");
		const items = spec.children
			.map((c, idx) => {
				const style = `grid-row:${c.row + 1}/${c.row + 2};align-self:start;justify-self:start`;
				if (c.image)
					return `<img src="data:image/gif;base64,R0lGODlhAQABAAAAACw=" width="10" height="${c.height}" style="${style}">`;
				if (c.nestedGrid)
					return `<div style="${style};display:grid;grid-template-rows:${c.height}px"><div style="height:${c.height}px;width:10px"></div></div>`;
				return `<div style="${style};height:${c.height}px;width:10px">i${idx}</div>`;
			})
			.join("");
		await page.setContent(
			`<style>body{margin:0;font:0/0 serif}#g{display:grid;width:300px;grid-template-rows:${rows};row-gap:${spec.gap}px}</style><div id=g>${items}</div>`,
		);
		const resolvedRows = await page.evaluate(() => {
			const style = getComputedStyle(document.getElementById("g"));
			return style.gridTemplateRows
				.split(/\s+/)
				.filter((token) => token.endsWith("px"))
				.map((token) => Number.parseFloat(token.slice(0, -2)));
		});
		cases.push({ ...spec, resolvedRows });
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
