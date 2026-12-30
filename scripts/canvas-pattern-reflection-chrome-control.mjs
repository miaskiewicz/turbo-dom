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
// Canvas pattern draws under AXIS REFLECTION — a diagonal matrix
// `[sx, 0, 0, sy, e, f]` where `|sx|` and `|sy|` are integer in 1..=16 and AT
// LEAST ONE of `sx` / `sy` is negative (turbo-dom#672 axis-reflection
// increment) with REPEATING tiles and nearest sampling. A negative axis is a
// REFLECTION along that axis: the back-mapped pattern coord `(u, v) =
// ((x + 0.5 - e) / sx, (y + 0.5 - f) / sy)` negates on the reflected axis
// before the `.floor()` + `rem_euclid(size)` tile wrap, and Chrome 158's Skia
// pipeline negates the texel index with the axis before the same wrap so the
// two match byte-for-byte. The f32 inverse coefficients are exact because
// `det = sx * sy` is a small integer. Smoothing + reflection, rotation +
// reflection, skew, fractional-axis reflection, and single-axis repeat stay
// rejected: smoothing surfaces the four-texel bilinear half-tie at the mirror
// seam, any off-diagonal would be rotation / skew (not a reflection), and a
// non-repeating axis reintroduces the OOB transparent-black term at the
// mirror seam.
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
				id: "reflect-x-opaque-repeat",
				transform: scale(-1, 1, 0, 0),
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "reflect-y-opaque-repeat",
				transform: scale(1, -1, 0, 0),
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "reflect-xy-opaque-repeat",
				transform: scale(-1, -1, 0, 0),
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "reflect-x-scale2-opaque-repeat",
				transform: scale(-2, 1, 0, 0),
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "reflect-y-scale3-opaque-repeat",
				transform: scale(1, -3, 0, 0),
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "reflect-xy-scale2x3-opaque-repeat",
				transform: scale(-2, -3, 0, 0),
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "reflect-x-scale3-translate-opaque-repeat",
				transform: scale(-3, 1, 2, -1),
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "reflect-y-scale4-translate-opaque-repeat",
				transform: scale(1, -4, -1, 2),
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "reflect-x-nonuniform-scale-opaque-repeat",
				transform: scale(-2, 3, 0, 0),
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "reflect-y-nonuniform-scale-translucent-repeat",
				transform: scale(4, -2, 0, 0),
				repetition: "repeat",
				source: "translucent",
				smoothing: false,
			},
			{
				id: "reflect-xy-nonuniform-scale-opaque-repeat",
				transform: scale(-5, -2, 0, 0),
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "reflect-x-scale16-opaque-repeat",
				transform: scale(-16, 2, 0, 0),
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
		];
		const negatives = [
			{
				id: "reflect-x-no-repeat",
				transform: scale(-1, 1, 0, 0),
				repetition: "no-repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "reflect-x-repeat-x-only",
				transform: scale(-1, 1, 0, 0),
				repetition: "repeat-x",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "reflect-y-repeat-y-only",
				transform: scale(1, -1, 0, 0),
				repetition: "repeat-y",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "reflect-x-smoothing-repeat",
				transform: scale(-1, 1, 0, 0),
				repetition: "repeat",
				source: "opaque",
				smoothing: true,
			},
			{
				id: "reflect-x-rotate30-repeat",
				transform: (() => {
					const r = (30 * Math.PI) / 180;
					const sx = -2;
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
				id: "reflect-x-skew-repeat",
				transform: [f(-2), 0, f(0.5), f(3), 0, 0],
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "reflect-x-fractional-axis-repeat",
				transform: [f(-2.5), 0, 0, f(3), 0, 0],
				repetition: "repeat",
				source: "opaque",
				smoothing: false,
			},
			{
				id: "reflect-x-half-tie-translate-repeat",
				transform: scale(-1, 1, 0.5, 0),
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
