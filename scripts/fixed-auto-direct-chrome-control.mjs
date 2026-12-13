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
const casesInput = [
	{ owner: "", pseudo: "" },
	{ owner: "", pseudo: "#p::before{content:'x';display:block;height:50px}" },
	{
		owner: "height:-1px",
		pseudo: "#p::before{content:'x';display:block;height:50px}",
	},
	{
		owner: "min-height:80px;max-height:80px",
		pseudo: "#p::before{content:'x';display:block;height:50px}",
	},
	{
		owner: "min-height:80px;max-height:80px",
		pseudo: "#p::before{content:'x';display:block;height:50px}",
		nested: true,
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
	for (const input of casesInput) {
		await page.setContent(
			`<style>body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;transform:translate(1px,2px);${input.owner}}#flow{height:80px}#c,#a{left:5px;top:50%;width:20px;height:50%}#c{position:fixed}#a{position:absolute}${input.pseudo}</style><div id=p><div id=flow></div>${input.nested ? "<div><div id=c></div></div>" : "<div id=c></div>"}<div id=a></div></div>`,
		);
		const rect = await page.evaluate(() => {
			const r = document.querySelector("#c").getBoundingClientRect();
			return [r.x, r.y, r.width, r.height];
		});
		const absoluteRect = await page.evaluate(() => {
			const r = document.querySelector("#a").getBoundingClientRect();
			return [r.x, r.y, r.width, r.height];
		});
		cases.push({ ...input, rect, absoluteRect });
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
