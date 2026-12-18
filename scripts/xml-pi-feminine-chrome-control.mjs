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
	const page = await browser.newPage();
	const cases = await page.evaluate(() => {
		const docs = [
			["html", document],
			["xml", new DOMParser().parseFromString("<root/>", "application/xml")],
			[
				"xhtml",
				new DOMParser().parseFromString(
					'<html xmlns="http://www.w3.org/1999/xhtml"/>',
					"application/xhtml+xml",
				),
			],
		];
		return docs.flatMap(([kind, doc]) =>
			["A", "\ufffd", "\ud800", "\u{00aa}"].map((target) => {
				try {
					return {
						kind,
						targetCodeUnits: Array.from({ length: target.length }, (_, index) =>
							target.charCodeAt(index),
						),
						result: "accepted",
						nodeName: doc.createProcessingInstruction(target, "x").nodeName,
					};
				} catch (error) {
					return {
						kind,
						targetCodeUnits: Array.from({ length: target.length }, (_, index) =>
							target.charCodeAt(index),
						),
						result: "exception",
						name: error.name,
					};
				}
			}),
		);
	});
	await page.goto(
		"data:application/xhtml+xml,%3Chtml%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F1999%2Fxhtml%22%2F%3E",
	);
	const direct = await page.evaluate(() => {
		try {
			const node = document.createProcessingInstruction("\u{00aa}", "x");
			return { result: "accepted", nodeName: node.nodeName };
		} catch (error) {
			return { result: "exception", name: error.name };
		}
	});
	const collectorPath = "scripts/xml-pi-feminine-chrome-control.mjs";
	const probeSha256 = createHash("sha256")
		.update(readFileSync(fileURLToPath(import.meta.url)))
		.digest("hex");
	const chromeExecutableSha256 = createHash("sha256")
		.update(readFileSync(arg("--chrome")))
		.digest("hex");
	const test = {
		source: "dom/nodes/Document-createProcessingInstruction-xhtml.xhtml",
		variant: "/dom/nodes/Document-createProcessingInstruction-xhtml.xhtml",
		subtest: `Should throw an INVALID_CHARACTER_ERR for target "\u{00aa}" and data "x".`,
		revision: "e4262470e942d456c363f674c6b5eec749845aca",
		sourceSha256:
			"54c319ffad173ad863b5be7497b20437b83d826d3e9f35ca384f821de61bb394",
	};
	writeFileSync(
		arg("--out"),
		`${JSON.stringify({ schema: 1, chromeVersion: await browser.version(), chromeExecutableSha256, collector: { path: collectorPath, sha256: probeSha256 }, platform: process.platform, architecture: process.arch, launchArgs, controls: [{ id: "feminine-target", test, standardExpected: { result: "exception", name: "InvalidCharacterError" }, chromeObserved: direct }], cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
