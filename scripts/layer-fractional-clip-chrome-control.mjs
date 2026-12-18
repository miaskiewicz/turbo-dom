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
	await page.setContent(
		`<style>body{margin:0}#root{position:absolute;left:.3px;top:.3px;width:40px;height:40px;transform:scale(2);transform-origin:0 0}#parent{position:absolute;width:20px;height:10px;overflow:hidden;clip:rect(1px,18px,9px,2px)}#target{position:absolute;width:20px;height:10px;z-index:999;clip:rect(0px,5px,5px,0px)}</style><div id=root><div id=parent><div id=target></div></div></div>`,
	);
	const points = [
		[6, 6],
		[14, 6],
		[1, 6],
	];
	const hits = await page.evaluate(
		(points) =>
			points.map(([x, y]) =>
				document
					.elementsFromPoint(x, y)
					.map((element) => element.id || element.tagName),
			),
		points,
	);
	const probeSha256 = createHash("sha256")
		.update(readFileSync(fileURLToPath(import.meta.url)))
		.digest("hex");
	writeFileSync(
		arg("--out"),
		`${JSON.stringify({ browser: await browser.version(), platform: process.platform, architecture: process.arch, viewport: [100, 100], deviceScaleFactor: 1, launchArgs, probeSha256, points, hits }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
