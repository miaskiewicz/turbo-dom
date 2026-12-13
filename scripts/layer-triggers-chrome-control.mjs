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
const launchArgs = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: arg("--chrome"),
	headless: true,
	args: launchArgs,
});
try {
	const page = await browser.newPage({
		viewport: { width: 100, height: 100 },
		deviceScaleFactor: 1,
	});
	const result = [];
	for (const declaration of [
		"opacity:.5",
		"transform:translate(0px)",
		"isolation:isolate",
		"filter:blur(0px)",
		"contain:paint",
	]) {
		await page.setContent(
			`<style>body{margin:0}#root{position:relative;width:100px;height:100px}.box{position:absolute;left:0;top:0;width:20px;height:10px}#a{${declaration}}#inner{z-index:999}#b{z-index:2}</style><div id=root><div class=box id=a><div class=box id=inner></div></div><div class=box id=b></div></div>`,
		);
		result.push({
			declaration,
			hits: await page.evaluate(() =>
				document
					.elementsFromPoint(5, 5)
					.map((element) => element.id || element.tagName),
			),
		});
	}
	const probeSha256 = createHash("sha256")
		.update(readFileSync(fileURLToPath(import.meta.url)))
		.digest("hex");
	writeFileSync(
		arg("--out"),
		`${JSON.stringify({ browser: await browser.version(), platform: process.platform, architecture: process.arch, viewport: [100, 100], deviceScaleFactor: 1, launchArgs, probeSha256, result }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
