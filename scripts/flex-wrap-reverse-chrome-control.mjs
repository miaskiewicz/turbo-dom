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
// Row flex with definite main axis and `flex-wrap:wrap-reverse`. Chrome stacks
// lines from the cross-end upward: the first line lands at `height - lineH`,
// the next at `height - 2 * lineH`, etc. Items on each line still distribute
// left-to-right (row) or right-to-left (row-reverse). Literal flex factors
// only, 2..=16 items, with the owner slot carrying `transform:translate` plus
// one fixed descendant. Container heights match each scenario's natural
// cross size exactly, so `align-content:normal` has no free cross space to
// allocate and the admission can bind every line_y on the 1/64 px grid.
const scenarios = [
	// 4 items @ 60px basis + grow:1, container 120 -> 2 cols, 2 rows, h 80 (exact fit)
	{
		size: 120,
		height: 80,
		items: Array.from({ length: 4 }, () => "flex-basis:60px;flex-grow:1"),
	},
	// 8 items @ 60px basis + grow:1, container 180 -> 3 cols, 3 rows, h 120 (exact fit)
	{
		size: 180,
		height: 120,
		items: Array.from({ length: 8 }, () => "flex-basis:60px;flex-grow:1"),
	},
	// 12 items @ 60px basis + grow:1, container 240 -> 4 cols, 3 rows, h 120 (exact fit)
	{
		size: 240,
		height: 120,
		items: Array.from({ length: 12 }, () => "flex-basis:60px;flex-grow:1"),
	},
	// 16 items @ 60px basis + grow:1, container 240 -> 4 cols, 4 rows, h 160 (exact fit)
	{
		size: 240,
		height: 160,
		items: Array.from({ length: 16 }, () => "flex-basis:60px;flex-grow:1"),
	},
	// 8 items, mixed grow factors, uniform 60px basis — asserts per-line
	// literal distribution still matches Chrome under wrap-reverse.
	{
		size: 180,
		height: 120,
		items: [
			"flex-basis:60px;flex-grow:1",
			"flex-basis:60px;flex-grow:2",
			"flex-basis:60px;flex-grow:3",
			"flex-basis:60px;flex-grow:0",
			"flex-basis:60px;flex-grow:1",
			"flex-basis:60px;flex-grow:1",
			"flex-basis:60px;flex-grow:2",
			"flex-basis:60px;flex-grow:0",
		],
	},
];
try {
	if (browser.version() !== "158.0.8127.88")
		throw new Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 480, height: 800 },
		deviceScaleFactor: 1,
	});
	const cases = [];
	for (const direction of ["row", "row-reverse"])
		for (const [scenarioIdx, scenario] of scenarios.entries())
			for (const owner of [0, scenario.items.length - 1]) {
				const items = scenario.items
					.map(
						(style, i) =>
							`<div ${i === owner ? "id=p" : ""} style="width:40px;height:40px;${style};${i === owner ? "transform:translate(1px,2px)" : ""}">${i === owner ? `<div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div>` : ""}</div>`,
					)
					.join("");
				const html = `<!doctype html><body style="margin:0;height:1200px"><div style="position:absolute;left:40px;top:30px;display:flex;flex-wrap:wrap-reverse;flex-direction:${direction};width:${scenario.size}px;height:${scenario.height}px">${items}</div></body>`;
				await page.setContent(html);
				await page.evaluate(() => scrollTo(0, 0));
				const sample = () => {
					const items = Array.from(document.querySelectorAll("div > div"))
						.filter((el) => el.parentElement.style.display === "flex")
						.map((el) => {
							const r = el.getBoundingClientRect();
							return [r.x, r.y, r.width, r.height];
						});
					const p = document.getElementById("p").getBoundingClientRect();
					const f = document.getElementById("f").getBoundingClientRect();
					return {
						items,
						p: [p.x, p.y, p.width, p.height],
						f: [f.x, f.y, f.width, f.height],
						hit:
							document.elementFromPoint(f.x + f.width / 2, f.y + f.height / 2)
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
		JSON.stringify(
			{
				browser: browser.version(),
				executableSha256,
				probeSha256: hash(readFileSync(new URL(import.meta.url))),
				cases,
			},
			null,
			2,
		) + "\n",
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
