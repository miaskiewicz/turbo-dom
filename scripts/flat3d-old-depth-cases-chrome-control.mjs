import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw Error("Pass --chrome, --out and PLAYWRIGHT_CORE");
if (existsSync(values.out)) throw Error("Output already exists");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const pin = {
	version: "158.0.8127.88",
	executableSha256:
		"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97",
};
const executableSha256 = sha(readFileSync(values.chrome));
if (executableSha256 !== pin.executableSha256)
	throw Error("Chrome SHA differs");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const launchArgs = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: launchArgs,
});
try {
	if (browser.version() !== pin.version) throw Error("Chrome version differs");
	const page = await browser.newPage({
		viewport: { width: 200, height: 200 },
		deviceScaleFactor: 1,
	});
	const originalHtml = [
		"<!doctype html><body style='margin:0'><div style='position:absolute;left:40px;top:30px;width:100px;height:80px;transform:rotateZ(0deg);transform-style:preserve-3d'><div id='front' style='position:fixed;left:0;top:0;width:20px;height:20px;transform:translateZ(100px)'></div><div id='back' style='position:fixed;left:0;top:0;width:20px;height:20px;transform:translateZ(0px)'></div></div></body>",
		"<!doctype html><body style='transform-style:preserve-3d'><div style='width:100px;height:80px;transform:rotateZ(0deg)'><div style='position:fixed;width:20px;height:20px'></div></div></body>",
		"<!doctype html><body><div style='width:100px;height:80px;transform:rotateZ(0deg)'><div style='position:fixed;width:20px;height:20px;transform:translateZ(100px)'></div></div></body>",
		"<!doctype html><body><div style='width:100px;height:80px;transform:rotateZ(0deg)'><div style='transform-style:preserve-3d'><div style='position:fixed;width:20px;height:20px'></div></div></div></body>",
	];

	const cases = [];
	for (const [index, html] of originalHtml.entries()) {
		await page.setContent(html);
		await page.evaluate(() => document.fonts.ready);
		const observation = await page.evaluate(() => {
			const root = document.documentElement;
			const nodePath = (node) => {
				const path = [];
				while (node !== root) {
					const parent = node.parentNode;
					if (!parent) throw Error("Node outside original HTML tree");
					path.unshift(Array.prototype.indexOf.call(parent.childNodes, node));
					node = parent;
				}
				return path;
			};
			const matrix = (node) => {
				const computed = getComputedStyle(node).transform;
				const typed = node.computedStyleMap().get("transform");
				const used = computed === "none" ? new DOMMatrix() : typed.toMatrix();
				const values = Array.from(used.toFloat64Array());
				if (values.length !== 16 || !values.every(Number.isFinite))
					throw Error("Incomplete used matrix");
				return { computed, values, is2D: used.is2D };
			};
			const rect = (node) => {
				const r = node.getBoundingClientRect();
				const values = [r.x, r.y, r.width, r.height];
				if (!values.every(Number.isFinite))
					throw Error("Nonfinite original BCR");
				return values;
			};
			const all = [...document.querySelectorAll("*")];
			const fixed = all.filter(
				(node) => getComputedStyle(node).position === "fixed",
			);
			const fixedChildren = fixed.map((node) => {
				const [x, y, w, h] = rect(node);
				const points = [];
				for (let row = 0; row < 12; row++)
					for (let col = 0; col < 16; col++)
						points.push([((col + 0.5) * 200) / 16, ((row + 0.5) * 200) / 12]);
				points.push(
					[x + w / 2, y + h / 2],
					[x + 0.5, y + 0.5],
					[x + w - 0.5, y + 0.5],
					[x + 0.5, y + h - 0.5],
					[x + w - 0.5, y + h - 0.5],
					[x - 0.5, y + h / 2],
					[x + w + 0.5, y + h / 2],
					[x + w / 2, y - 0.5],
					[x + w / 2, y + h + 0.5],
				);
				if (points.length !== 201)
					throw Error("Incomplete raw point inventory");
				const queryPoints = points.map(([x, y]) => [
					Math.fround(x),
					Math.fround(y),
				]);
				const hits = queryPoints.map(([px, py]) =>
					document.elementsFromPoint(px, py).map((hit) => ({
						path: nodePath(hit),
						tag: hit.localName,
						id: hit.id,
					})),
				);
				return {
					path: nodePath(node),
					rect: rect(node),
					matrix: matrix(node),
					points: queryPoints,
					hits,
				};
			});
			return {
				pathAnchor: "document.documentElement; childNodes indices; read-only",
				elements: all.map((node) => ({
					path: nodePath(node),
					tag: node.localName,
					id: node.id,
					position: getComputedStyle(node).position,
					transformStyle: getComputedStyle(node).transformStyle,
					rect: rect(node),
					matrix: matrix(node),
				})),
				fixedChildren,
			};
		});
		if (observation.fixedChildren.length !== [2, 1, 1, 1][index])
			throw Error("Original fixed-child inventory changed");
		if (
			observation.fixedChildren.some(
				(node) => node.points.length !== 201 || node.hits.length !== 201,
			)
		)
			throw Error("Incomplete hit tuples");
		const png = await page.screenshot();
		if (png.readUInt32BE(16) !== 200 || png.readUInt32BE(20) !== 200)
			throw Error("Wrong PNG dimensions");
		cases.push({
			index,
			html,
			htmlSha256: sha(Buffer.from(html)),
			...observation,
			pngSha256: sha(png),
			png: png.toString("base64"),
		});
	}
	if (cases.length !== 4) throw Error("Incomplete original case set");
	writeFileSync(
		values.out,
		JSON.stringify({
			browser: browser.version(),
			chromeExecutableSha256: executableSha256,
			collectorSha256: sha(readFileSync(new URL(import.meta.url))),
			launchArgs,
			viewport: [200, 200],
			deviceScaleFactor: 1,
			cases,
		}),
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
