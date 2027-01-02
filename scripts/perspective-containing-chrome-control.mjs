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

// 16 Chrome 158 cases probing `perspective: <length>` on a fixed-containing
// block owner. Each case names (id, extraStyle, expectPromote): extraStyle is
// appended to the owner's style string. The owner sits at (40, 30, 100, 80)
// absolute; the fixed child sits at owner-local (5, 7, 20, 10). When the owner
// becomes a containing block for `position: fixed` the child's rect is
// (45, 37, 20, 10); when it does not, the child falls back to viewport-origin
// (5, 7, 20, 10). A combined `transform` on the owner adds its own translate.
const cases = [
	// Positive perspective lengths: all promote.
	{ id: "perspective-10px", extra: "perspective:10px", expectPromote: true },
	{ id: "perspective-100px", extra: "perspective:100px", expectPromote: true },
	{ id: "perspective-500px", extra: "perspective:500px", expectPromote: true },
	{
		id: "perspective-1000px",
		extra: "perspective:1000px",
		expectPromote: true,
	},
	// Non-promoting values.
	{ id: "perspective-none", extra: "perspective:none", expectPromote: false },
	{ id: "perspective-zero", extra: "perspective:0", expectPromote: false },
	{
		id: "perspective-negative-10px",
		extra: "perspective:-10px",
		expectPromote: false,
	},
	// Perspective combined with a 2D transform: both promote; the fixed rect
	// takes the transform's translate on top of the owner-relative placement.
	{
		id: "perspective-10px-with-translate",
		extra:
			"perspective:10px;transform:translate(10px,20px);transform-origin:0 0",
		expectPromote: true,
	},
	{
		id: "perspective-500px-with-translate",
		extra:
			"perspective:500px;transform:translate(10px,20px);transform-origin:0 0",
		expectPromote: true,
	},
	{
		id: "perspective-1000px-with-translate",
		extra:
			"perspective:1000px;transform:translate(10px,20px);transform-origin:0 0",
		expectPromote: true,
	},
	// perspective-origin on a perspective owner: does not shift the 2D rect.
	{
		id: "perspective-500px-origin-top-left",
		extra: "perspective:500px;perspective-origin:top left",
		expectPromote: true,
	},
	{
		id: "perspective-500px-origin-center",
		extra: "perspective:500px;perspective-origin:center center",
		expectPromote: true,
	},
	{
		id: "perspective-500px-origin-bottom-right",
		extra: "perspective:500px;perspective-origin:bottom right",
		expectPromote: true,
	},
	// Extra positive-length shapes.
	{
		id: "perspective-calc-100px",
		extra: "perspective:calc(50px + 50px)",
		expectPromote: true,
	},
	{
		id: "perspective-10PX-uppercase",
		extra: "perspective:10PX",
		expectPromote: true,
	},
	{
		id: "perspective-1000px-origin-pct",
		extra: "perspective:1000px;perspective-origin:25% 75%",
		expectPromote: true,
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
	const out = [];
	for (const c of cases) {
		await page.setContent(
			`<style>body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:80px;${c.extra}}#c{position:fixed;left:5px;top:7px;width:20px;height:10px}</style><div id=p><div id=c></div></div>`,
		);
		const rects = await page.evaluate(() => {
			const toRect = (el) => {
				const r = el.getBoundingClientRect();
				return [r.x, r.y, r.width, r.height];
			};
			return {
				owner: toRect(document.querySelector("#p")),
				child: toRect(document.querySelector("#c")),
			};
		});
		out.push({
			id: c.id,
			extra: c.extra,
			expectPromote: c.expectPromote,
			owner: rects.owner,
			child: rects.child,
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
		cases: out,
	};
	writeFileSync(arg("--out"), `${JSON.stringify(result, null, 2)}\n`, {
		flag: "wx",
	});
} finally {
	await browser.close();
}
