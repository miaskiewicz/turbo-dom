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
// Pattern draws with `imageSmoothingEnabled = true` on non-repeating tiles
// (turbo-dom#672 partial widening follow-up). Wave 4 admitted smoothing on
// a no-repeat pattern only for identity + integer translate; this probe
// captures the shapes the base `round_half_down` composite already matches
// Chrome 158 byte-exact so the admission predicate can widen to them:
// uniform integer scale 4..=16 and right-angle rotation (90 / 180 / 270).
// The negative rows pin that scale 2, fractional translate, translucent
// scale 2 and arbitrary rotation stay rejected — those surface the
// Chrome `SkRasterPipeline` half-tie documented in the wave-4 handover.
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
		const positives = [
			{
				id: "smooth-scale4-no-repeat",
				transform: [4, 0, 0, 4, 0, 0],
				source: "opaque",
			},
			{
				id: "smooth-scale8-no-repeat",
				transform: [8, 0, 0, 8, 0, 0],
				source: "opaque",
			},
			{
				id: "smooth-scale16-no-repeat",
				transform: [16, 0, 0, 16, 0, 0],
				source: "opaque",
			},
			{
				id: "smooth-rotate90-no-repeat",
				transform: [0, 1, -1, 0, 0, 0],
				source: "opaque",
			},
			{
				id: "smooth-rotate180-no-repeat",
				transform: [-1, 0, 0, -1, 0, 0],
				source: "opaque",
			},
			{
				id: "smooth-rotate270-no-repeat",
				transform: [0, -1, 1, 0, 0, 0],
				source: "opaque",
			},
		];
		const negatives = [
			{
				id: "smooth-scale2-no-repeat",
				transform: [2, 0, 0, 2, 0, 0],
				source: "opaque",
				alpha: 1.0,
			},
			{
				id: "smooth-translate-fractional-no-repeat",
				transform: [1, 0, 0, 1, 0.25, 0.75],
				source: "opaque",
				alpha: 1.0,
			},
			{
				id: "smooth-translucent-scale2-no-repeat",
				transform: [2, 0, 0, 2, 0, 0],
				source: "translucent",
				alpha: 1.0,
			},
			{
				id: "smooth-rotate-45-no-repeat",
				transform: [0.70710678, 0.70710678, -0.70710678, 0.70710678, 0, 0],
				source: "opaque",
				alpha: 1.0,
			},
		];
		const rows = [];
		const runCase = (shape, admit) => {
			const rgba = shape.source === "translucent" ? translucent : opaque;
			const alpha = shape.alpha ?? 1.0;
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
			ctx.imageSmoothingEnabled = true;
			ctx.imageSmoothingQuality = "low";
			const pattern = ctx.createPattern(source, "no-repeat");
			pattern.setTransform(new DOMMatrix(shape.transform));
			ctx.fillStyle = pattern;
			ctx.globalAlpha = alpha;
			ctx.fillRect(0, 0, 6, 4);
			const paint = {
				__canvasPattern: {
					width: 2,
					height: 2,
					rgba,
					repetition: "no-repeat",
					transform: shape.transform,
					smoothing: true,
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
			const row = { id: shape.id, ops, admit };
			if (admit) {
				row.rgba = Array.from(ctx.getImageData(0, 0, 6, 4).data);
			}
			return row;
		};
		for (const shape of positives) rows.push(runCase(shape, true));
		for (const shape of negatives) rows.push(runCase(shape, false));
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
