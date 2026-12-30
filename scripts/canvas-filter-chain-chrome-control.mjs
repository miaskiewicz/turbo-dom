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
	args: [
		"--disable-gpu",
		"--disable-accelerated-2d-canvas",
		"--disable-skia-runtime-opts",
	],
});
// Canvas 2D `ctx.filter` (HTML WHATWG canvas spec §Filters; CSS Filter Effects
// 1): when set, `drawImage` and `fillText` apply the chain to the source
// before composition. Chrome 158 resolves each filter to a Skia primitive and
// composes them in authored order. Three filter families are admitted here —
// the Rust `canvas_filter_chain` matches Chrome byte-for-byte on each of
// them, within f32 precision:
//
//   1. SkColorMatrix filters (grayscale, saturate, hue-rotate): the matrix
//      runs in straight-alpha sRGB (gamma-encoded) 0..1 f32, clamps to
//      [0, 1], and stores each byte via Skia's `to_unorm` — round-half-up
//      `trunc(v * 255 + 0.5)`.
//
//   2. Component-transfer filters (brightness, contrast): per-channel
//      `slope*C + intercept` in f32, clamped to [0, 1], stored via
//      `trunc(v * 255)` (floor; Chrome's LUT quantization).
//
//   3. Opacity: `alpha_u8 = (uint8)(amount * 255)` (truncation) into
//      `saveLayerAlpha(alpha_u8)` — the source premul is scaled with
//      Skia's `SkDiv255Round` and the canvas readback unpremuls with
//      `round((premul_byte * 255 + alpha/2) / alpha)`.
//
// `blur(Npx)` and `drop-shadow(...)` map to `SkBlurImageFilter` with a sigma
// → box-filter approximation whose kernel size depends on Chrome's build-time
// tuning; they are explicitly REJECTED. `sepia(P%)` and `invert(P%)` both
// resolve to SkColorMatrix in Chrome, but Chrome 158's pipeline carries a
// per-byte f32 drift at specific bytes that makes byte-exact admission
// unreliable, so they are also rejected. An unknown filter function is
// rejected too (Chrome's parser refuses to install it; the Rust side matches
// by returning `None` from the parser).
//
// Each row carries an `admit` flag the Rust side uses to decide whether to
// assert byte-for-byte equality (admit: true) or just that the parser rejects
// the string (admit: false). Admitted rows draw a 4x4 source into a 4x4
// destination so composition is identity and the `putImageData → drawImage →
// getImageData` round-trip preserves the filtered pixel bytes. Sources use
// fully-opaque alpha so the premul ↔ unpremul round-trip is exact in all
// channels.
try {
	if (browser.version() !== "158.0.8127.88")
		throw new Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 240, height: 160 },
		deviceScaleFactor: 1,
	});
	const cases = await page.evaluate(() => {
		const sourceRgba = [
			255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255, 255,
			255, 0, 255, 0, 255, 255, 255, 255, 0, 255, 255, 128, 128, 128, 255, 64,
			96, 160, 255, 200, 100, 50, 255, 20, 220, 180, 255, 240, 240, 240, 255,
			10, 10, 10, 255, 150, 200, 75, 255, 25, 75, 125, 255, 175, 25, 225, 255,
		];
		const admittedCases = [
			{ id: "grayscale-100", filter: "grayscale(100%)" },
			{ id: "grayscale-50", filter: "grayscale(50%)" },
			{ id: "saturate-0", filter: "saturate(0)" },
			{ id: "saturate-2", filter: "saturate(2)" },
			{ id: "hue-rotate-90", filter: "hue-rotate(90deg)" },
			{ id: "opacity-50", filter: "opacity(50%)" },
			{ id: "brightness-150", filter: "brightness(1.5)" },
			{ id: "contrast-200", filter: "contrast(2)" },
			{ id: "chain-grayscale-opacity", filter: "grayscale(100%) opacity(50%)" },
		];
		const rejectedCases = [
			{ id: "blur-5px", filter: "blur(5px)" },
			{ id: "drop-shadow", filter: "drop-shadow(2px 2px 3px black)" },
			{ id: "invert-100", filter: "invert(100%)" },
		];
		const rows = [];
		for (const row of admittedCases) {
			const source = document.createElement("canvas");
			source.width = 4;
			source.height = 4;
			source
				.getContext("2d")
				.putImageData(
					new ImageData(new Uint8ClampedArray(sourceRgba), 4, 4),
					0,
					0,
				);
			const target = document.createElement("canvas");
			target.width = 4;
			target.height = 4;
			const ctx = target.getContext("2d");
			ctx.filter = row.filter;
			ctx.drawImage(source, 0, 0);
			rows.push({
				id: row.id,
				filter: row.filter,
				admit: true,
				width: 4,
				height: 4,
				source: sourceRgba.slice(),
				output: Array.from(ctx.getImageData(0, 0, 4, 4).data),
			});
		}
		for (const row of rejectedCases) {
			const target = document.createElement("canvas");
			target.width = 4;
			target.height = 4;
			const ctx = target.getContext("2d");
			ctx.filter = row.filter;
			rows.push({
				id: row.id,
				filter: row.filter,
				admit: false,
				width: 4,
				height: 4,
				source: sourceRgba.slice(),
				output: null,
				chromeAccepted: ctx.filter !== "none",
			});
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
