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
// Canvas pattern draws under NON-UNIFORM integer scale (sx != sy, both integer
// in 2..=16) with REPEATING tiles and nearest sampling (turbo-dom#672
// non-uniform-scale increment). A diagonal scale `[sx, 0, 0, sy, e, f]` with
// both axes integer back-maps every pixel-centre to a fractional-but-stable
// pattern coordinate `(u, v) = ((x + 0.5 - e)/sx, (y + 0.5 - f)/sy)`; with the
// tile repeating on both axes the sampler wraps into the tile at every pixel
// so no texel is out of bounds, and `floor(u), floor(v)` resolves the same way
// in tiny-skia's Pattern shader and in Chrome's Skia pipeline. Smoothing or
// rotation combined with non-uniform scale stay rejected: smoothing surfaces
// the same four-texel half-tie the uniform-scale smoothing branch rejects on
// scale 2, and any non-zero off-diagonal would be rotation / skew.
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
		const translucent = [
			255, 0, 0, 64, 0, 255, 0, 192, 0, 0, 255, 128, 255, 255, 0, 255,
		];
		// Round every matrix entry through f32 so Chrome's internal f32 Skia
		// pipeline and the Rust painter see bit-identical values.
		const f = (x) => Math.fround(x);
		const scale = (sx, sy, e, f_) => [f(sx), 0, 0, f(sy), f(e), f(f_)];
		const positives = [
			{
				id: "nonuniform-scale-2x3-repeat",
				transform: scale(2, 3, 0, 0),
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "nonuniform-scale-3x2-translate-repeat",
				transform: scale(3, 2, 1, -1),
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "nonuniform-scale-4x8-translucent-repeat",
				transform: scale(4, 8, 0, 0),
				repetition: "repeat",
				source: "translucent",
				smoothing: false,
			},
			{
				id: "nonuniform-scale-16x2-repeat",
				transform: scale(16, 2, 0, 0),
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "nonuniform-scale-5x7-translate-repeat",
				transform: scale(5, 7, 2, 0),
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
		];
		const negatives = [
			{
				id: "nonuniform-scale-2x3-no-repeat",
				transform: scale(2, 3, 0, 0),
				repetition: "no-repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "nonuniform-scale-2x3-repeat-x",
				transform: scale(2, 3, 0, 0),
				repetition: "repeat-x",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "nonuniform-scale-3x2-repeat-y",
				transform: scale(3, 2, 0, 0),
				repetition: "repeat-y",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "nonuniform-scale-2x3-repeat-smoothing",
				transform: scale(2, 3, 0, 0),
				repetition: "repeat",
				source: "opaque",
				smoothing: true,
			},
			{
				id: "nonuniform-scale-2x3-rotate30-repeat",
				transform: (() => {
					const r = (30 * Math.PI) / 180;
					const sx = 2;
					const sy = 3;
					return [
						f(sx * Math.cos(r)),
						f(sx * Math.sin(r)),
						f(-sy * Math.sin(r)),
						f(sy * Math.cos(r)),
						0,
						0,
					];
				})(),
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "nonuniform-scale-2x3-skew-repeat",
				transform: [2, 0, 0.5, 3, 0, 0],
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "nonuniform-scale-2p5x3-repeat",
				transform: [2.5, 0, 0, 3, 0, 0],
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
		];
		const render = (shape, admit) => {
			const rgba = shape.source === "translucent" ? translucent : opaque;
			const source = document.createElement("canvas");
			source.width = source.height = 2;
			source
				.getContext("2d")
				.putImageData(new ImageData(new Uint8ClampedArray(rgba), 2, 2), 0, 0);
			const target = document.createElement("canvas");
			target.width = 6;
			target.height = 4;
			const ctx = target.getContext("2d");
			const background = "rgba(40,60,80,0.5)";
			ctx.fillStyle = background;
			ctx.fillRect(0, 0, 6, 4);
			ctx.imageSmoothingEnabled = shape.smoothing;
			ctx.imageSmoothingQuality = "low";
			const pattern = ctx.createPattern(source, shape.repetition);
			pattern.setTransform(new DOMMatrix(shape.transform));
			ctx.fillStyle = pattern;
			ctx.fillRect(0, 0, 6, 4);
			const paint = {
				__canvasPattern: {
					width: 2,
					height: 2,
					rgba,
					repetition: shape.repetition,
					transform: shape.transform,
					smoothing: shape.smoothing,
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
					1,
					"source-over",
				],
			];
			return {
				id: shape.id,
				ops,
				admit,
				rgba: Array.from(ctx.getImageData(0, 0, 6, 4).data),
			};
		};
		const rows = [];
		for (const shape of positives) rows.push(render(shape, true));
		for (const shape of negatives) rows.push(render(shape, false));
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
