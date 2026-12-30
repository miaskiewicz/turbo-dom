import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw new Error("Pass --chrome, --out, and PLAYWRIGHT_CORE");
const hash = (data) => createHash("sha256").update(data).digest("hex");
const executableSha256 = hash(readFileSync(values.chrome));
if (
	executableSha256 !==
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
)
	throw new Error("Chrome pin mismatch");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
});
// Pattern draws with a FRACTIONAL translate component on the combined
// canvas-and-pattern transform (turbo-dom#672 batch 2). Each scaling / rotating
// axis still has to be one of the shapes v0.8.11 already admits (identity,
// integer scale 2..=16, right-angle), but `e` and `f` may be any finite number
// in `[-1_048_576, 1_048_576]`. One 2x2 opaque tile drawn over a translucent
// background covers `globalAlpha = 1.0` (byte-exact nearest copy after the Skia
// premultiply) and `globalAlpha = 0.25` (the float composite path already
// pinned byte-exact by the batch-1 fixture; `0.5` lands on an alpha-channel
// half-tie that batch 1 explicitly leaves unproved).
try {
	if (browser.version() !== "158.0.8127.88")
		throw new Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 240, height: 160 },
		deviceScaleFactor: 1,
	});
	const cases = await page.evaluate(() => {
		const opaque = [
			255, 32, 48, 255, 16, 200, 64, 255, 24, 72, 220, 255, 240, 160, 32, 255,
		];
		const shapes = [
			{ id: "translate-0.5-0", transform: [1, 0, 0, 1, 0.5, 0] },
			{ id: "translate-0.25-0.75", transform: [1, 0, 0, 1, 0.25, 0.75] },
			{ id: "translate-1.5-0.5", transform: [1, 0, 0, 1, 1.5, 0.5] },
			{ id: "scale2-translate-0.5-0.5", transform: [2, 0, 0, 2, 0.5, 0.5] },
			{ id: "scale2-translate-0.25-0.75", transform: [2, 0, 0, 2, 0.25, 0.75] },
			{
				id: "rotate-quarter-translate-0.5-0.25",
				transform: [0, 1, -1, 0, 0.5, 0.25],
			},
			{
				id: "rotate-quarter-translate-0.75-0.5",
				transform: [0, -1, 1, 0, 0.75, 0.5],
			},
		];
		const rows = [];
		for (const shape of shapes) {
			for (const alpha of [1.0, 0.25]) {
				for (const repeat of ["repeat", "no-repeat"]) {
					const source = document.createElement("canvas");
					source.width = source.height = 2;
					source
						.getContext("2d")
						.putImageData(
							new ImageData(new Uint8ClampedArray(opaque), 2, 2),
							0,
							0,
						);
					const target = document.createElement("canvas");
					target.width = 6;
					target.height = 4;
					const ctx = target.getContext("2d");
					const background = "rgba(40,60,80,0.5)";
					ctx.fillStyle = background;
					ctx.fillRect(0, 0, 6, 4);
					ctx.imageSmoothingEnabled = false;
					const pattern = ctx.createPattern(source, repeat);
					pattern.setTransform(new DOMMatrix(shape.transform));
					ctx.fillStyle = pattern;
					ctx.globalAlpha = alpha;
					ctx.fillRect(0, 0, 6, 4);
					const paint = {
						__canvasPattern: {
							width: 2,
							height: 2,
							rgba: opaque,
							repetition: repeat,
							transform: shape.transform,
							smoothing: false,
							smoothingQuality: "low",
						},
					};
					const ops = [
						[
							"fillRect",
							[0, 0, 6, 4],
							background,
							"#000",
							"10px sans-serif",
							"alphabetic",
							"start",
							1,
							"source-over",
						],
						[
							"fillRect",
							[0, 0, 6, 4],
							paint,
							"#000",
							"10px sans-serif",
							"alphabetic",
							"start",
							alpha,
							"source-over",
						],
					];
					rows.push({
						id: `${shape.id}-${repeat}-a${alpha}`,
						ops,
						rgba: Array.from(ctx.getImageData(0, 0, 6, 4).data),
					});
				}
			}
		}
		return rows;
	});
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				browser: browser.version(),
				executableSha256,
				probeSha256: hash(readFileSync(new URL(import.meta.url))),
				cases,
			},
			null,
			2,
		)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
