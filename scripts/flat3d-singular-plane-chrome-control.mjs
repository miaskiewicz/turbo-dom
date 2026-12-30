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
		viewport: { width: 320, height: 240 },
		deviceScaleFactor: 1,
	});
	const transforms = [
		"matrix(1,0,0,1,0,0)",
		"rotateX(0deg)",
		"scaleZ(1)",
		"scaleZ(0)",
		"scaleZ(-0)",
		"scaleZ(1e-20)",
		"scaleZ(1e-100)",
		"scaleZ(1e20)",
		"scaleZ(1e100)",
		"scaleZ(-1)",
		"scale3d(1,1,0)",
		"matrix3d(1,0,0,0,0,1,0,0,0,0,0,0,0,0,0,1)",
		"matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1)",
		"matrix3d(1,0,0,0,0,1,0,0,0,0,2,0,0,0,0,1)",
		"rotateY(60deg)",
		"rotateY(60deg) scaleZ(0)",
		"scaleZ(0) rotateY(60deg)",
		"rotateY(60deg) scaleZ(1e-100)",
	];
	const cases = [];
	for (const transform of transforms)
		for (const childTransform of ["none", "translateZ(20px)"]) {
			const html = `<!doctype html><html id=root><style>body{margin:0;background:white}#owner{position:absolute;left:80px;top:60px;width:160px;height:100px;transform:${transform};transform-origin:0 0;transform-style:flat;perspective:none;backface-visibility:visible}#target{position:fixed;left:12px;top:9px;width:92px;height:24px;background:blue;transform:${childTransform};transform-origin:0 0;transform-style:flat;backface-visibility:visible}</style><body id=body><div id=owner><div id=target></div></div></body></html>`;
			await page.setContent(html);
			await page.evaluate(() => document.fonts.ready);
			const observation = await page.evaluate(() => {
				const matrix = (node) => {
					const computed = getComputedStyle(node).transform;
					const typed = node.computedStyleMap().get("transform");
					const value =
						computed === "none" ? new DOMMatrix() : typed.toMatrix();
					const doubles = Array.from(value.toFloat64Array());
					if (doubles.length !== 16 || !doubles.every(Number.isFinite))
						throw Error("Incomplete/nonfinite actual Typed OM matrix");
					return { computed, matrix: doubles, is2D: value.is2D };
				};
				const rect = (node) => {
					const r = node.getBoundingClientRect();
					const out = [r.x, r.y, r.width, r.height];
					if (!out.every(Number.isFinite)) throw Error("Nonfinite BCR");
					return out;
				};
				const owner = document.getElementById("owner");
				const target = document.getElementById("target");
				const targetRect = rect(target);
				const [x, y, w, h] = targetRect;
				const points = [];
				for (let row = 0; row < 12; row++)
					for (let col = 0; col < 16; col++)
						points.push([10 + col * 20, 10 + row * 20]);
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
				const hits = points.map(([px, py]) =>
					document
						.elementsFromPoint(px, py)
						.map((node) => [node.localName, node.id]),
				);
				return {
					owner: { rect: rect(owner), ...matrix(owner) },
					target: { rect: targetRect, ...matrix(target) },
					points,
					hits,
				};
			});
			if (observation.points.length !== 201 || observation.hits.length !== 201)
				throw Error("Incomplete raw point inventory");
			const png = await page.screenshot();
			if (png.readUInt32BE(16) !== 320 || png.readUInt32BE(20) !== 240)
				throw Error("Wrong PNG dimensions");
			cases.push({
				transform,
				childTransform,
				html,
				htmlSha256: sha(Buffer.from(html)),
				...observation,
				pngSha256: sha(png),
				png: png.toString("base64"),
			});
		}
	if (cases.length !== 36) throw Error("Incomplete scene inventory");
	writeFileSync(
		values.out,
		JSON.stringify({
			browser: browser.version(),
			chromeExecutableSha256: executableSha256,
			collectorSha256: sha(readFileSync(new URL(import.meta.url))),
			launchArgs,
			viewport: [320, 240],
			deviceScaleFactor: 1,
			cases,
		}),
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
