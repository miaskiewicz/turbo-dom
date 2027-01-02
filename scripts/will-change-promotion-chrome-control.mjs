import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const args = process.argv.slice(2);
const arg = (name) => args[args.indexOf(name) + 1];
if (
	!args.includes("--chrome") ||
	!args.includes("--out") ||
	!process.env.PLAYWRIGHT_CORE
) {
	throw new Error("Pass --chrome PATH, --out PATH, and PLAYWRIGHT_CORE");
}
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);

// CSS Will-Change §2 phrases the rule as "if a non-initial value of the
// named property would create a fixed containing block, naming it in
// `will-change` does the same." Chrome 158 narrows that spec:
//   - Promoting set: `transform`, `filter`, `perspective`.
//   - `opacity`, `clip-path`, `mask`, `isolation` create a stacking
//     context but NOT a fixed containing block.
//   - `auto` anywhere in the list poisons the whole list (even next to
//     a would-be promoter).
// Each case plants the same owner frame at (40,30,100,80) and the same
// inner `position:fixed` probe at local (5,7,20,10). A promoting owner
// places the fixed probe relative to itself (rect (45,37,20,10)); a
// non-promoting owner drops the probe into the viewport-rooted fixed
// containing block (rect (5,7,20,10)). The `promoted` field records
// Chrome's observed answer so the fixture and the pure predicate agree
// case by case.
const cases = [
	{ id: "transform-alone", value: "transform", promoted: true },
	{ id: "opacity-alone", value: "opacity", promoted: false },
	{ id: "filter-alone", value: "filter", promoted: true },
	{ id: "perspective-alone", value: "perspective", promoted: true },
	{ id: "clip-path-alone", value: "clip-path", promoted: false },
	{ id: "mask-alone", value: "mask", promoted: false },
	{ id: "isolation-alone", value: "isolation", promoted: false },
	{
		id: "combo-transform-opacity",
		value: "transform, opacity",
		promoted: true,
	},
	{
		id: "combo-filter-perspective",
		value: "filter, perspective",
		promoted: true,
	},
	{ id: "auto", value: "auto", promoted: false },
	{ id: "scroll-position", value: "scroll-position", promoted: false },
	{ id: "contents", value: "contents", promoted: false },
	{ id: "unknown-ident", value: "foo", promoted: false },
	{ id: "auto-then-transform", value: "auto, transform", promoted: false },
	{
		id: "scroll-position-then-opacity",
		value: "scroll-position, opacity",
		promoted: false,
	},
	{
		id: "scroll-position-then-contents",
		value: "scroll-position, contents",
		promoted: false,
	},
];

const launchArgs = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: arg("--chrome"),
	headless: true,
	args: launchArgs,
});
try {
	const page = await browser.newPage({
		viewport: { width: 200, height: 200 },
		deviceScaleFactor: 1,
	});
	const captured = [];
	for (const entry of cases) {
		await page.setContent(
			`<style>body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:80px;will-change:${entry.value}}#c{position:fixed;left:5px;top:7px;width:20px;height:10px}</style><div id=p><div id=c></div></div>`,
		);
		const rects = await page.evaluate(() => {
			const owner = document.querySelector("#p").getBoundingClientRect();
			const fixed = document.querySelector("#c").getBoundingClientRect();
			return {
				owner: [owner.x, owner.y, owner.width, owner.height],
				fixed: [fixed.x, fixed.y, fixed.width, fixed.height],
			};
		});
		captured.push({
			id: entry.id,
			value: entry.value,
			promoted: entry.promoted,
			ownerRect: rects.owner,
			fixedRect: rects.fixed,
		});
	}
	const probeSha256 = createHash("sha256")
		.update(readFileSync(fileURLToPath(import.meta.url)))
		.digest("hex");
	const result = {
		browser: await browser.version(),
		platform: process.platform,
		architecture: process.arch,
		viewport: [200, 200],
		deviceScaleFactor: 1,
		launchArgs,
		probeSha256,
		cases: captured,
	};
	writeFileSync(arg("--out"), `${JSON.stringify(result, null, 2)}\n`, {
		flag: "wx",
	});
} finally {
	await browser.close();
}
