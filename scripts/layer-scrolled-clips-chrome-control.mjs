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
	const fixtures = [
		{
			name: "nested-fractional",
			html: "<!doctype html><body style='margin:0'><div id=o style='position:relative;left:10px;top:10px;width:60px;height:60px;overflow:hidden'><div id=outerFill style='width:100px;height:100px'><div id=i style='position:relative;left:20px;top:20px;width:40px;height:40px;overflow:hidden'><div id=innerFill style='width:100px;height:100px'><div id=t style='position:absolute;left:30px;top:30px;width:10px;height:10px'></div></div></div></div></div></body>",
			scrolls: [
				["#o", 10.5, 10.5],
				["#i", 15.5, 15.5],
			],
			viewportScroll: [0, 0],
			points: [
				[38, 38],
				[42, 42],
				[5, 38],
				[32, 38],
				[60, 38],
			],
		},
		{
			name: "root-and-owner",
			html: "<!doctype html><body style='margin:0'><div id=s style='position:absolute;left:40px;top:200px;width:80px;height:80px;overflow:hidden'><div id=fill style='width:300px;height:300px'><div id=t style='position:absolute;left:30px;top:30px;width:40px;height:40px'></div></div></div><div id=tail style='height:1200px'></div></body>",
			scrolls: [["#s", 20, 20]],
			viewportScroll: [0, 160],
			points: [
				[55, 55],
				[85, 85],
				[45, 55],
				[130, 55],
			],
		},
		{
			name: "clamped-owner",
			html: "<!doctype html><body style='margin:0'><div id=s style='position:absolute;left:40px;top:40px;width:60px;height:60px;overflow:hidden'><div id=fill style='width:200px;height:200px'><div id=t style='position:absolute;left:120px;top:120px;width:30px;height:30px'></div></div></div></body>",
			scrolls: [["#s", 999, 999]],
			viewportScroll: [0, 0],
			points: [
				[45, 45],
				[35, 45],
				[55, 45],
				[105, 45],
			],
		},
	];
	const results = [];
	for (const fixture of fixtures) {
		await page.setContent(fixture.html);
		await page.evaluate(({ scrolls, viewportScroll }) => {
			for (const [selector, x, y] of scrolls) {
				const element = document.querySelector(selector);
				element.scrollLeft = x;
				element.scrollTop = y;
			}
			window.scrollTo(...viewportScroll);
		}, fixture);
		await page.evaluate(
			() =>
				new Promise((resolve) =>
					requestAnimationFrame(() => requestAnimationFrame(resolve)),
				),
		);
		const result = await page.evaluate((points) => {
			const elementOffsets = Array.from(
				document.querySelectorAll("*"),
				(element) => {
					const selector = element.id ? "#" + element.id : element.localName;
					if (document.querySelectorAll(selector).length !== 1)
						throw Error("Control element lacks unique selector");
					return {
						selector,
						tag: element.localName,
						rawOffset: [element.scrollLeft, element.scrollTop],
						viewportOwned: element === document.scrollingElement,
					};
				},
			);
			const target = document.querySelector("#t"),
				rect = target.getBoundingClientRect();
			return {
				compatMode: document.compatMode,
				viewportScroll: [window.scrollX, window.scrollY],
				elementOffsets,
				targetRect: [rect.x, rect.y, rect.width, rect.height],
				samples: points.map((point) => ({
					point,
					hits: document
						.elementsFromPoint(...point)
						.map((e) => e.id || e.tagName),
				})),
			};
		}, fixture.points);
		results.push({ ...fixture, result });
	}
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
				results,
			},
			null,
			2,
		) + "\n",
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
