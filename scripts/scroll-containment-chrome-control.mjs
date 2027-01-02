// Chrome 158 control for the scroll-containment probe
// (miaskiewicz/turbo-dom#670). Twelve cases exercise `overscroll-behavior-x`,
// `overscroll-behavior-y`, `scroll-snap-type`, four-edge `scroll-padding` and
// `scroll-margin` and each `contain` axis word; the computed styles Chrome 158
// reports are recorded verbatim and replayed against
// `LayoutSnapshot::scroll_containment`.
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
const cases = [
	{
		id: "default",
		declarations: "",
	},
	{
		id: "overscroll-x-contain",
		declarations: "overscroll-behavior-x:contain",
	},
	{
		id: "overscroll-y-none",
		declarations: "overscroll-behavior-y:none",
	},
	{
		id: "overscroll-both-axes",
		declarations: "overscroll-behavior-x:none;overscroll-behavior-y:contain",
	},
	{
		id: "snap-x-mandatory",
		declarations: "scroll-snap-type:x mandatory",
	},
	{
		id: "snap-both-proximity",
		declarations: "scroll-snap-type:both proximity",
	},
	{
		id: "scroll-padding-edges",
		declarations:
			"scroll-padding-top:10px;scroll-padding-right:20%;scroll-padding-bottom:0;scroll-padding-left:4px",
	},
	{
		id: "scroll-margin-edges",
		declarations:
			"scroll-margin-top:6px;scroll-margin-right:7px;scroll-margin-bottom:8px;scroll-margin-left:9px",
	},
	{
		id: "contain-layout-paint",
		declarations: "contain:layout paint",
	},
	{
		id: "contain-strict",
		declarations: "contain:strict",
	},
	{
		id: "contain-content",
		declarations: "contain:content",
	},
	{
		id: "contain-size-only",
		declarations: "contain:size",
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
		viewport: { width: 400, height: 300 },
		deviceScaleFactor: 1,
	});
	const captured = [];
	for (const entry of cases) {
		await page.setContent(
			`<style>body{margin:0}#t{overflow:auto;width:200px;height:120px;${entry.declarations}}</style><div id=t></div>`,
		);
		const style = await page.evaluate(() => {
			const cs = getComputedStyle(document.querySelector("#t"));
			return {
				overscrollBehaviorX: cs.overscrollBehaviorX,
				overscrollBehaviorY: cs.overscrollBehaviorY,
				scrollSnapType: cs.scrollSnapType,
				scrollPaddingTop: cs.scrollPaddingTop,
				scrollPaddingRight: cs.scrollPaddingRight,
				scrollPaddingBottom: cs.scrollPaddingBottom,
				scrollPaddingLeft: cs.scrollPaddingLeft,
				scrollMarginTop: cs.scrollMarginTop,
				scrollMarginRight: cs.scrollMarginRight,
				scrollMarginBottom: cs.scrollMarginBottom,
				scrollMarginLeft: cs.scrollMarginLeft,
				contain: cs.contain,
			};
		});
		captured.push({ id: entry.id, declarations: entry.declarations, style });
	}
	const probeSha256 = createHash("sha256")
		.update(readFileSync(fileURLToPath(import.meta.url)))
		.digest("hex");
	const result = {
		browser: await browser.version(),
		platform: process.platform,
		architecture: process.arch,
		viewport: [400, 300],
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
