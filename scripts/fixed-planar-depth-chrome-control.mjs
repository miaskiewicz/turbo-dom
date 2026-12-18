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
		viewport: { width: 200, height: 200 },
		deviceScaleFactor: 1,
	});
	await page.setContent(
		"<!doctype html><body style='margin:0'><div style='position:absolute;left:40px;top:30px;width:100px;height:80px;transform:rotateZ(0deg);transform-style:preserve-3d'><div id='front' style='position:fixed;left:0;top:0;width:20px;height:20px;transform:translateZ(100px)'></div><div id='back' style='position:fixed;left:0;top:0;width:20px;height:20px;transform:translateZ(0px)'></div></div></body>",
	);
	const hit = await page.evaluate(
		() => document.elementFromPoint(45, 35)?.id ?? "",
	);
	const probeSha256 = createHash("sha256")
		.update(readFileSync(fileURLToPath(import.meta.url)))
		.digest("hex");
	writeFileSync(
		arg("--out"),
		`${JSON.stringify({ browser: await browser.version(), platform: process.platform, architecture: process.arch, viewport: [200, 200], deviceScaleFactor: 1, launchArgs, probeSha256, hit }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
