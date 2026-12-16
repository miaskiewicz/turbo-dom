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
			name: "rotated-rounded-owner",
			html: "<!doctype html><body style='margin:0'><div id=s style='position:absolute;left:80px;top:40px;width:100px;height:60px;overflow:hidden;border-radius:30px / 15px;transform:matrix(0.8,0.6,-0.6,0.8,100,0);transform-origin:0 0'><div id=fill style='width:200px;height:200px'><div id=t style='position:absolute;left:0px;top:0px;width:200px;height:200px'></div></div></div></body>",
			scrolls: [["#s", 20, 10]],
			viewportScroll: [0, 0],
			points: [
				[180.2, 41.4],
				[190, 60],
				[202, 94],
				[258.6, 100.2],
				[241.2, 123.4],
				[145.4, 87.8],
				[201.2, 128.4],
			],
		},
		{
			name: "nested-shear-reflection",
			html: "<!doctype html><body style='margin:0'><div id=o style='position:absolute;left:40px;top:40px;width:100px;height:100px;overflow:hidden;border-radius:20px;transform:matrix(1.25,0.25,0.5,1.5,0,0);transform-origin:0 0'><div id=outerFill style='width:300px;height:300px'><div id=i style='position:relative;left:20px;top:20px;width:60px;height:60px;overflow:hidden;border-radius:20px / 15px;transform:matrix(-1,0,0,1,80,0);transform-origin:0 0'><div id=innerFill style='width:200px;height:200px'><div id=t style='position:absolute;left:0px;top:0px;width:200px;height:200px'></div></div></div></div></div></body>",
			scrolls: [
				["#o", 10, 10],
				["#i", 30, 10],
			],
			viewportScroll: [0, 0],
			points: [
				[156.75, 78.75],
				[137.5, 87.5],
				[135, 115],
				[84.25, 64.25],
				[98.75, 107.75],
				[185.75, 165.75],
				[85, 105],
			],
		},
		{
			name: "root-scaled-owner",
			html: "<!doctype html><body style='margin:0'><div id=s style='position:absolute;left:80px;top:240px;width:100px;height:60px;overflow:hidden;border-radius:30px / 15px;transform:matrix(1.5,0,0,0.75,0,0);transform-origin:0 0'><div id=fill style='width:200px;height:200px'><div id=t style='position:absolute;left:0px;top:0px;width:200px;height:200px'></div></div></div><div id=tail style='height:1200px'></div></body>",
			scrolls: [["#s", 20, 10]],
			viewportScroll: [0, 200],
			points: [
				[81.5, 40.75],
				[110, 47.5],
				[155, 62.5],
				[228.5, 40.75],
				[228.5, 62.5],
				[81.5, 84.25],
				[185, 83.5],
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
