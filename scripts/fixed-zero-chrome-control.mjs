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
const inputs = [
	{
		owner: "transform:translate(1px,0px)",
		child: "position:fixed;top:0;left:0;width:50px;height:50%",
		text: "text",
	},
	{
		owner: "transform:translate(1px,0px)",
		child: "position:fixed;bottom:0;left:0;width:50px;height:10px",
		text: "",
	},
	{
		owner: "contain:paint",
		child: "position:absolute;top:0;left:0;width:50px;height:50%",
		text: "text",
	},
	{
		owner: "contain:paint",
		child: "position:fixed;bottom:0;left:0;width:50px;height:10px",
		text: "",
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
	const cases = [];
	for (const input of inputs) {
		await page.setContent(
			`<style>body{margin:0}#p{height:0;width:100px;${input.owner}}#c{${input.child}}</style><div id=p><div id=c>${input.text}</div></div>`,
		);
		const rect = await page.evaluate(() => {
			const r = document.querySelector("#c").getBoundingClientRect();
			return [r.x, r.y, r.width, r.height];
		});
		cases.push({ ...input, rect });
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
