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
const minima = ["", "min-width:0", "min-width:60px"];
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
	const cases = [];
	for (const minimum of minima) {
		await page.setContent(
			`<style>body{margin:0}#p{display:flex;width:50px}#i{width:100px;height:80px;transform:translate(1px,0px);${minimum}}#c{position:fixed;left:50%;top:50%;width:20%;height:50%}</style><div id=p><div id=i><div id=c></div></div></div>`,
		);
		const rects = await page.evaluate(() =>
			["#i", "#c"].map((selector) => {
				const r = document.querySelector(selector).getBoundingClientRect();
				return [r.x, r.y, r.width, r.height];
			}),
		);
		cases.push({ minimum, rects });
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
		cases,
	};
	writeFileSync(arg("--out"), `${JSON.stringify(result, null, 2)}\n`, {
		flag: "wx",
	});
} finally {
	await browser.close();
}
