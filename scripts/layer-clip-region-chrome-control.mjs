import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
const args = process.argv.slice(2);
const arg = (name) => args[args.indexOf(name) + 1];
if (
	!args.includes("--chrome") ||
	!args.includes("--out") ||
	!process.env.PLAYWRIGHT_CORE
)
	throw Error("Pass --chrome, --out and PLAYWRIGHT_CORE");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const executable = arg("--chrome");
const executableSha256 = createHash("sha256")
	.update(readFileSync(executable))
	.digest("hex");
if (
	executableSha256 !==
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
)
	throw Error("Unreviewed Chrome binary");
const launchArgs = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: executable,
	headless: true,
	args: launchArgs,
});
try {
	if ((await browser.version()) !== "158.0.8127.88")
		throw Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 300, height: 300 },
		deviceScaleFactor: 1,
	});
	const html =
		"<!doctype html><body style='margin:0'><div id=parent style='position:absolute;left:100px;top:50px;width:50px;height:50px;overflow:hidden;transform:rotate(45deg);transform-origin:0 0'><div id=outside style='position:absolute;left:55px;top:10px;width:10px;height:10px'></div><div id=partial style='position:absolute;left:45px;top:10px;width:10px;height:10px'></div></div></body>";
	await page.setContent(html);
	// Sample interior local points on both sides of the actual overflow edge.
	const samples = await page.evaluate(() => {
		const p = document.querySelector("#parent");
		const r = p.getBoundingClientRect();
		const m = new DOMMatrix(getComputedStyle(p).transform);
		return [
			[47, 15],
			[52, 15],
			[60, 15],
		].map(([x, y]) => {
			const point = new DOMPoint(x, y).matrixTransform(m);
			const viewport = [100 + point.x, 50 + point.y];
			return {
				local: [x, y],
				viewport,
				hits: document
					.elementsFromPoint(...viewport)
					.map((e) => e.id || e.tagName),
				parentBounds: [r.x, r.y, r.width, r.height],
			};
		});
	});
	writeFileSync(
		arg("--out"),
		JSON.stringify(
			{
				browser: await browser.version(),
				executableSha256,
				probeSha256: createHash("sha256")
					.update(readFileSync(new URL(import.meta.url)))
					.digest("hex"),
				viewport: [300, 300],
				deviceScaleFactor: 1,
				launchArgs,
				html,
				samples,
			},
			null,
			2,
		) + "\n",
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
