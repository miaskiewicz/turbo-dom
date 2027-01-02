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
// `ctx.drawImage` with `imageSmoothingEnabled = true` and each of the three
// `imageSmoothingQuality` levels (turbo-dom#672 wave 4 smoothing-quality slice).
// Chrome 158's Skia path uses: `low` -> bilinear, `medium` -> mipmap + bilinear,
// `high` -> CatmullRom bicubic. The admission probe pins two downsample
// ratios (8x8 -> 2x2 and 4x4 -> 1x1) at each quality level under opaque and
// translucent sources, so a byte-exact implementation can prove matching on
// every row the raster admits and reject (with a typed error) every row it
// does not. The source is a known deterministic palette so the raster can
// rebuild the exact premultiplied input.
try {
	if (browser.version() !== "158.0.8127.88")
		throw new Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 240, height: 160 },
		deviceScaleFactor: 1,
	});
	const cases = await page.evaluate(() => {
		const opaquePalette = (width, height) => {
			const out = new Array(width * height * 4);
			for (let y = 0; y < height; y++) {
				for (let x = 0; x < width; x++) {
					const index = (y * width + x) * 4;
					out[index] = (x * 47 + y * 11) & 0xff;
					out[index + 1] = (x * 19 + y * 83) & 0xff;
					out[index + 2] = (x * 7 + y * 151) & 0xff;
					out[index + 3] = 255;
				}
			}
			return out;
		};
		const translucentPalette = (width, height) => {
			const out = new Array(width * height * 4);
			for (let y = 0; y < height; y++) {
				for (let x = 0; x < width; x++) {
					const index = (y * width + x) * 4;
					out[index] = (x * 47 + y * 11) & 0xff;
					out[index + 1] = (x * 19 + y * 83) & 0xff;
					out[index + 2] = (x * 7 + y * 151) & 0xff;
					out[index + 3] = 32 + (((x + y) * 29) % 200);
				}
			}
			return out;
		};
		const sources = [
			{ id: "src8-opaque", width: 8, height: 8, rgba: opaquePalette(8, 8) },
			{
				id: "src8-alpha",
				width: 8,
				height: 8,
				rgba: translucentPalette(8, 8),
			},
			{ id: "src4-opaque", width: 4, height: 4, rgba: opaquePalette(4, 4) },
			{
				id: "src4-alpha",
				width: 4,
				height: 4,
				rgba: translucentPalette(4, 4),
			},
		];
		const qualities = ["low", "medium", "high"];
		const rows = [];
		for (const source of sources) {
			const destinationSize = source.width / 4;
			for (const quality of qualities) {
				const sourceCanvas = document.createElement("canvas");
				sourceCanvas.width = source.width;
				sourceCanvas.height = source.height;
				sourceCanvas
					.getContext("2d")
					.putImageData(
						new ImageData(
							new Uint8ClampedArray(source.rgba),
							source.width,
							source.height,
						),
						0,
						0,
					);
				const target = document.createElement("canvas");
				target.width = destinationSize;
				target.height = destinationSize;
				const ctx = target.getContext("2d");
				ctx.imageSmoothingEnabled = true;
				ctx.imageSmoothingQuality = quality;
				ctx.drawImage(
					sourceCanvas,
					0,
					0,
					source.width,
					source.height,
					0,
					0,
					destinationSize,
					destinationSize,
				);
				const paint = {
					__canvasImage: {
						width: source.width,
						height: source.height,
						rgba: source.rgba,
					},
				};
				const ops = [
					[
						"drawImage",
						[
							paint,
							0,
							0,
							source.width,
							source.height,
							0,
							0,
							destinationSize,
							destinationSize,
						],
						"#000",
						"#000",
						"10px sans-serif",
						"alphabetic",
						"start",
						1,
						"source-over",
						true,
						quality,
					],
				];
				rows.push({
					id: `${source.id}-${quality}`,
					ops,
					quality,
					sourceWidth: source.width,
					destinationSize,
					rgba: Array.from(
						ctx.getImageData(0, 0, destinationSize, destinationSize).data,
					),
				});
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
