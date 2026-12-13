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
const declarations = [
	"transform:rotate(calc(45deg + 45deg))",
	"transform:scale(calc(1 + 1))",
	"transform:matrix(calc(1 + 0),0,0,1,0,0)",
	"translate:0px",
	"rotate:0deg",
	"scale:1",
	"translate:10px",
	"rotate:45deg",
	"scale:2",
	"filter:blur(0px)",
	"backdrop-filter:blur(0px)",
	"perspective:100px",
	"contain:layout",
	"contain:paint",
	"content-visibility:auto",
	"will-change:transform",
	"translate:none;rotate:none;scale:none;filter:none;backdrop-filter:none;perspective:none;contain:none;will-change:auto;content-visibility:visible",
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
	const cases = [];
	for (const declaration of declarations) {
		await page.setContent(
			`<style>body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:80px;transform-origin:0 0;${declaration}}#c{position:fixed;left:5px;top:7px;width:20px;height:10px}</style><div id=p><div id=c></div></div>`,
		);
		const rect = await page.evaluate(() => {
			const r = document.querySelector("#c").getBoundingClientRect();
			return [r.x, r.y, r.width, r.height];
		});
		cases.push({ declaration, rect });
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
