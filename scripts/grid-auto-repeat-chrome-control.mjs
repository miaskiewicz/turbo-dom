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
			id: "auto-fill-fr-exact-three",
			kind: "auto-fill",
			min: "100px",
			max: "1fr",
			gap: 0,
			width: 300,
		},
		{
			id: "auto-fill-fr-with-remainder",
			kind: "auto-fill",
			min: "100px",
			max: "1fr",
			gap: 0,
			width: 350,
		},
		{
			id: "auto-fill-fixed-max",
			kind: "auto-fill",
			min: "100px",
			max: "150px",
			gap: 0,
			width: 500,
		},
		{
			id: "auto-fill-fr-with-gap",
			kind: "auto-fill",
			min: "100px",
			max: "1fr",
			gap: 10,
			width: 320,
		},
		{
			id: "auto-fill-fr-gap-doesnt-fit",
			kind: "auto-fill",
			min: "100px",
			max: "1fr",
			gap: 10,
			width: 319,
		},
		{
			id: "auto-fit-fr-with-gap",
			kind: "auto-fit",
			min: "80px",
			max: "1fr",
			gap: 5,
			width: 400,
		},
		{
			id: "auto-fill-fixed-fixed",
			kind: "auto-fill",
			min: "50px",
			max: "50px",
			gap: 0,
			width: 200,
		},
		{
			id: "auto-fill-fixed-with-gap",
			kind: "auto-fill",
			min: "50px",
			max: "50px",
			gap: 10,
			width: 200,
		},
		{
			id: "auto-fit-fixed-max-gap",
			kind: "auto-fit",
			min: "60px",
			max: "90px",
			gap: 5,
			width: 300,
		},
		{
			id: "auto-fill-single-track-tight",
			kind: "auto-fill",
			min: "100px",
			max: "1fr",
			gap: 0,
			width: 99,
		},
		{
			id: "auto-fill-single-track-with-gap",
			kind: "auto-fill",
			min: "100px",
			max: "1fr",
			gap: 5,
			width: 100,
		},
		{
			id: "auto-fit-fractional-gap",
			kind: "auto-fit",
			min: "80px",
			max: "1fr",
			gap: 2.5,
			width: 250,
		},
	];
	const cases = [];
	for (const spec of specs) {
		await page.setContent(
			`<style>body{margin:0}#g{display:grid;width:${spec.width}px;grid-template-columns:repeat(${spec.kind},minmax(${spec.min},${spec.max}));column-gap:${spec.gap}px}#s{grid-column:1/-1;height:1px}</style><div id=g><div id=s></div></div>`,
		);
		const tracks = await page.evaluate(() => {
			const style = getComputedStyle(document.getElementById("g"));
			return style.gridTemplateColumns
				.split(/\s+/)
				.filter((token) => token.endsWith("px"))
				.map((token) => Number.parseFloat(token.slice(0, -2)));
		});
		cases.push({ ...spec, tracks });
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
