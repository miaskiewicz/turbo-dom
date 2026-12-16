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
			name: "rotated-ellipse",
			html: "<!doctype html><body style='margin:0'><div id=parent style='position:absolute;left:80px;top:60px;width:100px;height:60px;overflow:hidden;border-radius:30px / 15px;transform:rotate(30deg);transform-origin:0 0'><div id=target style='position:absolute;width:100px;height:60px;z-index:999'></div></div></body>",
			points: [
				[1, 1],
				[20, 10],
				[50, 30],
				[99, 1],
				[99, 30],
				[1, 59],
				[70, 58],
			],
		},
		{
			name: "reflected-asymmetric",
			html: "<!doctype html><body style='margin:0'><div id=parent style='position:absolute;left:80px;top:60px;width:100px;height:60px;overflow:hidden;border-radius:30px 10px 20px 5px / 15px 20px 10px 5px;transform:matrix(-1,0,0,1,100,0);transform-origin:0 0'><div id=target style='position:absolute;width:100px;height:60px;z-index:999'></div></div></body>",
			points: [
				[1, 1],
				[20, 10],
				[50, 30],
				[99, 1],
				[99, 30],
				[1, 59],
				[99, 59],
			],
		},
		{
			name: "nested-promoted",
			html: "<!doctype html><body style='margin:0'><div style='position:absolute;left:80px;top:60px;width:80px;height:60px;overflow:hidden'><div id=parent style='position:relative;width:100px;height:60px;overflow:hidden;border-radius:30px / 15px'><div id=target style='position:absolute;width:100px;height:60px;z-index:999'></div></div></div></body>",
			points: [
				[1, 1],
				[20, 10],
				[50, 30],
				[90, 30],
				[70, 58],
			],
		},
		{
			name: "css-ellipse-input",
			html: "<!doctype html><body style='margin:0'><div id=parent style='position:absolute;left:80px;top:60px;width:100px;height:60px;clip-path:ellipse(40% 40% at 50% 50%)'><div id=target style='position:absolute;width:100px;height:60px;z-index:999'></div></div></body>",
			points: [
				[1, 1],
				[20, 10],
				[50, 30],
				[50, 10],
				[50, 55],
				[89, 30],
			],
		},
	];
	const results = [];
	for (const fixture of fixtures) {
		await page.setContent(fixture.html);
		const result = await page.evaluate((points) => {
			const parent = document.querySelector("#parent");
			const style = getComputedStyle(parent);
			const matrix = new DOMMatrix(
				style.transform === "none" ? undefined : style.transform,
			);
			let ox = 0,
				oy = 0;
			for (let current = parent; current; current = current.offsetParent) {
				ox += current.offsetLeft;
				oy += current.offsetTop;
			}
			return {
				radii: [
					style.borderTopLeftRadius,
					style.borderTopRightRadius,
					style.borderBottomRightRadius,
					style.borderBottomLeftRadius,
				],
				matrix: [matrix.a, matrix.b, matrix.c, matrix.d, matrix.e, matrix.f],
				origin: [ox, oy],
				samples: points.map(([x, y]) => {
					const p = new DOMPoint(x, y).matrixTransform(matrix);
					const viewport = [ox + p.x, oy + p.y];
					return {
						local: [x, y],
						viewport,
						hits: document
							.elementsFromPoint(...viewport)
							.map((e) => e.id || e.tagName),
					};
				}),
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
