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
// Row flex, definite 400 px main axis, items with `flex-basis: <percentage>`.
// Every scenario picks percent values from the 5 % step set plus 25/50/75 so
// the resolved basis lands exactly on Chrome's 1/64 px LayoutUnit grid, and
// every grown/shrunk allocation also stays on the grid. Owner carries
// `transform:translate(1px,2px)` and a fixed descendant; the other siblings
// are plain divs with a literal `width:40px;height:40px` and an explicit
// `flex-basis:<p>%`.
//
// Scenario shapes:
//   `basis` is per-item percent of the row main axis (summed under 100 %
//   for pure-grow scenarios, over 100 % for shrink scenarios).
//   `grow`  per-item `flex-grow`   (default 0)
//   `shrink` per-item `flex-shrink` (default 0; 0 = freeze at basis).
const scenarios = [
	// N=2 uniform 25 % basis, pure freeze (leftover 200 px free space).
	{ basis: [25, 25], grow: [0, 0], shrink: [0, 0] },
	// N=2 uniform 25 % basis + grow 1 (free space 200 split evenly).
	{ basis: [25, 25], grow: [1, 1], shrink: [0, 0] },
	// N=2 uniform 50 % basis, no free space.
	{ basis: [50, 50], grow: [0, 0], shrink: [0, 0] },
	// N=3 uniform 25 % basis (freeze; 100 px leftover).
	{ basis: [25, 25, 25], grow: [0, 0, 0], shrink: [0, 0, 0] },
	// N=3 mixed [50, 25, 25] % basis, no free space.
	{ basis: [50, 25, 25], grow: [0, 0, 0], shrink: [0, 0, 0] },
	// N=4 uniform 10 % basis (freeze; 240 px leftover).
	{ basis: [10, 10, 10, 10], grow: [0, 0, 0, 0], shrink: [0, 0, 0, 0] },
	// N=4 uniform 25 % basis (freeze, no free space).
	{ basis: [25, 25, 25, 25], grow: [0, 0, 0, 0], shrink: [0, 0, 0, 0] },
	// N=4 uniform 10 % basis + grow 1 (each ends at 100 px).
	{ basis: [10, 10, 10, 10], grow: [1, 1, 1, 1], shrink: [0, 0, 0, 0] },
	// N=4 uniform 50 % basis + shrink 1 (total 800 → 400 px; each 100 px).
	{ basis: [50, 50, 50, 50], grow: [0, 0, 0, 0], shrink: [1, 1, 1, 1] },
	// N=5 uniform 20 % basis (freeze, no free space).
	{
		basis: [20, 20, 20, 20, 20],
		grow: [0, 0, 0, 0, 0],
		shrink: [0, 0, 0, 0, 0],
	},
	// N=8 uniform 10 % basis (freeze; 320 px leftover).
	{
		basis: Array.from({ length: 8 }, () => 10),
		grow: Array.from({ length: 8 }, () => 0),
		shrink: Array.from({ length: 8 }, () => 0),
	},
	// N=8 uniform 10 % basis + grow 1 (each ends at 50 px).
	{
		basis: Array.from({ length: 8 }, () => 10),
		grow: Array.from({ length: 8 }, () => 1),
		shrink: Array.from({ length: 8 }, () => 0),
	},
	// N=8 uniform 25 % basis + shrink 1 (total 800 → 400 px; each 50 px).
	{
		basis: Array.from({ length: 8 }, () => 25),
		grow: Array.from({ length: 8 }, () => 0),
		shrink: Array.from({ length: 8 }, () => 1),
	},
	// N=10 uniform 10 % basis, no free space.
	{
		basis: Array.from({ length: 10 }, () => 10),
		grow: Array.from({ length: 10 }, () => 0),
		shrink: Array.from({ length: 10 }, () => 0),
	},
	// N=16 uniform 5 % basis (freeze; 80 px leftover).
	{
		basis: Array.from({ length: 16 }, () => 5),
		grow: Array.from({ length: 16 }, () => 0),
		shrink: Array.from({ length: 16 }, () => 0),
	},
	// N=16 uniform 5 % basis + grow 1 (each ends at 25 px).
	{
		basis: Array.from({ length: 16 }, () => 5),
		grow: Array.from({ length: 16 }, () => 1),
		shrink: Array.from({ length: 16 }, () => 0),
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
		for (const [scenarioIdx, scenario] of scenarios.entries()) {
			const items = scenario.basis
				.map((basis, i) => {
					const grow = scenario.grow[i] ?? 0;
					const shrink = scenario.shrink[i] ?? 0;
					const tx = i === 0 ? "transform:translate(1px,2px);" : "";
					const fixed =
						i === 0
							? `<div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div>`
							: "";
					return `<div ${i === 0 ? "id=p" : ""} style="width:40px;height:40px;flex-basis:${basis}%;flex-grow:${grow};flex-shrink:${shrink};${tx}">${fixed}</div>`;
				})
				.join("");
			const html = `<!doctype html><body style="margin:0;height:1200px"><div style="position:absolute;left:40px;top:30px;display:flex;flex-direction:${direction};width:400px;height:40px">${items}</div></body>`;
			await page.setContent(html);
			await page.evaluate(() => scrollTo(0, 0));
			const sample = () => {
				const rects = ["p", "f"].map((id) => {
					const r = document.getElementById(id).getBoundingClientRect();
					return [r.x, r.y, r.width, r.height];
				});
				const items = [];
				for (const el of document.querySelector("div[style*='display:flex']")
					.children) {
					const r = el.getBoundingClientRect();
					items.push([r.x, r.y, r.width, r.height]);
				}
				const r = document.getElementById("f").getBoundingClientRect();
				return {
					rects,
					items,
					hit:
						document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)
							?.id || "",
				};
			};
			const initial = await page.evaluate(sample);
			await page.evaluate(() => scrollTo(0, 20));
			const scrolled = await page.evaluate(sample);
			cases.push({ direction, scenarioIdx, html, initial, scrolled });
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
