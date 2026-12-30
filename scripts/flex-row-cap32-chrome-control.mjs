import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw new Error("Pass --chrome, --out, and PLAYWRIGHT_CORE");
const hash = (data) => createHash("sha256").update(data).digest("hex");
const executableSha256 = hash(readFileSync(values.chrome));
if (
	executableSha256 !==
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
// Row flex, definite main axis, literal flex factors only, above the 16-item
// legacy literal-factor cap. Uniform `flex:1 1 20px` with aligned basis, and a
// uniform shrink case where the free space is negative and divides cleanly to
// 1/64 px on every item. One owner (transformed, fixed descendant); the rest
// are plain divs.
const scenarios = [
	// Uniform grow at the new cap edge and interior points.
	{ main: 340, items: Array.from({ length: 17 }, () => "flex:1 1 20px") },
	{ main: 400, items: Array.from({ length: 20 }, () => "flex:1 1 20px") },
	{ main: 480, items: Array.from({ length: 24 }, () => "flex:1 1 20px") },
	{ main: 560, items: Array.from({ length: 28 }, () => "flex:1 1 20px") },
	{ main: 640, items: Array.from({ length: 32 }, () => "flex:1 1 20px") },
	// Uniform shrink: 512 = 32 * 16, every item shrinks from 20 -> 16 (aligned).
	{
		main: 512,
		items: Array.from({ length: 32 }, () => "flex-basis:20px;flex-shrink:1"),
	},
	// Mixed grow at 20 items: half 0-grow, half 1-grow, free space distributes.
	{
		main: 400,
		items: Array.from(
			{ length: 20 },
			(_, i) => `flex-basis:16px;flex-grow:${i % 2}`,
		),
	},
	// Wrap cases: 17, 24, 32 uniform flex:1 1 60px over a 240 px row; 4 per
	// line. Height matches natural (lines * 40) and align-content:flex-start
	// pins lines to the top so the row stays on the 1/64 px grid.
	{
		main: 240,
		height: 200,
		wrap: true,
		alignContent: "flex-start",
		items: Array.from({ length: 17 }, () => "flex:1 1 60px"),
	},
	{
		main: 240,
		height: 240,
		wrap: true,
		alignContent: "flex-start",
		items: Array.from({ length: 24 }, () => "flex:1 1 60px"),
	},
	{
		main: 240,
		height: 320,
		wrap: true,
		alignContent: "flex-start",
		items: Array.from({ length: 32 }, () => "flex:1 1 60px"),
	},
];
try {
	if (browser.version() !== "158.0.8127.88")
		throw new Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 760, height: 900 },
		deviceScaleFactor: 1,
	});
	const cases = [];
	for (const direction of ["row", "row-reverse"])
		for (const [scenarioIdx, scenario] of scenarios.entries())
			for (const owner of [
				0,
				Math.floor(scenario.items.length / 2),
				scenario.items.length - 1,
			]) {
				const height = scenario.height ?? 80;
				const items = scenario.items
					.map(
						(style, i) =>
							`<div ${i === owner ? "id=p" : ""} style="width:40px;height:40px;${style};${i === owner ? "transform:translate(1px,2px)" : ""}">${i === owner ? `<div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div>` : ""}</div>`,
					)
					.join("");
				const wrapCss = scenario.wrap ? "flex-wrap:wrap;" : "";
				const alignCss = scenario.alignContent
					? `align-content:${scenario.alignContent};`
					: "";
				const html = `<!doctype html><body style="margin:0;height:1200px"><div style="position:absolute;left:40px;top:30px;display:flex;${wrapCss}${alignCss}flex-direction:${direction};width:${scenario.main}px;height:${height}px">${items}</div></body>`;
				await page.setContent(html);
				await page.evaluate(() => scrollTo(0, 0));
				const sample = () => {
					const rects = ["p", "f"].map((id) => {
						const r = document.getElementById(id).getBoundingClientRect();
						return [r.x, r.y, r.width, r.height];
					});
					const r = document.getElementById("f").getBoundingClientRect();
					return {
						rects,
						hit:
							document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)
								?.id || "",
					};
				};
				const initial = await page.evaluate(sample);
				await page.evaluate(() => scrollTo(0, 20));
				const scrolled = await page.evaluate(sample);
				cases.push({ direction, scenarioIdx, owner, html, initial, scrolled });
			}
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				browser: browser.version(),
				executableSha256,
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
