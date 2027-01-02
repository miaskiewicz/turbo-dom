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
// Flex `order` reorders a container's visual items without changing DOM order
// (CSS Flexbox 1 §5.4). Within the admitted row / column / wrap profiles each
// scenario carries exactly one transformed owner (the fixed descendant's
// parent); its DOM index + `order` move it to a different visual slot. Each
// scenario's container size and per-item basis stay on Chrome's 1/64 px grid.
// The live test viewport is 200 × 200, so container + origin stay inside that
// bounding box. Every `order` value lies in the admitted [-100, 100] integer
// range.
const scenarios = [
	// Row, 4 uniform items (`flex:1`) with order [0, 1, -1, 0]. Visual order:
	// item3 (-1), item1 (0), item4 (0), item2 (1). Owner is item1 and ends
	// up at the second visual slot.
	{
		direction: "row",
		originX: 10,
		originY: 10,
		mainSize: 120,
		crossSize: 40,
		items: [
			{ owner: true, css: "flex:1" },
			{ css: "flex:1;order:1" },
			{ css: "flex:1;order:-1" },
			{ css: "flex:1" },
		],
	},
	// Row, 5 items with varied orders including the +100 / -100 range edges.
	// Owner at DOM 0 with order:100 ends up at the fifth (last) visual slot.
	{
		direction: "row",
		originX: 10,
		originY: 10,
		mainSize: 150,
		crossSize: 40,
		items: [
			{ owner: true, css: "flex:1;order:100" },
			{ css: "flex:1" },
			{ css: "flex:1;order:-100" },
			{ css: "flex:1;order:50" },
			{ css: "flex:1;order:-1" },
		],
	},
	// Row, 6 items with same order on several children: stable sort keeps the
	// DOM order among those with the same value. Owner at DOM 1 shares
	// order:1 with DOM 0 and ends up at the fifth visual slot (orders -2 -2
	// 0 0 1 1 after a stable sort).
	{
		direction: "row",
		originX: 10,
		originY: 10,
		mainSize: 150,
		crossSize: 40,
		items: [
			{ css: "flex:1;order:1" },
			{ owner: true, css: "flex:1;order:1" },
			{ css: "flex:1;order:0" },
			{ css: "flex:1;order:0" },
			{ css: "flex:1;order:-2" },
			{ css: "flex:1;order:-2" },
		],
	},
	// Column, 4 items, orders mix negatives and positives. Owner at DOM 1
	// with order:-1 ends up at the top visually.
	{
		direction: "column",
		originX: 10,
		originY: 10,
		mainSize: 160,
		crossSize: 40,
		items: [
			{ css: "flex-basis:40px;flex-grow:0;order:2" },
			{ owner: true, css: "flex-basis:40px;flex-grow:0;order:-1" },
			{ css: "flex-basis:40px;flex-grow:0" },
			{ css: "flex-basis:40px;flex-grow:0;order:1" },
		],
	},
	// Column, 5 items uniform `flex:1` reshuffled by order. Owner at DOM 2
	// with order:-5 ends up first.
	{
		direction: "column",
		originX: 10,
		originY: 10,
		mainSize: 150,
		crossSize: 40,
		items: [
			{ css: "flex:1" },
			{ css: "flex:1;order:3" },
			{ owner: true, css: "flex:1;order:-5" },
			{ css: "flex:1;order:1" },
			{ css: "flex:1" },
		],
	},
	// Row-wrap, 6 items, 3-per-line because each basis is 50px on a 150px
	// container. Orders move items between rows: owner (DOM 3, order:-2)
	// moves to the first visual slot, which is the top-left of the first row.
	{
		direction: "row",
		wrap: true,
		originX: 10,
		originY: 10,
		mainSize: 150,
		crossSize: 50,
		items: [
			{ css: "flex-basis:50px;flex-grow:1;order:1" },
			{ css: "flex-basis:50px;flex-grow:1" },
			{ css: "flex-basis:50px;flex-grow:1;order:1" },
			{ owner: true, css: "flex-basis:50px;flex-grow:1;order:-2" },
			{ css: "flex-basis:50px;flex-grow:1" },
			{ css: "flex-basis:50px;flex-grow:1;order:2" },
		],
	},
];
try {
	if (browser.version() !== "158.0.8127.88")
		throw new Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 480, height: 480 },
		deviceScaleFactor: 1,
	});
	const cases = [];
	for (const scenario of scenarios) {
		const ownerIndex = scenario.items.findIndex((item) => item.owner);
		if (ownerIndex === -1) throw new Error("scenario needs an owner");
		const row = scenario.direction === "row";
		const lines = scenario.wrap ? Math.ceil(scenario.items.length / 3) : 1;
		const ownerW = row
			? Math.floor(
					scenario.mainSize / (scenario.wrap ? 3 : scenario.items.length),
				)
			: scenario.crossSize;
		const ownerH = row
			? scenario.crossSize
			: Math.floor(scenario.mainSize / scenario.items.length);
		const wrap = scenario.wrap ? "flex-wrap:wrap;" : "";
		const containerW = row ? scenario.mainSize : scenario.crossSize;
		const containerH = row ? scenario.crossSize * lines : scenario.mainSize;
		const items = scenario.items
			.map((item) => {
				const base = `width:${ownerW}px;height:${ownerH}px`;
				const extra = item.owner ? ";transform:translate(1px,2px)" : "";
				const idAttr = item.owner ? "id=p" : "";
				const fixed = item.owner
					? `<div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div>`
					: "";
				return `<div ${idAttr} style="${base};${item.css}${extra}">${fixed}</div>`;
			})
			.join("");
		const html = `<!doctype html><body style="margin:0;height:1000px"><div style="position:absolute;left:${scenario.originX}px;top:${scenario.originY}px;display:flex;flex-direction:${scenario.direction};${wrap}width:${containerW}px;height:${containerH}px">${items}</div></body>`;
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
		cases.push({
			direction: scenario.direction,
			wrap: !!scenario.wrap,
			scenario,
			owner: ownerIndex,
			html,
			initial,
			scrolled,
		});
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
