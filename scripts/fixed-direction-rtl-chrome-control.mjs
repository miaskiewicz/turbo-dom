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

// Twelve cases: `direction: rtl` on the transformed fixed-owner profile
// across horizontal-tb + vertical-rl + vertical-lr, plus physical vs
// logical insets on the fixed child, plus negatives for sideways-* and
// for a mixed-direction nested owner.
//
// Each owner is a `position:absolute` block with transform-origin 0 0 at
// (40, 30) sized 100x80. The nested cases wrap a `direction`-flipped
// inner owner at local (0, 0) sized 40x40 whose fixed child carries
// `left:5px;top:7px` — the nested inner direction must still break the
// scope (logical/physical insets would then cross frames).
const cases = [
	{
		id: "horizontal-tb-rtl-translate-physical",
		owner: "transform:translate(1px,2px);direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "horizontal-tb-rtl-translate-inset-inline-start",
		owner: "transform:translate(1px,2px);direction:rtl",
		fixed:
			"position:fixed;inset-inline-start:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "horizontal-tb-rtl-rotate-right-angle",
		owner: "transform:rotate(90deg);direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "horizontal-tb-rtl-scale-2",
		owner: "transform:scale(2);direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "vertical-rl-rtl-translate",
		owner:
			"transform:translate(1px,2px);writing-mode:vertical-rl;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "vertical-rl-rtl-scale-2",
		owner: "transform:scale(2);writing-mode:vertical-rl;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "vertical-lr-rtl-translate",
		owner:
			"transform:translate(1px,2px);writing-mode:vertical-lr;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "vertical-lr-rtl-rotate-right-angle",
		owner: "transform:rotate(90deg);writing-mode:vertical-lr;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "sideways-rl-rtl-rejected",
		owner:
			"transform:translate(1px,2px);writing-mode:sideways-rl;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "sideways-lr-rtl-rejected",
		owner:
			"transform:translate(1px,2px);writing-mode:sideways-lr;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "nested-rtl-outer-ltr-inner-rejected",
		// Outer owner is the admitted transformed fixed owner; a nested
		// inner owner that flips to `direction:ltr` must stay rejected,
		// since its descendant frame would not match the outer's.
		owner: "transform:translate(1px,2px);direction:rtl",
		nested: "position:relative;direction:ltr;width:40px;height:40px",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "nested-rtl-outer-rtl-inner-vertical-rl-ltr-rejected",
		// Outer owner is the admitted vertical-rl + rtl transformed fixed
		// owner; a nested inner owner that flips to `direction:ltr` must
		// stay rejected the same way.
		owner:
			"transform:translate(1px,2px);writing-mode:vertical-rl;direction:rtl",
		nested:
			"position:relative;writing-mode:vertical-rl;direction:ltr;width:40px;height:40px",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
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
		const inner = entry.nested
			? `<div id=n style="${entry.nested}"><div id=c style="${entry.fixed}"></div></div>`
			: `<div id=c style="${entry.fixed}"></div>`;
		await page.setContent(
			`<style>body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:80px;transform-origin:0 0;${entry.owner}}</style><div id=p>${inner}</div>`,
		);
		const rect = await page.evaluate(() => {
			const r = document.querySelector("#c").getBoundingClientRect();
			return [r.x, r.y, r.width, r.height];
		});
		captured.push({
			id: entry.id,
			owner: entry.owner,
			nested: entry.nested ?? null,
			fixed: entry.fixed,
			rect,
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
