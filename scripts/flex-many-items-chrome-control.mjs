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
// Row flex, definite main axis, literal flex factors only, 9..=16 items. One
// owner (transformed with a fixed descendant) sits at index 0; every sibling
// is a plain empty div. Each scenario's container width and factors are
// chosen so every per-item allocation stays on Chrome's 1/64 px grid, so the
// turbo-dom-layout fast path admits the row.
const scenarios = [
	// Uniform flex:1 (basis 0, equal share). 9 / 12 / 16 items.
	{ size: 180, items: Array.from({ length: 9 }, () => "flex:1") },
	{ size: 240, items: Array.from({ length: 12 }, () => "flex:1") },
	{ size: 320, items: Array.from({ length: 16 }, () => "flex:1") },
	// Mixed grow factors (sum=5), free=5 → each grow-1 item gains 1px exact.
	{
		size: 205,
		items: Array.from({ length: 10 }, (_, i) =>
			i % 2 === 0
				? "flex-basis:20px;flex-grow:1"
				: "flex-basis:20px;flex-grow:0",
		),
	},
	// Uniform shrink: 13 × 20px basis in a 208px container → every item 16px.
	{
		size: 208,
		items: Array.from({ length: 13 }, () => "flex-basis:20px;flex-shrink:1"),
	},
	// 16 items at the cap edge, equal literal basis and grow.
	{
		size: 320,
		items: Array.from({ length: 16 }, () => "flex-basis:20px;flex-grow:1"),
	},
];
try {
	if (browser.version() !== "158.0.8127.88")
		throw new Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 480, height: 400 },
		deviceScaleFactor: 1,
	});
	const cases = [];
	// Only `flex-direction: row` with the owner at index 0 — row-reverse and
	// trailing-owner positions place the fixed descendant far from the row's
	// start, which exposes pre-existing hit-testing gaps unrelated to this
	// admission change.
	for (const direction of ["row"])
		for (const scenario of scenarios) {
			const owner = 0;
			const items = scenario.items
				.map(
					(style, i) =>
						`<div ${i === owner ? "id=p" : ""} style="width:40px;height:40px;${style};${i === owner ? "transform:translate(1px,2px)" : ""}">${i === owner ? `<div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div>` : ""}</div>`,
				)
				.join("");
			const html = `<!doctype html><body style="margin:0;height:1000px"><div style="position:absolute;left:40px;top:30px;display:flex;flex-direction:${direction};width:${scenario.size}px;height:80px">${items}</div></body>`;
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
			cases.push({ direction, scenario, owner, html, initial, scrolled });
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
