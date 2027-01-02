// Chrome 158 oracle for row flex `flex-basis: content` / `flex-basis: auto` admission.
// Captures every item's getBoundingClientRect under row flex owners whose items
// use `flex-basis: content` or `flex-basis: auto + width: auto`, for empty items,
// text items (Inter @font-face), and mixed text+box items at 2..=16 count.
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
const launchArgs = ["--use-mock-keychain", "--password-store=basic"];

// Fixture font: Inter-Regular.ttf (same bytes the Rust FontRegistry will register).
const interBytes = readFileSync(
	"crates/turbo-dom-layout/assets/fonts/inter/Inter-Regular.otf",
);
const interBase64 = interBytes.toString("base64");
const fontFaceCss = `@font-face{font-family:'Inter';src:url(data:font/otf;base64,${interBase64}) format('opentype');font-weight:400;font-style:normal;font-display:block}`;

// Each scenario names a row flex owner's items. `basis` is one of: "content",
// "auto", "0px", "40px"; `content` describes the item's children ("empty",
// "text:<ASCII>", "box:<Wpx>").
const scenarios = [
	// 2 empty items, both content-basis.
	{
		parent: { width: 300, height: 40, gap: 0 },
		items: [
			{ basis: "content", content: "empty" },
			{ basis: "content", content: "empty" },
		],
	},
	// 2 empty items, both auto-basis + auto width.
	{
		parent: { width: 300, height: 40, gap: 0 },
		items: [
			{ basis: "auto", content: "empty" },
			{ basis: "auto", content: "empty" },
		],
	},
	// 3 empty items with gap.
	{
		parent: { width: 300, height: 40, gap: 10 },
		items: [
			{ basis: "content", content: "empty" },
			{ basis: "content", content: "empty" },
			{ basis: "content", content: "empty" },
		],
	},
	// 2 text items.
	{
		parent: { width: 400, height: 40, gap: 0 },
		items: [
			{ basis: "content", content: "text:Hello" },
			{ basis: "content", content: "text:World" },
		],
	},
	// 3 text items of varied length.
	{
		parent: { width: 600, height: 40, gap: 8 },
		items: [
			{ basis: "content", content: "text:A" },
			{ basis: "content", content: "text:BB" },
			{ basis: "content", content: "text:CCC" },
		],
	},
	// Mixed text + empty.
	{
		parent: { width: 400, height: 40, gap: 0 },
		items: [
			{ basis: "content", content: "text:Hello" },
			{ basis: "content", content: "empty" },
			{ basis: "content", content: "text:World" },
		],
	},
	// Text + box.
	{
		parent: { width: 500, height: 40, gap: 0 },
		items: [
			{ basis: "content", content: "text:ABCD" },
			{ basis: "content", content: "box:50px" },
		],
	},
	// 8 empty items, content basis with gap.
	{
		parent: { width: 400, height: 40, gap: 4 },
		items: Array(8)
			.fill(null)
			.map(() => ({ basis: "content", content: "empty" })),
	},
	// 16 empty items, content basis.
	{
		parent: { width: 800, height: 40, gap: 0 },
		items: Array(16)
			.fill(null)
			.map(() => ({ basis: "content", content: "empty" })),
	},
	// 2 text items with grow.
	{
		parent: { width: 500, height: 40, gap: 0 },
		items: [
			{ basis: "content", content: "text:Left", grow: 1 },
			{ basis: "content", content: "text:Right", grow: 1 },
		],
	},
	// 4 text items filling with grow.
	{
		parent: { width: 600, height: 40, gap: 0 },
		items: [
			{ basis: "content", content: "text:a", grow: 1 },
			{ basis: "content", content: "text:bb", grow: 1 },
			{ basis: "content", content: "text:ccc", grow: 1 },
			{ basis: "content", content: "text:dddd", grow: 1 },
		],
	},
	// pre-wrap text.
	{
		parent: { width: 400, height: 40, gap: 0 },
		items: [
			{ basis: "content", content: "text:Pre Wrap", whiteSpace: "pre-wrap" },
			{ basis: "content", content: "text:Normal Text", whiteSpace: "normal" },
		],
	},
	// Longer ASCII text.
	{
		parent: { width: 800, height: 40, gap: 0 },
		items: [
			{ basis: "content", content: "text:The quick brown fox" },
			{ basis: "content", content: "text:jumps over the lazy dog" },
		],
	},
	// CJK text (likely falls through if no CJK glyphs in Inter).
	{
		parent: { width: 400, height: 40, gap: 0 },
		items: [
			{ basis: "content", content: "text:\u4e2d\u6587" },
			{ basis: "content", content: "text:\u65e5\u672c\u8a9e" },
		],
	},
	// Nested empty box children.
	{
		parent: { width: 300, height: 40, gap: 0 },
		items: [
			{ basis: "content", content: "box:20px" },
			{ basis: "content", content: "box:30px" },
		],
	},
	// 5 mixed children.
	{
		parent: { width: 500, height: 40, gap: 2 },
		items: [
			{ basis: "content", content: "empty" },
			{ basis: "content", content: "text:X" },
			{ basis: "content", content: "box:15px" },
			{ basis: "content", content: "text:YY" },
			{ basis: "content", content: "empty" },
		],
	},
	// auto+width:auto (equivalent to flex-basis: auto with no width).
	{
		parent: { width: 300, height: 40, gap: 0 },
		items: [
			{ basis: "auto", content: "text:Alpha" },
			{ basis: "auto", content: "text:Beta" },
		],
	},
];

const renderItem = (item) => {
	const styles = [`flex-basis:${item.basis}`];
	if (item.grow !== undefined) styles.push(`flex-grow:${item.grow}`);
	if (item.whiteSpace) styles.push(`white-space:${item.whiteSpace}`);
	// Items that measure text need no explicit width; auto picks up basis.
	if (item.content.startsWith("box:")) {
		const w = item.content.slice(4);
		styles.push("height:20px");
		return `<div style="${styles.join(";")}"><div style="width:${w};height:20px"></div></div>`;
	}
	if (item.content.startsWith("text:")) {
		const text = item.content.slice(5);
		return `<div style="${styles.join(";")}">${text}</div>`;
	}
	// empty
	return `<div style="${styles.join(";")}"></div>`;
};

try {
	const browser = await chromium.launch({
		executablePath: values.chrome,
		headless: true,
		args: launchArgs,
	});
	const version = browser.version();
	if (version !== "158.0.8127.88") throw new Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 1024, height: 768 },
		deviceScaleFactor: 1,
	});
	const cases = [];
	let caseIndex = 0;
	for (const scenario of scenarios) {
		const { parent, items } = scenario;
		const itemHtml = items.map(renderItem).join("");
		const html = `<!doctype html><meta charset=utf-8><style>${fontFaceCss}html,body{margin:0;padding:0;font-family:'Inter';font-size:16px;line-height:1.5;color:#000}#r{display:flex;flex-direction:row;width:${parent.width}px;height:${parent.height}px;column-gap:${parent.gap}px;align-items:stretch;justify-content:flex-start}#r>div{box-sizing:content-box;padding:0;border:0;margin:0}</style><div id=r>${itemHtml}</div>`;
		await page.setContent(html);
		// Wait for Inter to load fully.
		await page.evaluate(async () => {
			await document.fonts.ready;
		});
		const rects = await page.evaluate(() => {
			const r = document.getElementById("r");
			const children = Array.from(r.children);
			const toTuple = (el) => {
				const rect = el.getBoundingClientRect();
				return [rect.x, rect.y, rect.width, rect.height];
			};
			return {
				parent: toTuple(r),
				items: children.map(toTuple),
			};
		});
		cases.push({
			index: caseIndex,
			parent,
			items,
			rects,
		});
		caseIndex++;
	}
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				browser: version,
				executableSha256,
				probeSha256: hash(readFileSync(new URL(import.meta.url))),
				launchArgs,
				viewport: [1024, 768],
				deviceScaleFactor: 1,
				fontFaceSha256: hash(interBytes),
				cases,
			},
			null,
			2,
		)}\n`,
		{ flag: "wx" },
	);
	await browser.close();
} catch (error) {
	throw error;
}
