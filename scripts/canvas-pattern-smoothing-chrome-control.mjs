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
// Pattern draws with `imageSmoothingEnabled = true` on the combined
// transform shapes v0.8.11 already admits for nearest sampling plus wave 3's
// fractional translate (turbo-dom#672 wave 4). Every admitted shape (integer
// translate, fractional non-half-tie translate, uniform integer scale 2..=16,
// right-angle rotation) must match Chrome 158 byte-exact under bilinear
// interpolation; a fractional scale, arbitrary rotation, or skew must stay
// rejected even with smoothing on. One 2x2 opaque tile covers most cases; one
// case uses a translucent tile to pin the straight-alpha interpolation path,
// and one combines smoothing with `globalAlpha = 0.5`.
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
			{ id: "smooth-translate-integer", transform: [1, 0, 0, 1, 1, 1], source: "opaque" },
			{ id: "smooth-translate-fractional", transform: [1, 0, 0, 1, 0.25, 0.75], source: "opaque" },
			{ id: "smooth-scale2", transform: [2, 0, 0, 2, 0, 0], source: "opaque" },
			{ id: "smooth-scale4", transform: [4, 0, 0, 4, 0, 0], source: "opaque" },
			{ id: "smooth-scale8", transform: [8, 0, 0, 8, 0, 0], source: "opaque" },
			{ id: "smooth-rotate90", transform: [0, 1, -1, 0, 0, 0], source: "opaque" },
			{ id: "smooth-rotate180", transform: [-1, 0, 0, -1, 0, 0], source: "opaque" },
			{ id: "smooth-rotate270", transform: [0, -1, 1, 0, 0, 0], source: "opaque" },
			{ id: "smooth-alpha-half", transform: [1, 0, 0, 1, 1, 1], source: "opaque", alpha: 0.5 },
			{ id: "smooth-translucent", transform: [2, 0, 0, 2, 0, 0], source: "translucent" },
		];
		const negatives = [
			{ id: "smooth-fractional-scale", transform: [1.5, 0, 0, 1.5, 0, 0] },
			{ id: "smooth-rotate-45", transform: [0.70710678, 0.70710678, -0.70710678, 0.70710678, 0, 0] },
			{ id: "smooth-skew", transform: [1, 0, 0.5, 1, 0, 0] },
		];
		const rows = [];
		for (const shape of positives) {
			for (const repeat of ["repeat", "no-repeat"]) {
				const rgba = shape.source === "translucent" ? translucent : opaque;
				const alpha = shape.alpha ?? 1.0;
				const source = document.createElement("canvas");
				source.width = source.height = 2;
				source
					.getContext("2d")
					.putImageData(
						new ImageData(new Uint8ClampedArray(rgba), 2, 2),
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
				ctx.imageSmoothingEnabled = true;
				ctx.imageSmoothingQuality = "low";
				const pattern = ctx.createPattern(source, repeat);
				pattern.setTransform(new DOMMatrix(shape.transform));
				ctx.fillStyle = pattern;
				ctx.globalAlpha = alpha;
				ctx.fillRect(0, 0, 6, 4);
				const paint = {
					__canvasPattern: {
						width: 2,
						height: 2,
						rgba,
						repetition: repeat,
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
				rows.push({
					id: `${shape.id}-${repeat}-a${alpha}`,
					ops,
					admit: true,
					rgba: Array.from(ctx.getImageData(0, 0, 6, 4).data),
				});
			}
		}
		for (const shape of negatives) {
			const paint = {
				__canvasPattern: {
					width: 2,
					height: 2,
					rgba: opaque,
					repetition: "repeat",
					transform: shape.transform,
					smoothing: true,
					smoothingQuality: "low",
				},
			};
			const ops = [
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
			rows.push({ id: shape.id, ops, admit: false });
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
