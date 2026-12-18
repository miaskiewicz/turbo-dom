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
const transforms = [
	"rotate(100grad) translateX(10px)",
	"skewX(50grad) translateX(10px)",
	"skewY(50grad) translateY(10px)",
	"matrix(1,0,0,1,3,4) translate(5px,6px)",
	"translate(1px,2px) translate(3px,4px)",
	"scale(3e38) scale(3e38)",
	"skew(30deg, 20deg)",
	"skew(20grad, -10grad) translate(5px,6px)",
	"rotate(100GRAD) translateX(1E1PX)",
	"skew(30DEG,20DEG) translate(2PX,3PX)",
	"translate(2E0PX,3PX) translate(4PX,5PX)",
	"translate(calc(10% + 3px),calc(5% + 2px))",
	"rotate(90deg) translate(calc(2px + 3px),10px)",
	"translateX(calc(2px + calc(3px + 4px)))",
	"rotate(calc(45deg + 45deg))",
	"rotate(calc(0.25turn + 50grad)) translateX(10px)",
	"skewX(calc(10deg * 2))",
	"rotate(calc(1rad - 10deg))",
	"rotate(calc(100000000deg + 1deg))",
	"rotate(calc(1000000turn + 45deg))",
	"rotate(calc(1e20deg + 1deg))",
	"rotate(calc(999999000deg + 1deg))",
	"rotate(calc(1000000000deg * 1000 - 1000000000deg * 1000 + 1deg))",
	"skewX(calc(89deg))",
	"skewX(calc(-90deg))",
	"skewX(calc(450deg))",
	"scale(calc(1 + 1),calc(1 / 2))",
	"matrix(calc(1 + 1),0,0,calc(1 / 2),calc(3 + 2),4)",
	"rotate(90deg) scale(calc(1 + 1)) translate(calc(2px + 3px),10px)",
	"scale(calc(1e20))",
	"scale(calc(0))",
	"scale(calc(1 - 3),calc(1 / 2))",
	"rotateZ(90deg)",
	"translate3d(5px,10px,0px)",
	"scale3d(2,0.5,1)",
	"rotateZ(90deg) translate3d(5px,10px,0)",
	"scale3d(2,2,1.00000000001)",
	"translate3d(5px,10px,0.00000000001px)",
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
	for (const transform of transforms) {
		await page.setContent(
			`<style>body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:80px;transform:${transform};transform-origin:0 0}#c{position:fixed;left:5px;top:7px;width:20px;height:10px}</style><div id=p><div id=c></div></div>`,
		);
		const rect = await page.evaluate(() => {
			const r = document.querySelector("#c").getBoundingClientRect();
			return [r.x, r.y, r.width, r.height];
		});
		cases.push({ transform, rect });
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
