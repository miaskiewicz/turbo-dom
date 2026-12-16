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
	{ owner: "", flow: "height:80px", wrapper: "", fixed: "top:50%;height:50%" },
	{
		owner: "padding:10px;min-height:120px",
		flow: "height:30px",
		wrapper: "",
		fixed: "bottom:10%;height:25%",
	},
	{
		owner: "max-height:60px",
		flow: "height:100px",
		wrapper: "",
		fixed: "top:50%;height:50%",
	},
	{
		owner: "",
		flow: "height:35px;margin-bottom:15px",
		wrapper: "height:20px",
		fixed: "bottom:0;height:50%",
	},
	{
		owner: "",
		flow: "font-size:10px;line-height:20px",
		wrapper: "",
		fixed: "top:50%;height:50%",
		text: "hello",
	},
];
casesInput.push(
	{ owner: "", flow: "float:left;width:40px;height:80px", wrapper: "", fixed: "top:50%;height:50%", direct: true },
	{ owner: "", flow: "float:right;width:40px;height:80px", wrapper: "", fixed: "bottom:0;height:50%", direct: true },
	{ owner: "position:static", flow: "float:left;width:40px;height:80px", wrapper: "", fixed: "top:50%;height:50%", direct: true },
	{ owner: "", flow: "float:left;width:40px;height:80px", wrapper: "clear:both", fixed: "top:50%;height:50%" },
	{ owner: "", flow: "float:left;width:40px;height:80px", wrapper: "", fixed: "height:50%" },
	{ owner: "", flow: "float:left;width:40px;height:80px", wrapper: "", fixed: "height:50%", direct: true },
	{
		owner: "",
		flow: "height:70px",
		wrapper: "width:80px;height:40px;transform:translate(3px,4px)",
		fixed: "top:50%;height:50%",
	},
	{
		owner: "",
		flow: "height:70px",
		wrapper: "width:80px;transform:translate(3px,4px)",
		wrapperFlow: "height:30px",
		fixed: "top:50%;height:50%",
	},
	{
		owner: "",
		flow: "height:80px",
		wrapper: "",
		fixed: "top:50%;height:50%",
		direct: true,
		ancestor: "width:200px;height:180px;transform:translate(3px,4px)",
	},
	{
		owner: "",
		flow: "font-size:10px;line-height:20px",
		wrapper: "",
		fixed: "top:50%;height:50%",
		text: "<span>hello</span>",
		direct: true,
	},
	{
		owner: "",
		flow: "height:80px",
		wrapper: "",
		fixed: "top:50%;font-size:10px;line-height:20px",
		targetText: "<span>hi</span>",
		direct: true,
	},
	{
		owner: "",
		flow: "height:80px",
		wrapper: "",
		fixed: "top:50%;font-size:10px;line-height:20px",
		targetText: "hi",
		direct: true,
	},
	{
		owner: "",
		flow: "height:80px",
		wrapper: "position:relative;top:15px;left:10px",
		fixed: "top:50%;height:50%",
	},
	{
		owner: "",
		flow: "height:80px",
		wrapper: "position:absolute;top:15px;left:10px;height:20px",
		fixed: "bottom:0;height:50%",
	},
	{
		owner: "",
		flow: "font-size:10px;line-height:20px",
		wrapper: "",
		fixed: "top:50%;height:50%",
		text: "hello",
		direct: true,
	},
	{
		owner: "padding:10px;min-height:120px",
		flow: "height:30px",
		wrapper: "",
		fixed: "bottom:10%;height:25%",
		direct: true,
	},
	{
		owner: "",
		flow: "height:35px;margin-bottom:15px",
		wrapper: "",
		fixed: "height:10px",
		direct: true,
	},
	{
		owner: "max-height:60px",
		flow: "height:100px",
		wrapper: "",
		fixed: "top:50%;height:50%",
		direct: true,
	},
	{
		owner: "",
		flow: "",
		wrapper: "",
		fixed: "bottom:0;height:50%",
		text: "<div style=height:25px></div><div style=height:35px></div>",
		direct: true,
	},
);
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
		const outerStart = input.ancestor ? `<div style="${input.ancestor}">` : "";
		const outerEnd = input.ancestor ? "</div>" : "";
		await page.setContent(
			`<style>body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;transform:translate(1px,2px);${input.owner}}#flow{${input.flow}}#wrapper{${input.wrapper}}#c{position:fixed;left:5px;width:20px;${input.fixed}}</style>${outerStart}<div id=p><div id=flow>${input.text ?? ""}</div>${input.direct ? `<div id=c>${input.targetText ?? ""}</div>` : `<div id=wrapper>${input.wrapperFlow ? `<div style="${input.wrapperFlow}"></div>` : ""}<div id=c>${input.targetText ?? ""}</div></div>`}</div>${outerEnd}`,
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
