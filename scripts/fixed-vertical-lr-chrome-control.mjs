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

// Eight cases: admitted vertical-lr + 2D transform owners, and negative
// vertical-rl / sideways-lr / mixed-writing-mode / rtl controls.
// Each owner is a `position:absolute` block with transform-origin 0 0 at
// (40, 30) sized 100x80. The fixed descendant is `position:fixed` with
// physical top-left insets `left:5px;top:7px` and size 20x10, so the
// containing block semantics do not depend on logical-vs-physical
// resolution for inset percentages.
const cases = [
	{
		id: "translate-vertical-lr",
		owner: "transform:translate(1px,2px);writing-mode:vertical-lr",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "scale-vertical-lr",
		owner: "transform:scale(2);writing-mode:vertical-lr",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "rotate-right-angle-vertical-lr",
		owner: "transform:rotate(90deg);writing-mode:vertical-lr",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "matrix-identity-vertical-lr",
		owner: "transform:matrix(1,0,0,1,0,0);writing-mode:vertical-lr",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "vertical-rl-rejected",
		owner: "transform:translate(1px,2px);writing-mode:vertical-rl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "sideways-lr-rejected",
		owner: "transform:translate(1px,2px);writing-mode:sideways-lr",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "mixed-writing-mode-rejected",
		owner: "transform:translate(1px,2px);writing-mode:vertical-lr",
		fixed:
			"position:fixed;left:5px;top:7px;width:20px;height:10px;writing-mode:horizontal-tb",
	},
	{
		id: "direction-rtl-rejected",
		owner:
			"transform:translate(1px,2px);writing-mode:vertical-lr;direction:rtl",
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
		await page.setContent(
			`<style>body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:80px;transform-origin:0 0;${entry.owner}}#c{${entry.fixed}}</style><div id=p><div id=c></div></div>`,
		);
		const rect = await page.evaluate(() => {
			const r = document.querySelector("#c").getBoundingClientRect();
			return [r.x, r.y, r.width, r.height];
		});
		captured.push({
			id: entry.id,
			owner: entry.owner,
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
