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
// Canvas pattern draws under ARBITRARY rotation with REPEATING tiles and
// nearest sampling (turbo-dom#672 arb-rotation increment). A rotation matrix
// at any finite angle other than the right angles (90 / 180 / 270 / 0) maps
// every destination pixel to a fractional pattern-space coordinate; with the
// tile repeating on both axes the nearest sampler wraps into the tile at
// every pixel, so no texel is out of bounds and no transparent-black OOB
// term can land the composite on an exact `.5` tie. Smoothing + arbitrary
// rotation, non-repeating + arbitrary rotation, and skew stay rejected
// because the OOB / bilinear half-tie paths still surface them.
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
		// Round every matrix entry to a float32-representable double so Chrome's
		// internal f32 Skia pipeline and the Rust painter (which parses patterns
		// as f32 that must round-trip exactly) see bit-identical values.
		const f = (x) => Math.fround(x);
		const rot = (deg) => {
			const r = (deg * Math.PI) / 180;
			return [f(Math.cos(r)), f(Math.sin(r)), f(-Math.sin(r)), f(Math.cos(r))];
		};
		const scaleRot = (s, deg) => {
			const [a, b, c, d] = rot(deg);
			return [f(s * a), f(s * b), f(s * c), f(s * d)];
		};
		const positives = [
			{
				id: "arb-rotate30-repeat",
				transform: [...rot(30), 0, 0],
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "arb-rotate45-translate-repeat",
				transform: [...rot(45), 2, 3],
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "arb-rotate60-repeat",
				transform: [...rot(60), 0, 0],
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "arb-rotate73-translate-neg-repeat",
				transform: [...rot(73), 1, -2],
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "arb-rotate120-repeat",
				transform: [...rot(120), 0, 0],
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "arb-rotate45-translucent-repeat",
				transform: [...rot(45), 0, 0],
				repetition: "repeat",
				source: "translucent",
				smoothing: false,
			},
			{
				id: "arb-scale2-rotate30-repeat",
				transform: [...scaleRot(2, 30), 0, 0],
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
		];
		const negatives = [
			{
				id: "arb-rotate30-no-repeat",
				transform: [...rot(30), 0, 0],
				repetition: "no-repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "arb-rotate30-repeat-smoothing",
				transform: [...rot(30), 0, 0],
				repetition: "repeat",
				source: "opaque",
				smoothing: true,
			},
			{
				id: "arb-skew-repeat",
				transform: [1, 0, 0.5, 1, 0, 0],
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "arb-rotate30-repeat-x",
				transform: [...rot(30), 0, 0],
				repetition: "repeat-x",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "arb-rotate45-repeat-y",
				transform: [...rot(45), 0, 0],
				repetition: "repeat-y",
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
